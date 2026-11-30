package dev.realnative.runtime

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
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
 * Lazily built rows: `LazyColumn` / `LazyRow` with keys, pull to refresh (Material
 * indicator, as the scroll view) and `onEndReached`.
 */
@Composable
fun RNList(
    modifier: Modifier = Modifier,
    horizontal: Boolean = false,
    /** The first row at the bottom (end when horizontal): Compose's `reverseLayout`. */
    inverted: Boolean = false,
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
    content: LazyListScope.() -> Unit,
) {
    val state = rememberLazyListState()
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
        if (horizontal) LazyRow(m.fillMaxWidth(), state = state, contentPadding = contentPadding, reverseLayout = inverted, content = content)
        else androidx.compose.runtime.CompositionLocalProvider(LocalRNReorder provides (if (onReorder != null) reorder else null)) {
            LazyColumn(
                m.fillMaxSize(), state = state, contentPadding = contentPadding, reverseLayout = inverted,
                userScrollEnabled = reorder.dragging == null, content = content,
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
