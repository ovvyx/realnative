// Compose wrapper: runs FlexCore inside Compose's own layout pass. No Rust, no FFI.
package dev.realnative.runtime

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.layout.IntrinsicMeasureScope
import androidx.compose.ui.layout.Measurable
import androidx.compose.ui.layout.AlignmentLine
import androidx.compose.ui.layout.FirstBaseline
import androidx.compose.ui.layout.MeasurePolicy
import androidx.compose.ui.layout.MeasureResult
import androidx.compose.ui.layout.MeasureScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.IntrinsicMeasurable
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.ParentDataModifier
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.constrainHeight
import androidx.compose.ui.unit.constrainWidth
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt

private class FlexData(
    var grow: Double = 0.0,
    var shrink: Double = 0.0,
    var fillWidth: Boolean = false,
    var fillHeight: Boolean = false,
    /** A stack with a growing child along this axis ([rnGrowFill]). */
    var growWidth: Boolean = false,
    var growHeight: Boolean = false,
    var fixedWidth: Double? = null,
    var fixedHeight: Double? = null,
    var alignSelf: FlexAlign? = null,
)

private class FlexAlignSelf(val align: FlexAlign) : ParentDataModifier {
    override fun Density.modifyParentData(parentData: Any?): Any =
        ((parentData as? FlexData) ?: FlexData()).also { it.alignSelf = align }
}

/** `align_self(..)` from Rust: this view's alignment in the parent [FlexBox]. */
fun Modifier.rnAlignSelf(align: FlexAlign): Modifier = this.then(FlexAlignSelf(align))

private class FlexFixedSize(val width: Double?, val height: Double?) : ParentDataModifier {
    override fun Density.modifyParentData(parentData: Any?): Any =
        ((parentData as? FlexData) ?: FlexData()).also {
            if (width != null) it.fixedWidth = width
            if (height != null) it.fixedHeight = height
        }
}

/**
 * `width(..)` / `height(..)` from Rust: the size the parent [FlexBox] uses whatever it proposes,
 * as a SwiftUI `.frame(width:height:)` (a stretching column does not widen it).
 */
internal fun Modifier.rnFixedSize(widthDp: Float?, heightDp: Float?): Modifier =
    this.then(FlexFixedSize(widthDp?.toDouble(), heightDp?.toDouble()))

private class FlexGrow(val grow: Double) : ParentDataModifier {
    override fun Density.modifyParentData(parentData: Any?): Any =
        ((parentData as? FlexData) ?: FlexData()).also { it.grow = grow }
}

private class FlexFillOffer(val width: Boolean, val height: Boolean) : ParentDataModifier {
    override fun Density.modifyParentData(parentData: Any?): Any =
        ((parentData as? FlexData) ?: FlexData()).also { it.fillWidth = width; it.fillHeight = height }
}

/** `flex(n)` from Rust: grow factor read by the parent [FlexBox]. */
fun Modifier.rnGrow(grow: Double): Modifier = this.then(FlexGrow(grow))

private class FlexShrink(val shrink: Double) : ParentDataModifier {
    override fun Density.modifyParentData(parentData: Any?): Any =
        ((parentData as? FlexData) ?: FlexData()).also { it.shrink = shrink }
}

/** `flex_shrink(n)` from Rust: this view's share of an overflowing line, read by the parent [FlexBox]. */
fun Modifier.rnShrink(shrink: Double): Modifier = this.then(FlexShrink(shrink))

/**
 * The view takes the whole size it is offered along these axes when the offer is an upper bound, as
 * its iOS twin does: a scroll view, a resizable image, a stack with a growing child along its main
 * axis (intrinsics would report the content size instead). Read by the parent [FlexBox].
 */
private class FlexGrowFill(val width: Boolean, val height: Boolean) : ParentDataModifier {
    override fun Density.modifyParentData(parentData: Any?): Any =
        ((parentData as? FlexData) ?: FlexData()).also { it.growWidth = width; it.growHeight = height }
}

/**
 * A stack with a growing child along its main axis takes what it is offered along that axis, as the
 * iOS layout measures it: always for the height, and for the width when a row measures it (a column
 * measures its children at their own width first, so a row with a spacer stays as wide as its
 * content there). Read by the parent [FlexBox].
 */
fun Modifier.rnGrowFill(width: Boolean, height: Boolean): Modifier = this.then(FlexGrowFill(width, height))

fun Modifier.rnFillOffer(width: Boolean, height: Boolean): Modifier = this.then(FlexFillOffer(width, height))

private fun measureIntrinsic(m: IntrinsicMeasurable, w: Proposal, h: Proposal, density: Float, parentRow: Boolean): Pair<Double, Double> {
    val data = m.parentData as? FlexData
    val fillW = data?.fillWidth == true || (parentRow && data?.growWidth == true)
    val fillH = data?.fillHeight == true || data?.growHeight == true
    val fixedW = data?.fixedWidth?.let { it * density }
    val fixedH = data?.fixedHeight?.let { it * density }
    // Intrinsics only when the size depends on the content: lazy lists cannot answer them. A known
    // height (a growing child) is asked with, as iOS asks for the ideal width at that height: a picture
    // with an aspect ratio is then as wide as that height makes it, not as wide as offered.
    val knownHeight = (h as? Proposal.Exactly)?.v
    val ideal = { m.maxIntrinsicWidth(knownHeight?.roundToInt() ?: Constraints.Infinity).toDouble() }
    val width = fixedW ?: when (w) {
        Proposal.Ideal -> ideal()
        is Proposal.AtMost -> if (fillW && knownHeight == null) w.v else minOf(ideal(), w.v)
        is Proposal.Exactly -> w.v
    }
    val height = fixedH ?: when (h) {
        is Proposal.Exactly -> h.v
        is Proposal.AtMost -> if (fillH) h.v else m.minIntrinsicHeight(width.roundToInt()).toDouble()
        Proposal.Ideal -> m.minIntrinsicHeight(width.roundToInt()).toDouble()
    }
    return Pair(width, height)
}

@Composable
fun FlexBox(
    direction: FlexDirection,
    modifier: Modifier = Modifier,
    gap: Dp = 0.dp,
    justify: FlexJustify = FlexJustify.START,
    align: FlexAlign = FlexAlign.STRETCH,
    wrap: Boolean = false,
    content: @Composable () -> Unit,
) {
    val policy = remember(direction, gap, justify, align, wrap) { FlexPolicy(direction, gap, justify, align, wrap) }
    Layout(content, modifier, policy)
}

/**
 * FlexBox's layout. Children are sized from their intrinsics, and a nested FlexBox answers those with
 * its own layout run; Compose's default intrinsics would measure the whole subtree again for each
 * question, so the work multiplied with the depth (a card deck took 100-300 ms a frame on a slow
 * phone). Answers are kept until the next state change (snapshot) or a change of children.
 */
private class FlexPolicy(
    val direction: FlexDirection,
    val gap: Dp,
    val justify: FlexJustify,
    val align: FlexAlign,
    val wrap: Boolean,
) : MeasurePolicy {
    private var generation: Long = -1
    private var kids: List<IntrinsicMeasurable> = emptyList()
    private val answers = HashMap<Long, Int>()

    private fun Density.style() = FlexStyle(direction, gap.toPx().toDouble(), justify, align, wrap)

    /** [baselines]: the children's first baselines once measured (intrinsics have none: bottom edges). */
    private fun Density.run(measurables: List<IntrinsicMeasurable>, w: Proposal, h: Proposal, baselines: DoubleArray? = null): FlexResult {
        val row = direction == FlexDirection.ROW
        val children = measurables.mapIndexed { i, m ->
            val data = m.parentData as? FlexData
            FlexChild(data?.grow ?: 0.0, data?.fixedWidth != null, data?.alignSelf, data?.shrink ?: 0.0, baselines?.let { b -> { _, _ -> b[i] } }) { cw, ch -> measureIntrinsic(m, cw, ch, density, row) }
        }
        return flexLayout(style(), children, w, h)
    }

    /** One intrinsic answer, computed once per state snapshot and set of children. */
    private fun answer(measurables: List<IntrinsicMeasurable>, kind: Int, arg: Int, compute: () -> Int): Int {
        val g = Snapshot.current.snapshotId.toLong()
        if (g != generation || kids.size != measurables.size || kids.indices.any { kids[it] !== measurables[it] }) {
            answers.clear()
            generation = g
            kids = measurables.toList()
        }
        val key = (kind.toLong() shl 32) or (arg.toLong() and 0xffffffffL)
        return answers.getOrPut(key, compute)
    }

    private fun bound(v: Int): Proposal = if (v == Constraints.Infinity) Proposal.Ideal else Proposal.AtMost(v.toDouble())

    // As Compose's defaults asked: a width at the given height (none: ideal), a height at the given width.
    override fun IntrinsicMeasureScope.maxIntrinsicWidth(measurables: List<IntrinsicMeasurable>, height: Int): Int =
        answer(measurables, 0, height) { run(measurables, Proposal.Ideal, bound(height)).w.roundToInt() }

    override fun IntrinsicMeasureScope.minIntrinsicWidth(measurables: List<IntrinsicMeasurable>, height: Int): Int =
        maxIntrinsicWidth(measurables, height)

    override fun IntrinsicMeasureScope.minIntrinsicHeight(measurables: List<IntrinsicMeasurable>, width: Int): Int =
        answer(measurables, 1, width) { run(measurables, bound(width), Proposal.Ideal).h.roundToInt() }

    override fun IntrinsicMeasureScope.maxIntrinsicHeight(measurables: List<IntrinsicMeasurable>, width: Int): Int =
        minIntrinsicHeight(measurables, width)

    override fun MeasureScope.measure(measurables: List<Measurable>, constraints: Constraints): MeasureResult {
        // Fixed constraints are the final size: lay out within them exactly (SwiftUI: the placement bounds).
        val wP = when {
            constraints.hasFixedWidth -> Proposal.Exactly(constraints.maxWidth.toDouble())
            constraints.hasBoundedWidth -> Proposal.AtMost(constraints.maxWidth.toDouble())
            else -> Proposal.Ideal
        }
        val hP = when {
            constraints.hasFixedHeight -> Proposal.Exactly(constraints.maxHeight.toDouble())
            constraints.hasBoundedHeight -> Proposal.AtMost(constraints.maxHeight.toDouble())
            else -> Proposal.Ideal
        }
        var r = run(measurables, wP, hP)
        var finalW = wP; var finalH = hP
        // A minimum larger than the content (a scroll view's `fillViewport`): laid out again in it, so
        // `justify` and growing children use the whole box.
        val growW = !constraints.hasFixedWidth && constraints.minWidth > r.w
        val growH = !constraints.hasFixedHeight && constraints.minHeight > r.h
        if (growW || growH) {
            finalW = if (growW) Proposal.Exactly(constraints.minWidth.toDouble()) else wP
            finalH = if (growH) Proposal.Exactly(constraints.minHeight.toDouble()) else hP
            r = run(measurables, finalW, finalH)
        }
        // Edges are rounded to pixels, not sizes: rounding each size separately drifts along a long
        // column (e.g. 54 dp at 2.625x = 141.75 px → 142 px per row), unlike SwiftUI.
        val placeables = measurables.mapIndexed { i, m ->
            val f = r.frames[i]
            val w = (f.x + f.w).roundToInt() - f.x.roundToInt()
            val h = (f.y + f.h).roundToInt() - f.y.roundToInt()
            m.measure(Constraints.fixed(w.coerceAtLeast(0), h.coerceAtLeast(0)))
        }
        // A row aligned by baseline: the sizes stand, the children move to the baselines they report
        // once measured (and the line grows if they need more room).
        if (direction == FlexDirection.ROW &&
            measurables.any { ((it.parentData as? FlexData)?.alignSelf ?: align) == FlexAlign.BASELINE }
        ) {
            val b = DoubleArray(placeables.size) { i ->
                val v = placeables[i][FirstBaseline]
                if (v == AlignmentLine.Unspecified) placeables[i].height.toDouble() else v.toDouble()
            }
            r = run(measurables, finalW, finalH, b)
        }
        return layout(constraints.constrainWidth(r.w.roundToInt()), constraints.constrainHeight(r.h.roundToInt())) {
            placeables.forEachIndexed { i, p -> p.place(r.frames[i].x.roundToInt(), r.frames[i].y.roundToInt()) }
        }
    }
}
