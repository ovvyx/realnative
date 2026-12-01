package dev.realnative.runtime

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.gestures.animateScrollBy
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalDensity
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import kotlinx.coroutines.flow.distinctUntilChanged

/**
 * What a lazy list or grid shows now, in a form shared by both: visible items (lazy index, key, offset
 * and size along the scroll axis, line: row of a vertical grid, column of a horizontal one), the item
 * count, the viewport and the content padding (px).
 */
internal class RNLazyLayout(
    val visible: List<RNLazyItem>,
    val total: Int,
    val viewport: Int,
    val before: Int,
    val after: Int,
)

internal class RNLazyItem(val index: Int, val key: Any, val offset: Int, val size: Int, val line: Int)

/**
 * A lazy list or grid for the shared parts: scroll metrics (estimated from the visible items, as Compose
 * keeps no sizes of the others), `scroll_ref` targets, the scroll indicator, viewable rows, keeping
 * new rows at the start in view.
 */
internal class RNLazy(
    val horizontal: Boolean,
    val density: Float,
    val layout: () -> RNLazyLayout,
    val firstIndex: () -> Int,
    val firstOffset: () -> Int,
    val jump: suspend (index: Int, animated: Boolean) -> Unit,
    val scrollBy: suspend (px: Float, animated: Boolean) -> Unit,
) {
    /** Offset, content length and viewport along the scroll axis (px), estimated from the visible lines. */
    fun estimate(): Triple<Float, Float, Float> {
        val l = layout()
        val vp = l.viewport.toFloat()
        if (l.visible.isEmpty()) return Triple(0f, (l.before + l.after).toFloat(), vp)
        val first = l.visible.minBy { it.offset }
        val last = l.visible.maxBy { it.offset + it.size }
        val lines = l.visible.map { it.line }.distinct().size.coerceAtLeast(1)
        val perLine = (l.visible.size.toFloat() / lines).coerceAtLeast(1f)
        val avg = (last.offset + last.size - first.offset).toFloat() / lines
        val linesBefore = first.index / perLine
        val linesAfter = (l.total - 1 - last.index).coerceAtLeast(0) / perLine
        val offset = l.before + linesBefore * avg - first.offset
        val content = l.before + l.after + (linesBefore + lines + linesAfter) * avg
        return Triple(offset.coerceAtLeast(0f), content.coerceAtLeast(vp), vp)
    }

    fun metrics(crossPx: Int): RNScrollMetrics {
        val (o, c, v) = estimate()
        val d = density.toDouble()
        val cross = crossPx / d
        return if (horizontal) RNScrollMetrics(o / d, 0.0, c / d, cross, v / d, cross)
               else RNScrollMetrics(0.0, o / d, cross, c / d, cross, v / d)
    }

    /** The item at lazy [index] placed at [position] (0 start, 1 end) of the viewport. */
    suspend fun reveal(index: Int, position: Float, animated: Boolean) {
        if (index < 0) return
        jump(index, animated)
        if (position <= 0f) return
        val l = layout()
        val item = l.visible.firstOrNull { it.index == index } ?: return
        val room = (l.viewport - l.before - l.after - item.size).coerceAtLeast(0)
        scrollBy(-room * position, animated)
    }
}

/** Keys of the generated header, footer, empty view, separators and section headers. */
internal fun rnRowKey(key: Any) = !(key is String && key.startsWith("rn:"))

/**
 * The shared parts of [RNList] and [RNGrid]: `scroll_ref` target, scroll events, viewable rows,
 * new rows at the start scrolled into view, and the scroll indicator (a modifier for the lazy layout).
 */
@Composable
internal fun rnLazyParts(
    lazy: RNLazy,
    interactions: androidx.compose.foundation.interaction.InteractionSource,
    isScrolling: () -> Boolean,
    crossPx: () -> Int,
    indicators: Boolean,
    controller: RNScrollController?,
    lazyIndex: (Int) -> Int,
    indexOfId: (String) -> Int,
    sectionIndex: (Int) -> Int,
    startKey: Any?,
    autoscrollThreshold: Float?,
    viewableThreshold: Float,
    onViewable: ((RNViewable) -> Unit)?,
    rowOfKey: (Any) -> Int,
    throttleMs: Int,
    onScroll: ((RNScrollMetrics) -> Unit)?,
    onScrollBeginDrag: ((RNScrollMetrics) -> Unit)?,
    onScrollEndDrag: ((RNScrollMetrics) -> Unit)?,
    onMomentumScrollBegin: ((RNScrollMetrics) -> Unit)?,
    onMomentumScrollEnd: ((RNScrollMetrics) -> Unit)?,
    onContentSizeChange: ((RNScrollMetrics) -> Unit)?,
): Modifier {
    val scope = androidx.compose.runtime.rememberCoroutineScope()
    val toIndex by rememberUpdatedState(lazyIndex)
    val ofId by rememberUpdatedState(indexOfId)
    val ofSection by rememberUpdatedState(sectionIndex)
    if (controller != null) {
        controller.target = object : RNScrollController.Target {
            override fun to(x: Float, y: Float, animated: Boolean) {
                scope.launch {
                    val (o, _, _) = lazy.estimate()
                    lazy.scrollBy((if (lazy.horizontal) x else y) * lazy.density - o, animated)
                }
            }
            override fun toEnd(animated: Boolean) {
                scope.launch {
                    val l = lazy.layout()
                    if (l.total > 0) lazy.jump(l.total - 1, animated)
                    lazy.scrollBy(Float.MAX_VALUE / 4, false)
                }
            }
            override fun toIndex(index: Int, position: Float, animated: Boolean) {
                scope.launch { lazy.reveal(toIndex(index), position, animated) }
            }
            override fun toId(id: String, position: Float, animated: Boolean) {
                val i = ofId(id)
                if (i >= 0) scope.launch { lazy.reveal(toIndex(i), position, animated) }
            }
            override fun toSection(index: Int, animated: Boolean) {
                scope.launch { lazy.reveal(ofSection(index), 0f, animated) }
            }
        }
    }
    RNScrollEvents(
        interactions, isScrolling, { lazy.firstIndex() to lazy.firstOffset() },
        { val l = lazy.layout(); if (l.viewport > 0) Triple(l.total, l.viewport, crossPx()) else null },
        { lazy.metrics(crossPx()) }, throttleMs,
        onScroll, onScrollBeginDrag, onScrollEndDrag, onMomentumScrollBegin, onMomentumScrollEnd, onContentSizeChange,
    )
    val viewable by rememberUpdatedState(onViewable)
    val rowOf by rememberUpdatedState(rowOfKey)
    if (onViewable != null) {
        LaunchedEffect(lazy, viewableThreshold) {
            // The first and last row with at least the threshold of it inside the viewport.
            snapshotFlow {
                val l = lazy.layout()
                val end = l.viewport - l.before
                val seen = l.visible.filter { rnRowKey(it.key) }.filter {
                    val shown = minOf(it.offset + it.size, end) - maxOf(it.offset, -l.before)
                    it.size > 0 && shown > 0 && shown * 100f >= viewableThreshold * it.size
                }
                if (seen.isEmpty()) RNViewable(-1, -1)
                else RNViewable(rowOf(seen.minBy { it.index }.key).toLong(), rowOf(seen.maxBy { it.index }.key).toLong())
            }
                .distinctUntilChanged()
                .collect { viewable?.invoke(it) }
        }
    }
    val start by rememberUpdatedState(startKey)
    if (autoscrollThreshold != null) {
        LaunchedEffect(lazy, autoscrollThreshold) {
            // Rows added before the first one while the list was at (or near) its start: shown.
            var lastKey: Any? = start
            var near = true
            snapshotFlow { Triple(start, lazy.firstIndex(), lazy.firstOffset()) }.collect { (key, _, _) ->
                if (key != lastKey) {
                    lastKey = key
                    if (near) lazy.jump(0, true)
                } else {
                    near = lazy.estimate().first <= autoscrollThreshold * lazy.density
                }
            }
        }
    }
    // Shown while scrolling (or flashed), then faded out, like the iOS indicators.
    var flashing by remember { mutableStateOf(false) }
    LaunchedEffect(controller?.flash) {
        if ((controller?.flash ?: 0) > 0) { flashing = true; kotlinx.coroutines.delay(1000); flashing = false }
    }
    val active = isScrolling() || flashing
    val alpha by androidx.compose.animation.core.animateFloatAsState(
        if (indicators && active) 1f else 0f,
        androidx.compose.animation.core.tween(if (active) 150 else 600),
        label = "rnListIndicator",
    )
    return Modifier.drawWithContent {
        drawContent()
        if (alpha == 0f) return@drawWithContent
        val (o, c, v) = lazy.estimate()
        val max = c - v
        if (max <= 0f || v <= 0f) return@drawWithContent
        val thickness = 3.dp.toPx(); val inset = 2.dp.toPx()
        val track = v - 2 * inset
        val length = maxOf(track * v / c, minOf(24.dp.toPx(), track))
        val pos = inset + (track - length) * (o / max).coerceIn(0f, 1f)
        val color = androidx.compose.ui.graphics.Color(0f, 0f, 0f, 0.35f * alpha)
        val r = androidx.compose.ui.geometry.CornerRadius(thickness / 2)
        if (lazy.horizontal) drawRoundRect(color, Offset(pos, size.height - inset - thickness), Size(length, thickness), r)
        else drawRoundRect(color, Offset(size.width - inset - thickness, pos), Size(thickness, length), r)
    }
}

/** `on_viewable_items_changed`: the first and last visible row index (-1: none). */
data class RNViewable(val first: Long, val last: Long)

/** A `section_list` header: pinned at the top while its rows scroll when [sticky]. */
@OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
fun LazyListScope.rnSectionHeader(key: Any, sticky: Boolean, content: @Composable () -> Unit) {
    if (sticky) stickyHeader(key = key) { content() } else item(key = key) { content() }
}

/**
 * Lazily built rows: `LazyColumn` / `LazyRow` with keys, pull to refresh (Material
 * indicator, as the scroll view), `onEndReached`, scroll events, `scroll_ref` methods, viewable rows and
 * a scroll indicator (Compose's lazy lists draw none).
 *
 * Rows added before the visible ones keep the visible rows in place: Compose follows the first visible
 * row by key (`maintain_visible_content_position` on iOS).
 */
@Composable
fun RNList(
    modifier: Modifier = Modifier,
    horizontal: Boolean = false,
    /** The first row at the bottom (end when horizontal): Compose's `reverseLayout`. */
    inverted: Boolean = false,
    indicators: Boolean = true,
    enabled: Boolean = true,
    contentPadding: PaddingValues = PaddingValues(),
    refreshing: Boolean = false,
    refreshTint: Long? = null,
    onRefresh: (() -> Unit)? = null,
    endThreshold: Float = 0.5f,
    onEndReached: (() -> Unit)? = null,
    /** `on_reorder`: a row was moved (long press and drag). */
    onReorder: ((RNReorderMove) -> Unit)? = null,
    /** Taps inside leave the keyboard up (by default a tap nothing inside takes hides it). */
    keyboardPersistTaps: Boolean = false,
    keyboardDismiss: RNKeyboardDismiss = RNKeyboardDismiss.NONE,
    controller: RNScrollController? = null,
    /** The lazy index of row `i` (after the header), the row index of an id, a section header's lazy index. */
    lazyIndex: (Int) -> Int = { it },
    indexOfId: (String) -> Int = { -1 },
    sectionIndex: (Int) -> Int = { -1 },
    initialIndex: Int = 0,
    startKey: Any? = null,
    autoscrollThreshold: Float? = null,
    viewableThreshold: Float = 0f,
    onViewable: ((RNViewable) -> Unit)? = null,
    rowOfKey: (Any) -> Int = { -1 },
    throttleMs: Int = 100,
    onScroll: ((RNScrollMetrics) -> Unit)? = null,
    onScrollBeginDrag: ((RNScrollMetrics) -> Unit)? = null,
    onScrollEndDrag: ((RNScrollMetrics) -> Unit)? = null,
    onMomentumScrollBegin: ((RNScrollMetrics) -> Unit)? = null,
    onMomentumScrollEnd: ((RNScrollMetrics) -> Unit)? = null,
    onContentSizeChange: ((RNScrollMetrics) -> Unit)? = null,
    content: LazyListScope.() -> Unit,
) {
    val state = rememberLazyListState(initialFirstVisibleItemIndex = if (initialIndex > 0) lazyIndex(initialIndex) else 0)
    val reorder = androidx.compose.runtime.remember { RNReorderState() }
    val moved by rememberUpdatedState(onReorder)
    reorder.onMove = { from, to -> moved?.invoke(RNReorderMove(from.toLong(), to.toLong())) }
    // The data comes back reordered; if it does not, the rows return.
    LaunchedEffect(reorder.dropped) {
        if (reorder.dropped) {
            kotlinx.coroutines.delay(600)
            if (reorder.dropped) reorder.reset()
        }
    }
    val density = LocalDensity.current.density
    val lazy = remember(state, horizontal, density) {
        RNLazy(
            horizontal, density,
            layout = {
                val info = state.layoutInfo
                RNLazyLayout(
                    info.visibleItemsInfo.map { RNLazyItem(it.index, it.key, it.offset, it.size, it.index) },
                    info.totalItemsCount, info.viewportEndOffset - info.viewportStartOffset,
                    info.beforeContentPadding, info.afterContentPadding,
                )
            },
            firstIndex = { state.firstVisibleItemIndex },
            firstOffset = { state.firstVisibleItemScrollOffset },
            jump = { i, animated -> if (animated) state.animateScrollToItem(i) else state.scrollToItem(i) },
            scrollBy = { px, animated -> if (animated) state.animateScrollBy(px) else state.scrollBy(px) },
        )
    }
    var cross by remember { androidx.compose.runtime.mutableIntStateOf(0) }
    val parts = rnLazyParts(
        lazy, state.interactionSource, { state.isScrollInProgress }, { cross }, indicators, controller,
        lazyIndex, indexOfId, sectionIndex, startKey, autoscrollThreshold, viewableThreshold, onViewable, rowOfKey,
        throttleMs, onScroll, onScrollBeginDrag, onScrollEndDrag, onMomentumScrollBegin, onMomentumScrollEnd,
        onContentSizeChange,
    )
    val endReached by rememberUpdatedState(onEndReached)
    if (onEndReached != null) {
        LaunchedEffect(state, endThreshold) {
            // Distance from the end in pixels; items after the last visible one are estimated with the
            // average visible item size. Fires once per item count.
            snapshotFlow {
                val info = state.layoutInfo
                val visible = info.visibleItemsInfo
                if (visible.isEmpty()) return@snapshotFlow null
                val viewport = (info.viewportEndOffset - info.viewportStartOffset).toFloat()
                val last = visible.last()
                val average = visible.sumOf { it.size }.toFloat() / visible.size
                val after = (info.totalItemsCount - 1 - last.index) * average
                val distance = last.offset + last.size + info.afterContentPadding + after - info.viewportEndOffset
                (distance <= endThreshold * viewport) to info.totalItemsCount
            }
                .distinctUntilChanged()
                .collect { v -> if (v != null && v.first) endReached?.invoke() }
        }
    }
    val list: @Composable (Modifier) -> Unit = { lm ->
        val m = lm.rnScrollKeyboard(keyboardPersistTaps, keyboardDismiss)
            .onSizeChanged { cross = if (horizontal) it.height else it.width }
            .then(parts)
        val scrollable = enabled && reorder.dragging == null
        if (horizontal) LazyRow(
            m.fillMaxWidth(), state = state, contentPadding = contentPadding, reverseLayout = inverted,
            userScrollEnabled = scrollable, content = content,
        )
        else androidx.compose.runtime.CompositionLocalProvider(LocalRNReorder provides (if (onReorder != null) reorder else null)) {
            LazyColumn(
                m.fillMaxSize(), state = state, contentPadding = contentPadding, reverseLayout = inverted,
                userScrollEnabled = scrollable, content = content,
            )
        }
    }
    // Takes the size it is offered (like the iOS list, a lazy stack in a scroll view); a lazy list
    // cannot report an intrinsic size to the parent FlexBox.
    val fill = modifier.rnFillOffer(width = true, height = !horizontal)
    if (onRefresh == null) list(fill)
    else RNPullRefresh(fill, refreshing, refreshTint, null, true, onRefresh) { list(Modifier) }
}

/**
 * One list row: as wide as the list (vertical) like iOS, with the separator before it (rows after
 * the first). Children of a lazy item would otherwise overlap.
 */
@Composable
fun RNListItem(
    horizontal: Boolean,
    inverted: Boolean,
    separator: (@Composable () -> Unit)?,
    /** `on_reorder`: this row's index (long press and drag moves it); -1 when rows do not move. */
    reorderIndex: Int = -1,
    content: @Composable () -> Unit,
) {
    // The separator sits between this row and the previous one: before it, or after it when the
    // list runs from the end.
    if (horizontal) {
        androidx.compose.foundation.layout.Row {
            if (!inverted) separator?.invoke()
            content()
            if (inverted) separator?.invoke()
        }
    } else {
        val sep = @Composable {
            if (separator != null) {
                androidx.compose.foundation.layout.Box(Modifier.fillMaxWidth(), propagateMinConstraints = true) { separator() }
            }
        }
        androidx.compose.foundation.layout.Column(Modifier.fillMaxWidth().rnReorderRow(reorderIndex)) {
            if (!inverted) sep()
            androidx.compose.foundation.layout.Box(Modifier.fillMaxWidth(), propagateMinConstraints = true) { content() }
            if (inverted) sep()
        }
    }
}

/** `on_reorder`: the moved row's old and new index. */
data class RNReorderMove(val from: Long, val to: Long)

/** Rows of a list with `on_reorder`: their heights, the lifted row and how far it is dragged. */
class RNReorderState {
    val heights = androidx.compose.runtime.mutableStateMapOf<Int, Float>()
    var dragging by androidx.compose.runtime.mutableStateOf<Int?>(null)
    var translation by androidx.compose.runtime.mutableFloatStateOf(0f)
    /** After a drop: the offsets stay until the data is reordered (a row's index changes). */
    var dropped by androidx.compose.runtime.mutableStateOf(false)
    var onMove: (Int, Int) -> Unit = { _, _ -> }

    /** Where the lifted row would go: past half of each row it is dragged over. */
    fun target(): Int {
        val from = dragging ?: return 0
        var to = from
        var acc = 0f
        if (translation > 0) {
            var j = from + 1
            while (true) { val h = heights[j] ?: break; if (translation > acc + h / 2) { to = j; acc += h; j++ } else break }
        } else {
            var j = from - 1
            while (j >= 0) { val h = heights[j] ?: break; if (-translation > acc + h / 2) { to = j; acc += h; j-- } else break }
        }
        return to
    }

    /** How far row [i] moves to make room. */
    fun shift(i: Int): Float {
        val from = dragging ?: return 0f
        if (i == from) return 0f
        val h = heights[from] ?: return 0f
        val to = target()
        return when {
            from < to && i > from && i <= to -> -h
            from > to && i >= to && i < from -> h
            else -> 0f
        }
    }

    fun reset() { dragging = null; translation = 0f; dropped = false }
}

internal val LocalRNReorder = androidx.compose.runtime.staticCompositionLocalOf<RNReorderState?> { null }

/** A movable row: a long press (180 ms, as iOS) lifts it, dragging moves it, release drops it. */
@Composable
private fun Modifier.rnReorderRow(index: Int): Modifier {
    val state = LocalRNReorder.current
    if (state == null || index < 0) return this
    val lifted = state.dragging == index
    val shift by androidx.compose.animation.core.animateFloatAsState(state.shift(index), androidx.compose.animation.core.tween(200), label = "rn")
    LaunchedEffect(index) {
        // Reordered data: rows are in their new places.
        if (state.dropped) state.reset()
    }
    val latestIndex by rememberUpdatedState(index)
    // The touch is read outside the moving layer: its coordinates do not move with the row.
    return this
        .onSizeChanged { state.heights[index] = it.height.toFloat() }
        .zIndex(if (lifted) 1f else 0f)
        .pointerInput(Unit) {
            awaitEachGesture {
                val down = awaitFirstDown(requireUnconsumed = false)
                // Held 180 ms within the touch slop: lifted; moving earlier is a scroll.
                val held = withTimeoutOrNull(180L) {
                    var still = true
                    while (still) {
                        val e = awaitPointerEvent(PointerEventPass.Initial)
                        val c = e.changes.firstOrNull { it.id == down.id }
                        if (c == null || !c.pressed || (c.position - down.position).getDistance() > viewConfiguration.touchSlop) still = false
                    }
                    false
                } == null
                if (!held) return@awaitEachGesture
                state.dragging = latestIndex
                state.translation = 0f
                var total = 0f
                while (true) {
                    val e = awaitPointerEvent(PointerEventPass.Initial)
                    val c = e.changes.firstOrNull { it.id == down.id } ?: break
                    if (!c.pressed) { c.consume(); break }
                    total += c.position.y - c.previousPosition.y
                    state.translation = total
                    c.consume()
                }
                val from = latestIndex
                val to = state.target()
                if (to == from) state.reset() else {
                    state.dropped = true
                    state.onMove(from, to)
                }
            }
        }
        .graphicsLayer {
            translationY = if (lifted) state.translation else shift
            val s = if (lifted) 1.02f else 1f
            scaleX = s; scaleY = s
            shadowElevation = if (lifted) 8.dp.toPx() else 0f
        }
}

/**
 * `list(..).columns(n)`: a grid of [columns] equal columns (`LazyVerticalGrid`); horizontal
 * (`.horizontal().rows(n)`): [columns] equal rows (`LazyHorizontalGrid`). Pull to refresh (vertical),
 * `onEndReached`, scroll events, `scroll_ref` methods, viewable rows, the indicator and the keyboard
 * behavior of [RNList]. The generated header, footer, empty view and separators (between lines of
 * cells) span the grid (`GridItemSpan(maxLineSpan)`).
 */
@Composable
fun RNGrid(
    modifier: Modifier = Modifier,
    columns: Int,
    horizontal: Boolean = false,
    /** The first line at the bottom (end when horizontal): Compose's `reverseLayout`. */
    inverted: Boolean = false,
    indicators: Boolean = true,
    enabled: Boolean = true,
    columnGap: Float = 0f,
    rowGap: Float = 0f,
    contentPadding: PaddingValues = PaddingValues(),
    refreshing: Boolean = false,
    refreshTint: Long? = null,
    onRefresh: (() -> Unit)? = null,
    endThreshold: Float = 0.5f,
    onEndReached: (() -> Unit)? = null,
    keyboardPersistTaps: Boolean = false,
    keyboardDismiss: RNKeyboardDismiss = RNKeyboardDismiss.NONE,
    controller: RNScrollController? = null,
    lazyIndex: (Int) -> Int = { it },
    indexOfId: (String) -> Int = { -1 },
    initialIndex: Int = 0,
    startKey: Any? = null,
    autoscrollThreshold: Float? = null,
    viewableThreshold: Float = 0f,
    onViewable: ((RNViewable) -> Unit)? = null,
    rowOfKey: (Any) -> Int = { -1 },
    throttleMs: Int = 100,
    onScroll: ((RNScrollMetrics) -> Unit)? = null,
    onScrollBeginDrag: ((RNScrollMetrics) -> Unit)? = null,
    onScrollEndDrag: ((RNScrollMetrics) -> Unit)? = null,
    onMomentumScrollBegin: ((RNScrollMetrics) -> Unit)? = null,
    onMomentumScrollEnd: ((RNScrollMetrics) -> Unit)? = null,
    onContentSizeChange: ((RNScrollMetrics) -> Unit)? = null,
    content: androidx.compose.foundation.lazy.grid.LazyGridScope.() -> Unit,
) {
    val state = androidx.compose.foundation.lazy.grid.rememberLazyGridState(
        initialFirstVisibleItemIndex = if (initialIndex > 0) lazyIndex(initialIndex) else 0,
    )
    val density = LocalDensity.current.density
    val lazy = remember(state, horizontal, density) {
        RNLazy(
            horizontal, density,
            layout = {
                val info = state.layoutInfo
                RNLazyLayout(
                    info.visibleItemsInfo.map {
                        if (horizontal) RNLazyItem(it.index, it.key, it.offset.x, it.size.width, it.column)
                        else RNLazyItem(it.index, it.key, it.offset.y, it.size.height, it.row)
                    },
                    info.totalItemsCount, info.viewportEndOffset - info.viewportStartOffset,
                    info.beforeContentPadding, info.afterContentPadding,
                )
            },
            firstIndex = { state.firstVisibleItemIndex },
            firstOffset = { state.firstVisibleItemScrollOffset },
            jump = { i, animated -> if (animated) state.animateScrollToItem(i) else state.scrollToItem(i) },
            scrollBy = { px, animated -> if (animated) state.animateScrollBy(px) else state.scrollBy(px) },
        )
    }
    var cross by remember { androidx.compose.runtime.mutableIntStateOf(0) }
    val parts = rnLazyParts(
        lazy, state.interactionSource, { state.isScrollInProgress }, { cross }, indicators, controller,
        lazyIndex, indexOfId, { -1 }, startKey, autoscrollThreshold, viewableThreshold, onViewable, rowOfKey,
        throttleMs, onScroll, onScrollBeginDrag, onScrollEndDrag, onMomentumScrollBegin, onMomentumScrollEnd,
        onContentSizeChange,
    )
    val endReached by rememberUpdatedState(onEndReached)
    if (onEndReached != null) {
        LaunchedEffect(state, endThreshold) {
            // As in RNList: the rest estimated from the visible lines, once per item count.
            snapshotFlow {
                val l = lazy.layout()
                if (l.visible.isEmpty()) return@snapshotFlow null
                val (o, c, v) = lazy.estimate()
                (c - o - v <= endThreshold * v) to l.total
            }
                .distinctUntilChanged()
                .collect { v -> if (v != null && v.first) endReached?.invoke() }
        }
    }
    val grid: @Composable (Modifier) -> Unit = { gm ->
        val m = gm.rnScrollKeyboard(keyboardPersistTaps, keyboardDismiss)
            .onSizeChanged { cross = if (horizontal) it.height else it.width }
            .then(parts)
        val cells = androidx.compose.foundation.lazy.grid.GridCells.Fixed(columns)
        val between = androidx.compose.foundation.layout.Arrangement
        if (horizontal) androidx.compose.foundation.lazy.grid.LazyHorizontalGrid(
            rows = cells,
            modifier = m.fillMaxSize(),
            state = state,
            contentPadding = contentPadding,
            reverseLayout = inverted,
            horizontalArrangement = between.spacedBy(columnGap.dp),
            verticalArrangement = between.spacedBy(rowGap.dp),
            userScrollEnabled = enabled,
            content = content,
        )
        else androidx.compose.foundation.lazy.grid.LazyVerticalGrid(
            columns = cells,
            modifier = m.fillMaxSize(),
            state = state,
            contentPadding = contentPadding,
            reverseLayout = inverted,
            verticalArrangement = between.spacedBy(rowGap.dp),
            horizontalArrangement = between.spacedBy(columnGap.dp),
            userScrollEnabled = enabled,
            content = content,
        )
    }
    val fill = modifier.rnFillOffer(width = true, height = !horizontal)
    if (onRefresh == null) grid(fill)
    else RNPullRefresh(fill, refreshing, refreshTint, null, true, onRefresh) { grid(Modifier) }
}

/** A grid cell (or a header, footer, empty view, separator across the grid): as wide as its column
 * (as tall as its row in a horizontal grid). */
@Composable
fun RNGridItem(horizontal: Boolean = false, content: @Composable () -> Unit) {
    val m = if (horizontal) Modifier.fillMaxHeight() else Modifier.fillMaxWidth()
    androidx.compose.foundation.layout.Box(m, propagateMinConstraints = true) { content() }
}
