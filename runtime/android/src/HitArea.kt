// Touch areas: `hit_slop` / `hit_shape` from Rust. Same geometry as HitArea.swift (RealNativeRuntime).
// Compose hit-tests rectangles only, so the shape test and the expansion beyond the view's bounds
// (PointerInputModifierNode.touchBoundsExpansion) are done by our own pointer node.
package dev.realnative.runtime

import kotlinx.coroutines.launch
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.PressInteraction
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.PointerEvent
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerId
import androidx.compose.ui.input.pointer.changedToDown
import androidx.compose.ui.input.pointer.changedToUp
import androidx.compose.ui.input.pointer.changedToDownIgnoreConsumed
import androidx.compose.ui.input.pointer.changedToUpIgnoreConsumed
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.node.PointerInputModifierNode
import androidx.compose.ui.node.TouchBoundsExpansion
import androidx.compose.ui.node.requireDensity
import androidx.compose.ui.node.requireLayoutCoordinates
import androidx.compose.ui.unit.IntSize
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/** Minimum touch target on both platforms (≥ Apple's 44 pt, = Material's 48 dp). */
const val RN_MIN_TOUCH = 48f

sealed class RNHitShape {
    data object Rect : RNHitShape()
    data object Circle : RNHitShape()
    data object Capsule : RNHitShape()
    data class RoundedRect(val radius: Float) : RNHitShape()
}

/** Growth of the touch box on each side (dp): `slop`, and at least up to [RN_MIN_TOUCH]. */
fun rnHitExpansion(width: Float, height: Float, slop: Float): Pair<Float, Float> =
    Pair(max(max(slop, (RN_MIN_TOUCH - width) / 2), 0f), max(max(slop, (RN_MIN_TOUCH - height) / 2), 0f))

/** Whether point (x, y) — dp, relative to the view's top-left — is inside the touch area. */
fun rnInHitArea(x: Float, y: Float, width: Float, height: Float, slop: Float, shape: RNHitShape): Boolean {
    val (dx, dy) = rnHitExpansion(width, height, slop)
    val l = -dx; val t = -dy; val w = width + 2 * dx; val h = height + 2 * dy
    if (x < l || y < t || x > l + w || y > t + h) return false
    fun inRounded(r: Float): Boolean {
        val cx = min(max(x, l + r), l + w - r)
        val cy = min(max(y, t + r), t + h - r)
        val ddx = x - cx; val ddy = y - cy
        return ddx * ddx + ddy * ddy <= r * r
    }
    return when (shape) {
        RNHitShape.Rect -> true
        RNHitShape.Circle -> {
            val nx = (x - (l + w / 2)) / (w / 2); val ny = (y - (t + h / 2)) / (h / 2)
            nx * nx + ny * ny <= 1f
        }
        RNHitShape.Capsule -> inRounded(min(w, h) / 2)
        is RNHitShape.RoundedRect -> inRounded(min(shape.radius + max(dx, dy), min(w, h) / 2))
    }
}

/** Tap handling with an expanded, shaped touch area; reports pressed state for visual feedback. */
internal fun Modifier.rnTap(
    enabled: Boolean,
    slop: Float,
    shape: RNHitShape,
    onPressedChange: (Boolean) -> Unit,
    onClick: () -> Unit,
    onLongPress: (() -> Unit)? = null,
    /** Gets the press as interactions too, for an `indication` (a ripple from the touch point). */
    interactions: MutableInteractionSource? = null,
): Modifier = this.then(TapElement(enabled, slop, shape, onPressedChange, onClick, onLongPress, interactions))

private data class TapElement(
    val enabled: Boolean,
    val slop: Float,
    val shape: RNHitShape,
    val onPressedChange: (Boolean) -> Unit,
    val onClick: () -> Unit,
    val onLongPress: (() -> Unit)?,
    val interactions: MutableInteractionSource?,
) : ModifierNodeElement<TapNode>() {
    override fun create() = TapNode(enabled, slop, shape, onPressedChange, onClick, onLongPress, interactions)
    override fun update(node: TapNode) {
        node.enabled = enabled; node.slop = slop; node.shape = shape
        node.onPressedChange = onPressedChange; node.onClick = onClick; node.onLongPress = onLongPress
        node.interactions = interactions
    }
}

private class TapNode(
    var enabled: Boolean,
    var slop: Float,
    var shape: RNHitShape,
    var onPressedChange: (Boolean) -> Unit,
    var onClick: () -> Unit,
    var onLongPress: (() -> Unit)?,
    var interactions: MutableInteractionSource?,
) : Modifier.Node(), PointerInputModifierNode {
    private var press: PressInteraction.Press? = null

    private fun pressed(at: Offset) {
        onPressedChange(true)
        val source = interactions ?: return
        val p = PressInteraction.Press(at)
        press = p
        coroutineScope.launch { source.emit(p) }
    }

    /** The press ends: released (it may click) or cancelled (a scroll took it). */
    private fun unpressed(cancelled: Boolean) {
        onPressedChange(false)
        val p = press ?: return
        press = null
        val source = interactions ?: return
        coroutineScope.launch { source.emit(if (cancelled) PressInteraction.Cancel(p) else PressInteraction.Release(p)) }
    }

    private var down: PointerId? = null
    /// Held for 0.5 s: the long press ran and the release does not click.
    private var longFired = false
    private var longJob: kotlinx.coroutines.Job? = null

    override val touchBoundsExpansion: TouchBoundsExpansion
        get() {
            if (!isAttached) return TouchBoundsExpansion.None
            val d = requireDensity().density
            val size = requireLayoutCoordinates().size
            val (dx, dy) = rnHitExpansion(size.width / d, size.height / d, slop)
            val x = (dx * d).roundToInt(); val y = (dy * d).roundToInt()
            return TouchBoundsExpansion(x, y, x, y)
        }

    override fun onPointerEvent(pointerEvent: PointerEvent, pass: PointerEventPass, bounds: IntSize) {
        if (!enabled) return
        val d = requireDensity().density
        for (c in pointerEvent.changes) {
            when (pass) {
                // Moves are not consumed, so a parent scroll can take the drag (as `detectTapGestures`).
                PointerEventPass.Main -> {
                    val inside = rnInHitArea(c.position.x / d, c.position.y / d, bounds.width / d, bounds.height / d, slop, shape)
                    when {
                        down == null && c.changedToDown() && inside -> {
                            down = c.id; c.consume(); pressed(c.position)
                            longFired = false
                            val long = onLongPress
                            if (long != null) {
                                val id = c.id
                                longJob = coroutineScope.launch {
                                    kotlinx.coroutines.delay(500)
                                    if (down == id) { longFired = true; unpressed(cancelled = false); long() }
                                }
                            }
                        }
                        c.id == down && c.changedToUpIgnoreConsumed() -> {
                            down = null; longJob?.cancel(); unpressed(cancelled = !inside)
                            if (inside && !c.isConsumed && !longFired) { c.consume(); onClick() }
                        }
                    }
                }
                // A parent consumed the move (it started scrolling): the press is cancelled.
                PointerEventPass.Final ->
                    if (c.id == down && c.pressed && !c.changedToDownIgnoreConsumed() && c.isConsumed) {
                        down = null; longJob?.cancel(); unpressed(cancelled = true)
                    }
                else -> {}
            }
        }
    }

    override fun onCancelPointerInput() {
        longJob?.cancel()
        if (down != null) { down = null; unpressed(cancelled = true) }
    }
}
