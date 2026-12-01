// `scroll(..)` from Rust: a scroll view with the props, events and methods listed in the scroll
// parity table. Mirrors Scroll.swift.
// Nested scroll views (either axis) use Compose nested scrolling. Nothing here crosses into Rust per
// frame: `onScroll` is throttled (`throttleMs`, at least 50 ms, checked by the generator).
package dev.realnative.runtime

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.gestures.FlingBehavior
import androidx.compose.foundation.gestures.ScrollableDefaults
import androidx.compose.foundation.gestures.snapping.SnapLayoutInfoProvider
import androidx.compose.foundation.gestures.snapping.rememberSnapFlingBehavior
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.rememberOverscrollEffect
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.unit.Velocity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.material3.pulltorefresh.pullToRefresh
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.ui.Alignment
import androidx.compose.foundation.interaction.DragInteraction
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.constrainHeight
import androidx.compose.ui.unit.constrainWidth
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

/** Release speed (dp/s) below which a paging scroll view settles on the nearest page. */
private const val MinPagingFlingDp = 400f

/** Scroll metrics in dp: content offset, content size, viewport size. */
data class RNScrollMetrics(
    val x: Double, val y: Double,
    val contentWidth: Double, val contentHeight: Double,
    val viewportWidth: Double, val viewportHeight: Double,
)

/**
 * Methods of a `ui.scroll_ref()`: scrollTo, scrollToEnd, flashScrollIndicators; on a list also to a
 * row (by index or id) or a section header. The scroll view or list it is attached to is the [Target].
 */
class RNScrollController {
    internal interface Target {
        fun to(x: Float, y: Float, animated: Boolean)
        fun toEnd(animated: Boolean)
        fun toIndex(index: Int, position: Float, animated: Boolean) {}
        fun toId(id: String, position: Float, animated: Boolean) {}
        fun toSection(index: Int, animated: Boolean) {}
    }

    internal var target: Target? = null
    internal var flash by mutableIntStateOf(0)

    fun scrollTo(x: Float, y: Float, animated: Boolean) { target?.to(x, y, animated) }
    fun scrollToEnd(animated: Boolean) { target?.toEnd(animated) }
    fun flashIndicators() { flash++ }
    fun scrollToIndex(index: Int, position: Float = 0f, animated: Boolean) { target?.toIndex(index, position, animated) }
    fun scrollToId(id: String, position: Float = 0f, animated: Boolean) { target?.toId(id, position, animated) }
    fun scrollToSection(index: Int, animated: Boolean) { target?.toSection(index, animated) }
}

/**
 * Scroll events of a scroll view or list, as in [RNScroll]: drag begin / end, momentum begin / end
 * (a fling after the finger lifts), `onScroll` at most every [throttleMs] (the last offset always
 * delivered) and content size changes ([size] changing). Nothing crosses into Rust per frame.
 */
@Composable
internal fun RNScrollEvents(
    interactions: androidx.compose.foundation.interaction.InteractionSource,
    isScrolling: () -> Boolean,
    position: () -> Any,
    size: () -> Any?,
    metrics: () -> RNScrollMetrics,
    throttleMs: Int,
    onScroll: ((RNScrollMetrics) -> Unit)?,
    onScrollBeginDrag: ((RNScrollMetrics) -> Unit)?,
    onScrollEndDrag: ((RNScrollMetrics) -> Unit)?,
    onMomentumScrollBegin: ((RNScrollMetrics) -> Unit)?,
    onMomentumScrollEnd: ((RNScrollMetrics) -> Unit)?,
    onContentSizeChange: ((RNScrollMetrics) -> Unit)?,
) {
    val events = rememberUpdatedState(listOf(onScroll, onScrollBeginDrag, onScrollEndDrag,
        onMomentumScrollBegin, onMomentumScrollEnd, onContentSizeChange))
    val m = rememberUpdatedState(metrics)
    if (events.value.all { it == null }) return
    LaunchedEffect(interactions) {
        var momentum = false
        launch {
            interactions.interactions.collect { i ->
                when (i) {
                    is DragInteraction.Start -> events.value[1]?.invoke(m.value())
                    is DragInteraction.Stop, is DragInteraction.Cancel -> {
                        events.value[2]?.invoke(m.value())
                        withFrameNanos { }
                        // Moving again soon after the finger lifted: a fling (or a snap/paging settle).
                        // A parent in the nested-scroll chain (pull to refresh) can delay the fling by
                        // a few frames, so wait briefly rather than check one frame.
                        val moving = isScrolling() || withTimeoutOrNull(150) {
                            snapshotFlow { isScrolling() }.first { it }
                        } == true
                        if (moving && !momentum) {
                            momentum = true; events.value[3]?.invoke(m.value())
                        }
                    }
                }
            }
        }
        launch {
            snapshotFlow { isScrolling() }.collect { moving ->
                if (!moving && momentum) { momentum = false; events.value[4]?.invoke(m.value()) }
            }
        }
        launch {
            var last = 0L; var trailing: Job? = null
            // Only movement: no event when the view appears (as iOS).
            snapshotFlow { position() }.drop(1).collect {
                val f = events.value[0] ?: return@collect
                val now = System.currentTimeMillis()
                if (now - last >= throttleMs) {
                    trailing?.cancel(); trailing = null; last = now; f(m.value())
                } else if (trailing == null) {
                    // The last offset is always delivered, once the interval has passed.
                    trailing = launch {
                        delay(throttleMs - (now - last))
                        last = System.currentTimeMillis(); trailing = null; events.value[0]?.invoke(m.value())
                    }
                }
            }
        }
        launch {
            snapshotFlow { size() }.collect { if (it != null) events.value[5]?.invoke(m.value()) }
        }
    }
}

@Composable
fun RNScroll(
    modifier: Modifier = Modifier,
    horizontal: Boolean = false,
    paging: Boolean = false,
    indicators: Boolean = true,
    enabled: Boolean = true,
    snapInterval: Float? = null,
    snapOffsets: List<Float>? = null,
    snapAlignment: RNSnapAlignment = RNSnapAlignment.START,
    snapToStart: Boolean = true,
    snapToEnd: Boolean = true,
    disableIntervalMomentum: Boolean = false,
    decelerationRate: Float? = null,
    contentInset: PaddingValues? = null,
    indicatorInsets: PaddingValues? = null,
    centerContent: Boolean = false,
    /** The content is at least as large as the viewport along the scroll axis (`flex(..)` on it). */
    fillViewport: Boolean = false,
    bounces: Boolean = true,
    alwaysBounce: Boolean? = null,
    refreshing: Boolean = false,
    refreshTint: Long? = null,
    refreshTitle: String? = null,
    refreshEnabled: Boolean = true,
    onRefresh: (() -> Unit)? = null,
    controller: RNScrollController? = null,
    contentOffsetX: Float? = null,
    contentOffsetY: Float? = null,
    throttleMs: Int = 100,
    /** Taps inside leave the keyboard up (by default a tap nothing inside takes hides it). */
    keyboardPersistTaps: Boolean = false,
    keyboardDismiss: RNKeyboardDismiss = RNKeyboardDismiss.NONE,
    onScroll: ((RNScrollMetrics) -> Unit)? = null,
    onScrollBeginDrag: ((RNScrollMetrics) -> Unit)? = null,
    onScrollEndDrag: ((RNScrollMetrics) -> Unit)? = null,
    onMomentumScrollBegin: ((RNScrollMetrics) -> Unit)? = null,
    onMomentumScrollEnd: ((RNScrollMetrics) -> Unit)? = null,
    onContentSizeChange: ((RNScrollMetrics) -> Unit)? = null,
    content: @Composable () -> Unit,
) {
    val density = LocalDensity.current.density
    val dir = LocalLayoutDirection.current
    // Insets in dp: content (inside the scroll range) and indicators.
    val ci = contentInset ?: PaddingValues()
    val inL = ci.calculateLeftPadding(dir).value; val inR = ci.calculateRightPadding(dir).value
    val inT = ci.calculateTopPadding().value; val inB = ci.calculateBottomPadding().value
    val startIn = if (horizontal) inL else inT
    val endIn = if (horizontal) inR else inB
    // At rest at the start the inset shows (offset -start); an explicit offset is from the content start.
    val offset = if (horizontal) contentOffsetX else contentOffsetY
    val initial = (((offset ?: -startIn) + startIn) * density).roundToInt().coerceAtLeast(0)
    val state = rememberScrollState(initial)
    val scope = rememberCoroutineScope()
    var viewport by remember { mutableStateOf(IntSize.Zero) }
    // The content as measured (px, insets excluded) and where `centerContent` put it along the scroll axis.
    var contentPx by remember { mutableStateOf(IntSize.Zero) }
    var centerShiftPx by remember { mutableIntStateOf(0) }
    if (controller != null) {
        controller.target = object : RNScrollController.Target {
            override fun to(x: Float, y: Float, animated: Boolean) {
                val px = (((if (horizontal) x else y) + startIn) * density).roundToInt().coerceIn(0, state.maxValue)
                scope.launch { if (animated) state.animateScrollTo(px) else state.scrollTo(px) }
            }
            override fun toEnd(animated: Boolean) {
                scope.launch { if (animated) state.animateScrollTo(state.maxValue) else state.scrollTo(state.maxValue) }
            }
        }
    }

    // Offsets as the app sees them (dp): 0 at the content start, so negative while a content inset or
    // centred content leaves space before it (as UIKit). Content size = the measured content.
    fun metrics(): RNScrollMetrics {
        val d = density.toDouble()
        val main = state.value / d - startIn - centerShiftPx / d
        val cw = contentPx.width / d; val ch = contentPx.height / d
        val w = viewport.width / d; val h = viewport.height / d
        return if (horizontal) RNScrollMetrics(main, 0.0, cw, ch, w, h)
               else RNScrollMetrics(0.0, main, cw, ch, w, h)
    }

    RNScrollEvents(
        state.interactionSource, { state.isScrollInProgress }, { state.value },
        {
            val vp = state.viewportSize
            if (vp > 0 && viewport != IntSize.Zero && contentPx != IntSize.Zero) Triple(contentPx, vp, viewport) else null
        },
        ::metrics, throttleMs, onScroll, onScrollBeginDrag, onScrollEndDrag, onMomentumScrollBegin, onMomentumScrollEnd,
        onContentSizeChange,
    )

    val snapping = paging || snapInterval != null || snapOffsets != null
    val fling = if (snapping || decelerationRate != null) {
        rememberSnapFling(
            state, density, paging, snapInterval?.toDouble(), snapOffsets?.map { it.toDouble() }, snapAlignment,
            snapToStart, snapToEnd, paging || disableIntervalMomentum, decelerationRate?.toDouble(),
        )
    } else ScrollableDefaults.flingBehavior()
    // Shown while scrolling (or flashed), then faded out, like the iOS indicators.
    var flashing by remember { mutableStateOf(false) }
    LaunchedEffect(controller?.flash) {
        if ((controller?.flash ?: 0) > 0) { flashing = true; delay(1000); flashing = false }
    }
    val alpha by animateFloatAsState(
        if (indicators && (state.isScrollInProgress || flashing)) 1f else 0f,
        tween(if (state.isScrollInProgress || flashing) 150 else 600),
        label = "rnScrollIndicator",
    )
    // Edge effect (Android stretch / glow): none with `bounces = false`.
    // Compose shows it only when there is something to scroll (overScrollMode="auto"); with
    // `alwaysBounce = true` (overScrollMode="always") drags on content that fits are fed to the same effect.
    val overscroll = if (bounces) rememberOverscrollEffect() else null
    val fits = state.maxValue == 0 && state.viewportSize > 0
    val feedFitting = overscroll != null && alwaysBounce == true && fits && enabled
    val bounceFitting = if (feedFitting) {
        val axis = if (horizontal) Orientation.Horizontal else Orientation.Vertical
        fun vec(d: Float) = if (horizontal) Offset(d, 0f) else Offset(0f, d)
        Modifier.draggable(
            rememberDraggableState { d -> overscroll.applyToScroll(vec(d), NestedScrollSource.UserInput) { Offset.Zero } },
            axis,
            onDragStopped = { v ->
                overscroll.applyToFling(if (horizontal) Velocity(v, 0f) else Velocity(0f, v)) { Velocity.Zero }
            },
        )
    } else Modifier
    val outer = modifier
        .rnFillOffer(width = true, height = !horizontal)
        .onSizeChanged { viewport = it }
    val scroll = bounceFitting
        .drawWithContent {
            drawContent()
            val vp = if (horizontal) size.width else size.height
            val max = state.maxValue.toFloat()
            if (alpha == 0f || max <= 0f || vp <= 0f) return@drawWithContent
            val thickness = 3.dp.toPx(); val inset = 2.dp.toPx()
            // Indicator insets: the track starts and ends further in, and moves off the edge.
            val ii = indicatorInsets ?: PaddingValues()
            val iL = ii.calculateLeftPadding(dir).toPx(); val iR = ii.calculateRightPadding(dir).toPx()
            val iT = ii.calculateTopPadding().toPx(); val iB = ii.calculateBottomPadding().toPx()
            val (from, to) = if (horizontal) iL to iR else iT to iB
            val track = vp - 2 * inset - from - to
            if (track <= 0f) return@drawWithContent
            val length = maxOf(track * vp / (vp + max), minOf(24.dp.toPx(), track))
            val pos = from + inset + (track - length) * (state.value / max)
            val color = Color(0f, 0f, 0f, 0.35f * alpha)
            if (horizontal) drawRoundRect(color, Offset(pos, size.height - iB - inset - thickness), Size(length, thickness), CornerRadius(thickness / 2))
            else drawRoundRect(color, Offset(size.width - iR - inset - thickness, pos), Size(thickness, length), CornerRadius(thickness / 2))
        }
        .rnScrollKeyboard(keyboardPersistTaps, keyboardDismiss)
        .let {
            // While the content fits, the drag goes to `bounceFitting` (nothing to scroll anyway).
            if (horizontal) it.horizontalScroll(state, overscroll, enabled && !feedFitting, fling)
            else it.verticalScroll(state, overscroll, enabled && !feedFitting, fling)
        }
    // Vertical: content exactly as wide as the viewport (minus the side insets); horizontal: content at
    // its own size. Content insets are space inside the scrolled area; `centerContent` centres content
    // smaller than the viewport along the scroll axis.
    val body: @Composable (Modifier) -> Unit = { mod ->
        Layout(content, mod) { measurables, c ->
            val l = (inL * density).roundToInt(); val r = (inR * density).roundToInt()
            val t = (inT * density).roundToInt(); val b = (inB * density).roundToInt()
            // `fillViewport`: the viewport (last layout) as the content's minimum along the scroll axis.
            val minW = if (fillViewport && horizontal) (viewport.width - l - r).coerceAtLeast(0) else 0
            val minH = if (fillViewport && !horizontal) (viewport.height - t - b).coerceAtLeast(0) else 0
            val cc = if (horizontal) {
                Constraints(minWidth = minW, maxHeight = if (c.hasBoundedHeight) (c.maxHeight - t - b).coerceAtLeast(0) else Constraints.Infinity)
            } else if (c.hasBoundedWidth) {
                val w = (c.maxWidth - l - r).coerceAtLeast(0); Constraints(minWidth = w, maxWidth = w, minHeight = minH)
            } else Constraints()  // intrinsic measurement
            val ps = measurables.map { it.measure(cc) }
            val cw = ps.maxOfOrNull { it.width } ?: 0
            val ch = ps.maxOfOrNull { it.height } ?: 0
            var w = cw + l + r; var h = ch + t + b
            var dx = 0; var dy = 0
            if (centerContent) {
                if (horizontal && w < viewport.width) { dx = (viewport.width - w) / 2; w = viewport.width }
                if (!horizontal && h < viewport.height) { dy = (viewport.height - h) / 2; h = viewport.height }
            }
            layout(c.constrainWidth(w), c.constrainHeight(h)) {
                ps.forEach { it.place(l + dx, t + dy) }
                // Recorded when placed, not when measured: intrinsic measurement runs the measure block
                // with other constraints, and state written there would re-trigger layout forever.
                val measured = IntSize(cw, ch)
                if (contentPx != measured) contentPx = measured
                if (centerShiftPx != dx + dy) centerShiftPx = dx + dy
            }
        }
    }
    if (onRefresh == null) body(outer.then(scroll)) else RNPullRefresh(outer, refreshing, refreshTint, refreshTitle, refreshEnabled, onRefresh) {
        body(Modifier.fillMaxSize().then(scroll))
    }
}

/**
 * Pull to refresh with Compose Material's indicator (the Android system look). `refreshing` is controlled by the app and also shows the indicator
 * without a pull.
 *
 * `title`: Material's indicator has none (iOS's refresh control does), so it is drawn under the spinner
 * on a container of the indicator's color, moving and fading in with it (Material's indicator offset:
 * `distanceFraction * IndicatorMaxDistance - 40 dp`). Text in the tint color, as on iOS.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun RNPullRefresh(
    modifier: Modifier, refreshing: Boolean, tint: Long?, title: String?, enabled: Boolean, onRefresh: () -> Unit,
    content: @Composable () -> Unit,
) {
    val state = rememberPullToRefreshState()
    val color = tint?.let { rnColor(it) } ?: PullToRefreshDefaults.indicatorColor
    Box(modifier.pullToRefresh(isRefreshing = refreshing, state = state, enabled = enabled, onRefresh = onRefresh)) {
        content()
        PullToRefreshDefaults.Indicator(
            state = state,
            isRefreshing = refreshing,
            modifier = Modifier.align(Alignment.TopCenter),
            color = color,
        )
        if (title != null) {
            val shown = state.distanceFraction > 0f || refreshing
            if (shown) {
                Text(
                    title,
                    color = color,
                    style = MaterialTheme.typography.labelMedium,
                    modifier = Modifier
                        .align(Alignment.TopCenter)
                        .graphicsLayer {
                            val f = state.distanceFraction.coerceIn(0f, 1f)
                            translationY = state.distanceFraction * PullToRefreshDefaults.IndicatorMaxDistance.toPx() +
                                6.dp.toPx()
                            alpha = f
                            shadowElevation = PullToRefreshDefaults.Elevation.toPx()
                            shape = RoundedCornerShape(50)
                            clip = true
                        }
                        .background(PullToRefreshDefaults.indicatorContainerColor, RoundedCornerShape(50))
                        .padding(horizontal = 12.dp, vertical = 4.dp),
                )
            }
        }
    }
}

/**
 * Where a released scroll view comes to rest (`RNSnap`, shared with iOS): the fling's natural travel
 * scaled for the deceleration rate (none when only the next point counts: paging,
 * `disable_interval_momentum`), then a snap point. Paging = points every viewport, next only. A
 * release slower than [MinPagingFlingDp] settles on the nearest point.
 */
@Composable
private fun rememberSnapFling(
    state: ScrollState, density: Float, paging: Boolean, interval: Double?, offsets: List<Double>?,
    align: RNSnapAlignment, toStart: Boolean, toEnd: Boolean, nextOnly: Boolean, rate: Double?,
): FlingBehavior {
    val minFling = MinPagingFlingDp * density
    val snaps = paging || interval != null || offsets != null
    val provider = remember(state, density, paging, interval, offsets, align, toStart, toEnd, nextOnly, rate) {
        object : SnapLayoutInfoProvider {
            override fun calculateApproachOffset(velocity: Float, decayOffset: Float): Float =
                if (snaps && nextOnly) 0f else decayOffset * (rate?.let { RNSnap.decelerationFactor(it).toFloat() } ?: 1f)

            override fun calculateSnapOffset(velocity: Float): Float {
                if (!snaps) return 0f
                val viewport = state.viewportSize / density.toDouble()
                if (viewport <= 0) return 0f
                val cur = state.value / density.toDouble()
                val max = state.maxValue / density.toDouble()
                val points = if (paging) RNSnap.points(viewport, null, RNSnapAlignment.START, viewport, max)
                             else RNSnap.points(interval, offsets, align, viewport, max, toStart, toEnd)
                val direction = when { velocity > minFling -> 1; velocity < -minFling -> -1; else -> 0 }
                val target = RNSnap.target(
                    points, cur, cur, direction, nextOnly,
                    if (toStart || offsets == null) null else offsets.first(),
                    if (toEnd || offsets == null) null else offsets.last(),
                )
                return (target.coerceIn(0.0, max) * density - state.value).toFloat()
            }
        }
    }
    return rememberSnapFlingBehavior(provider)
}
