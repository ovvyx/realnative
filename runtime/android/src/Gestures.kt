package dev.realnative.runtime

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import kotlinx.coroutines.launch
import kotlin.math.abs

/** The way the finger moves. */
enum class RNSwipe { LEFT, RIGHT, UP, DOWN }

/** Thresholds shared with iOS (`Gestures.swift`), in dp. */
private object RNSwipeLimits {
    const val DISTANCE = 50f
    /** A fling: velocity × 0.25 s (as iOS predicts the end of a drag) at least this far. */
    const val FLING = 200f
}

/** Double tap and swipes (`on_double_tap`, `on_swipe`). */
@Composable
fun Modifier.rnGestures(
    doubleTap: (() -> Unit)? = null,
    swipes: Map<RNSwipe, () -> Unit> = emptyMap(),
): Modifier {
    val d = LocalDensity.current.density
    val current = rememberUpdatedState(swipes)
    val tap = rememberUpdatedState(doubleTap)
    var m = this
    if (doubleTap != null) {
        m = m.pointerInput(Unit) { detectTapGestures(onDoubleTap = { tap.value?.invoke() }) }
    }
    val horizontal = RNSwipe.LEFT in swipes || RNSwipe.RIGHT in swipes
    val vertical = RNSwipe.UP in swipes || RNSwipe.DOWN in swipes
    if (horizontal) {
        m = m.pointerInput(Unit) {
            var total = 0f
            val tracker = VelocityTracker()
            detectHorizontalDragGestures(
                onDragStart = { total = 0f; tracker.resetTracking() },
                onDragEnd = {
                    val v = tracker.calculateVelocity().x / d
                    val w = total / d
                    val projected = w + v * 0.25f
                    val dir = when {
                        w > RNSwipeLimits.DISTANCE || projected > RNSwipeLimits.FLING -> RNSwipe.RIGHT
                        w < -RNSwipeLimits.DISTANCE || projected < -RNSwipeLimits.FLING -> RNSwipe.LEFT
                        else -> null
                    }
                    dir?.let { current.value[it] }?.invoke()
                },
            ) { change, dx ->
                total += dx
                tracker.addPosition(change.uptimeMillis, change.position)
                change.consume()
            }
        }
    }
    if (vertical) {
        m = m.pointerInput(Unit) {
            var total = 0f
            val tracker = VelocityTracker()
            detectVerticalDragGestures(
                onDragStart = { total = 0f; tracker.resetTracking() },
                onDragEnd = {
                    val h = total / d
                    val projected = h + tracker.calculateVelocity().y / d * 0.25f
                    val dir = when {
                        h > RNSwipeLimits.DISTANCE || projected > RNSwipeLimits.FLING -> RNSwipe.DOWN
                        h < -RNSwipeLimits.DISTANCE || projected < -RNSwipeLimits.FLING -> RNSwipe.UP
                        else -> null
                    }
                    dir?.let { current.value[it] }?.invoke()
                },
            ) { change, dy ->
                total += dy
                tracker.addPosition(change.uptimeMillis, change.position)
                change.consume()
            }
        }
    }
    if (swipes.isNotEmpty()) {
        // TalkBack: swipes are custom actions.
        m = m.semantics {
            customActions = swipes.keys.sortedBy { it.ordinal }.map { dir ->
                CustomAccessibilityAction(
                    when (dir) { RNSwipe.LEFT -> "Swipe left"; RNSwipe.RIGHT -> "Swipe right"; RNSwipe.UP -> "Swipe up"; RNSwipe.DOWN -> "Swipe down" },
                ) { current.value[dir]?.invoke(); true }
            }
        }
    }
    return m
}
