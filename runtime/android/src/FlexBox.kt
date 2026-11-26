// Compose wrapper: runs FlexCore inside Compose's own layout pass. No Rust, no FFI.
package dev.realnative.runtime

import androidx.compose.runtime.Composable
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
    var fillWidth: Boolean = false,
    var fillHeight: Boolean = false,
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

/**
 * The view takes the whole size it is offered, like a SwiftUI `ScrollView` (intrinsics would report
 * the content size instead). Read by the parent [FlexBox].
 */
internal fun Modifier.rnFillOffer(width: Boolean, height: Boolean): Modifier = this.then(FlexFillOffer(width, height))

private fun measureIntrinsic(m: IntrinsicMeasurable, w: Proposal, h: Proposal, density: Float): Pair<Double, Double> {
    val data = m.parentData as? FlexData
    val fillW = data?.fillWidth == true
    val fillH = data?.fillHeight == true
    val fixedW = data?.fixedWidth?.let { it * density }
    val fixedH = data?.fixedHeight?.let { it * density }
    // Intrinsics only when the size depends on the content: lazy lists cannot answer them.
    val ideal = { m.maxIntrinsicWidth(Constraints.Infinity).toDouble() }
    val width = fixedW ?: when (w) {
        Proposal.Ideal -> ideal()
        is Proposal.AtMost -> if (fillW) w.v else minOf(ideal(), w.v)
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
    Layout(content, modifier) { measurables, constraints ->
        val style = FlexStyle(direction, gap.toPx().toDouble(), justify, align, wrap)
        val children = measurables.map { m ->
            val data = m.parentData as? FlexData
            FlexChild(data?.grow ?: 0.0, data?.fixedWidth != null, data?.alignSelf) { w, h -> measureIntrinsic(m, w, h, density) }
        }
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
        var r = flexLayout(style, children, wP, hP)
        // A minimum larger than the content (a scroll view's `fillViewport`): laid out again in it, so
        // `justify` and growing children use the whole box.
        val growW = !constraints.hasFixedWidth && constraints.minWidth > r.w
        val growH = !constraints.hasFixedHeight && constraints.minHeight > r.h
        if (growW || growH) {
            r = flexLayout(
                style, children,
                if (growW) Proposal.Exactly(constraints.minWidth.toDouble()) else wP,
                if (growH) Proposal.Exactly(constraints.minHeight.toDouble()) else hP,
            )
        }
        // Edges are rounded to pixels, not sizes: rounding each size separately drifts along a long
        // column (e.g. 54 dp at 2.625x = 141.75 px → 142 px per row), unlike SwiftUI.
        val placeables = measurables.mapIndexed { i, m ->
            val f = r.frames[i]
            val w = (f.x + f.w).roundToInt() - f.x.roundToInt()
            val h = (f.y + f.h).roundToInt() - f.y.roundToInt()
            m.measure(Constraints.fixed(w.coerceAtLeast(0), h.coerceAtLeast(0)))
        }
        layout(constraints.constrainWidth(r.w.roundToInt()), constraints.constrainHeight(r.h.roundToInt())) {
            placeables.forEachIndexed { i, p -> p.place(r.frames[i].x.roundToInt(), r.frames[i].y.roundToInt()) }
        }
    }
}
