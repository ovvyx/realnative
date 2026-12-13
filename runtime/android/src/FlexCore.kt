// FlexLayout v0 core: pure algorithm, no UI framework. Mirrors FlexCore.swift (runtime/RealNativeRuntime) 1:1.
// Semantics: ADR-0009; shared conformance cases: runtime/conformance/flex-cases.json.
package dev.realnative.runtime

enum class FlexDirection { ROW, COLUMN }
enum class FlexJustify { START, CENTER, END, SPACE_BETWEEN, SPACE_AROUND, SPACE_EVENLY }
enum class FlexAlign { START, CENTER, END, STRETCH, BASELINE }

sealed class Proposal {
    object Ideal : Proposal()
    data class AtMost(val v: Double) : Proposal()
    data class Exactly(val v: Double) : Proposal()
    val bound: Double? get() = when (this) { Ideal -> null; is AtMost -> v; is Exactly -> v }
}

data class FlexStyle(
    val direction: FlexDirection,
    val gap: Double = 0.0,
    val justify: FlexJustify = FlexJustify.START,
    val align: FlexAlign = FlexAlign.STRETCH,
    val wrap: Boolean = false,
)

/** [fixedWidth]: the child has its own width (`width(..)`), which a stretching column keeps. */
/** [alignSelf]: `align_self(..)`, this child's alignment instead of the container's. */
class FlexChild(
    val grow: Double = 0.0,
    val fixedWidth: Boolean = false,
    val alignSelf: FlexAlign? = null,
    /** `flex_shrink(n)`: when the line is longer than the container, this child gives up a share of the overflow (by `n` × its size, as CSS) and is measured again at the smaller size. */
    val shrink: Double = 0.0,
    /** (width, height) → the first text baseline from the top, for `Align::Baseline` in a row. None, or a view without text: its bottom edge (as CSS). */
    val baseline: ((Double, Double) -> Double)? = null,
    val measure: (Proposal, Proposal) -> Pair<Double, Double>,
)
data class FlexFrame(val x: Double, val y: Double, val w: Double, val h: Double)
data class FlexResult(val w: Double, val h: Double, val frames: List<FlexFrame>)

fun flexLayout(s: FlexStyle, children: List<FlexChild>, width: Proposal, height: Proposal): FlexResult {
    val isRow = s.direction == FlexDirection.ROW
    val mainMax = (if (isRow) width else height).bound
    val crossMax = (if (isRow) height else width).bound
    // An exact proposal is the container's final size (a fixed size, a stretched or grown child, or the
    // placement pass): children are justified and aligned within it, as in CSS for a definite size.
    val mainExact = ((if (isRow) width else height) as? Proposal.Exactly)?.v
    val crossExact = ((if (isRow) height else width) as? Proposal.Exactly)?.v
    fun align(i: Int): FlexAlign = children[i].alignSelf ?: s.align
    fun crossP(i: Int): Proposal = when {
        crossMax == null -> Proposal.Ideal
        // Stretched to a definite width only; under "at most" the column fits its widest child.
        !isRow && align(i) == FlexAlign.STRETCH && crossExact != null -> Proposal.Exactly(crossMax)
        else -> Proposal.AtMost(crossMax)
    }
    fun m(i: Int, mainP: Proposal): Pair<Double, Double> {
        val r = if (isRow) children[i].measure(mainP, crossP(i)) else children[i].measure(crossP(i), mainP)
        return if (isRow) r else Pair(r.second, r.first)   // (main, cross)
    }
    val atMostMain: Proposal = mainMax?.let { Proposal.AtMost(it) } ?: Proposal.Ideal

    // 1. lines
    val lines = mutableListOf<List<Int>>()
    if (s.wrap && mainMax != null) {
        var cur = mutableListOf<Int>(); var used = 0.0
        for (i in children.indices) {
            val size = m(i, atMostMain).first
            val next = if (cur.isEmpty()) size else used + s.gap + size
            if (cur.isNotEmpty() && next > mainMax) { lines.add(cur); cur = mutableListOf(i); used = size } else { cur.add(i); used = next }
        }
        if (cur.isNotEmpty()) lines.add(cur)
    } else lines.add(children.indices.toList())

    // 2. sizes per line
    val sizes = Array(children.size) { Pair(0.0, 0.0) }
    val lineMain = mutableListOf<Double>(); val lineCross = mutableListOf<Double>()
    val anyGrow = children.any { it.grow > 0 }
    for (line in lines) {
        var used = s.gap * maxOf(0, line.size - 1)
        for (i in line) if (children[i].grow <= 0) { sizes[i] = m(i, atMostMain); used += sizes[i].first }
        // Too long: shrinking children give up the overflow in proportion to shrink × size (CSS).
        if (mainMax != null && used > mainMax) {
            val shrinking = line.filter { children[it].grow <= 0 && children[it].shrink > 0 }
            val weight = shrinking.sumOf { children[it].shrink * sizes[it].first }
            if (weight > 0) {
                val over = used - mainMax
                for (i in shrinking) {
                    val target = maxOf(0.0, sizes[i].first - over * children[i].shrink * sizes[i].first / weight)
                    val r = m(i, Proposal.AtMost(target))
                    used -= sizes[i].first
                    sizes[i] = Pair(minOf(r.first, target), r.second)
                    used += sizes[i].first
                }
            }
        }
        val totalGrow = line.sumOf { maxOf(0.0, children[it].grow) }
        val free = maxOf(0.0, (mainMax ?: used) - used)
        for (i in line) if (children[i].grow > 0) {
            // No main size to share (an intrinsic or ideal measurement): the child's own size, as CSS
            // does for an indefinite container. Zero here made a row ask its text at width 0.
            if (mainMax == null) { sizes[i] = m(i, Proposal.Ideal); used += sizes[i].first; continue }
            val main = if (totalGrow > 0) free * children[i].grow / totalGrow else 0.0
            val r = m(i, Proposal.Exactly(main)); sizes[i] = Pair(main, r.second); used += main
        }
        lineMain.add(used)
        lineCross.add(line.maxOfOrNull { sizes[it].second } ?: 0.0)
    }

    // Baselines (rows only; a column treats `baseline` as `start`, as CSS): the line is at least as
    // tall as the highest baseline plus the deepest part below one.
    val baselines = DoubleArray(children.size)
    if (isRow) lines.forEachIndexed { li, line ->
        var above = 0.0; var below = 0.0
        for (i in line) if (align(i) == FlexAlign.BASELINE) {
            baselines[i] = children[i].baseline?.invoke(sizes[i].first, sizes[i].second) ?: sizes[i].second
            above = maxOf(above, baselines[i]); below = maxOf(below, sizes[i].second - baselines[i])
        }
        lineCross[li] = maxOf(lineCross[li], above + below)
    }
    fun lineBaseline(line: List<Int>): Double =
        line.filter { isRow && align(it) == FlexAlign.BASELINE }.maxOfOrNull { baselines[it] } ?: 0.0

    // 3. container size
    val content = lineMain.maxOrNull() ?: 0.0
    val containerMain = mainExact
        ?: if (mainMax != null && anyGrow) mainMax else content // `justify` positions within the content size
    // A single line takes the whole exact cross size (CSS: single-line container).
    if (crossExact != null && lines.size == 1) lineCross[0] = crossExact
    val containerCross = crossExact ?: (lineCross.sum() + s.gap * maxOf(0, lines.size - 1))

    // 4. positions
    val frames = Array(children.size) { FlexFrame(0.0, 0.0, 0.0, 0.0) }
    var crossPos = 0.0
    lines.forEachIndexed { li, line ->
        val free = maxOf(0.0, containerMain - lineMain[li])
        val base = lineBaseline(line)
        val n = line.size.toDouble()
        var pos: Double; var between = s.gap
        when (s.justify) {
            FlexJustify.START -> pos = 0.0
            FlexJustify.CENTER -> pos = free / 2
            FlexJustify.END -> pos = free
            FlexJustify.SPACE_BETWEEN -> { pos = 0.0; if (n > 1) between += free / (n - 1) }
            FlexJustify.SPACE_AROUND -> { pos = free / n / 2; between += free / n }
            FlexJustify.SPACE_EVENLY -> { pos = free / (n + 1); between += free / (n + 1) }
        }
        for (i in line) {
            val (mainSize, measuredCross) = sizes[i]
            // A column stretches its children to the line (its own width); a child with a fixed width
            // keeps it (as in CSS).
            val crossSize = if (!isRow && align(i) == FlexAlign.STRETCH && !children[i].fixedWidth) lineCross[li] else measuredCross
            val off = when (align(i)) {
                FlexAlign.START, FlexAlign.STRETCH -> 0.0
                FlexAlign.CENTER -> (lineCross[li] - crossSize) / 2
                FlexAlign.END -> lineCross[li] - crossSize
                FlexAlign.BASELINE -> if (isRow) base - baselines[i] else 0.0
            }
            frames[i] = if (isRow) FlexFrame(pos, crossPos + off, mainSize, crossSize)
                        else FlexFrame(crossPos + off, pos, crossSize, mainSize)
            pos += mainSize + between
        }
        crossPos += lineCross[li] + s.gap
    }
    return if (isRow) FlexResult(containerMain, containerCross, frames.toList())
           else FlexResult(containerCross, containerMain, frames.toList())
}
