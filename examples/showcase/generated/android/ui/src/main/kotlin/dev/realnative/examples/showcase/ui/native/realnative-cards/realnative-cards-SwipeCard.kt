package dev.realnative.examples.showcase.ui

import android.provider.Settings
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.clearAndSetSemantics
import dev.realnative.runtime.LocalRNInheritedActions
import dev.realnative.runtime.rnFillOffer
import androidx.compose.runtime.CompositionLocalProvider
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.abs

/**
 * `swipe_card(..)` of the `cards` module: the card follows the finger, tilting up to ±15° and
 * shrinking to 80 % across a width; each stamp fades in while it is dragged to its side (fully shown
 * at a tenth of the width). Let go past a fifth of the width (or flung), it flies off: [onRelease]
 * runs at once, [onLeft] / [onRight] when it is gone. Otherwise it springs back. TalkBack: the two
 * labels are actions of the pressable inside the card. Twin of `SwipeCardView` in `views/ios/SwipeCard.swift`.
 *
 * The drag lives in plain state read only while drawing, and the card is drawn once into a moving
 * texture: no recomposition or text rasterization per frame, smooth on low-end phones.
 */
@Composable
fun SwipeCardView(
    content: @Composable () -> Unit,
    leftStamp: @Composable () -> Unit,
    rightStamp: @Composable () -> Unit,
    leftLabel: String,
    rightLabel: String,
    onLeft: () -> Unit,
    onRight: () -> Unit,
    onRelease: () -> Unit,
    hint: Boolean,
    modifier: Modifier,
) {
    val d = LocalDensity.current.density
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val x = remember { Animatable(0f) }
    val y = remember { Animatable(0f) }
    var width by remember { mutableFloatStateOf(1f) }
    // The finger's offset during a drag; `x`/`y` animate the rest (hint, fly-off, return).
    var dragX by remember { mutableFloatStateOf(0f) }
    var dragY by remember { mutableFloatStateOf(0f) }
    val share by remember { derivedStateOf { ((x.value + dragX) / width).coerceIn(-1f, 1f) } }
    // The user touched the card: the hint stops.
    var touched by remember { mutableStateOf(false) }
    // Let go past the limit: flying off, no more drags.
    var gone by remember { mutableStateOf(false) }
    LaunchedEffect(hint) {
        // Right, back, left, back, 600 ms each, a second after the card appears; not with animations off.
        val animations = Settings.Global.getFloat(context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f)
        if (!hint || animations == 0f) return@LaunchedEffect
        delay(1000)
        for (to in listOf(width * HINT, 0f, -width * HINT, 0f)) {
            if (touched) return@LaunchedEffect
            x.animateTo(to, tween(600))
        }
    }
    val left by rememberUpdatedState(onLeft)
    val right by rememberUpdatedState(onRight)
    val release by rememberUpdatedState(onRelease)
    Box(
        // The whole offered size, as `.frame(maxWidth: .infinity, maxHeight: .infinity)` on iOS: the
        // parent's layout reads `rnFillOffer`, `fillMaxSize` passes it to the card inside.
        modifier
            .rnFillOffer(width = true, height = true)
            .fillMaxSize()
            .onSizeChanged { width = it.width.toFloat().coerceAtLeast(1f) }
            // The gesture before the transform: positions and velocity in the screen's frame, not in
            // the moving, tilted card's.
            .pointerInput(Unit) {
                val tracker = VelocityTracker()
                detectDragGestures(
                    onDragStart = start@{
                        if (gone) return@start
                        touched = true
                        tracker.resetTracking()
                        // Caught mid-animation: the card stays where it is and follows the finger.
                        scope.launch(start = CoroutineStart.UNDISPATCHED) { x.stop(); y.stop() }
                    },
                    onDragEnd = end@{
                        if (gone) return@end
                        val w = x.value + dragX
                        val projected = w / d + tracker.calculateVelocity().x / d * 0.25f
                        val limit = width * CARD
                        val toRight = w > limit || projected > FLING
                        val toLeft = w < -limit || projected < -FLING
                        gone = toRight || toLeft
                        // The drag offset moves into the animated values in the same frame.
                        scope.launch(start = CoroutineStart.UNDISPATCHED) {
                            x.snapTo(w)
                            y.snapTo(y.value + dragY)
                            dragX = 0f
                            dragY = 0f
                            if (toRight || toLeft) {
                                release()
                                launch { y.animateTo(if (toRight) -50f * d else 50f * d, tween(300)) }
                                x.animateTo((if (toRight) 1.65f else -1.65f) * width, tween(300))
                                if (toRight) right() else left()
                                // Without a new key the same view stays: back in place once the new content is in.
                                delay(RETURN_AFTER_MS)
                                x.snapTo(0f)
                                y.snapTo(0f)
                                gone = false
                            } else {
                                launch { y.animateTo(0f, spring(dampingRatio = 0.7f, stiffness = 320f)) }
                                x.animateTo(0f, spring(dampingRatio = 0.7f, stiffness = 320f))
                            }
                        }
                    },
                    onDragCancel = cancel@{
                        if (gone) return@cancel
                        scope.launch(start = CoroutineStart.UNDISPATCHED) {
                            x.snapTo(x.value + dragX); y.snapTo(y.value + dragY); dragX = 0f; dragY = 0f
                            launch { y.animateTo(0f) }
                            x.animateTo(0f)
                        }
                    },
                ) { change, drag ->
                    if (gone) return@detectDragGestures
                    tracker.addPosition(change.uptimeMillis, change.position)
                    change.consume()
                    // Plain state, read only while drawing: no coroutine per touch event.
                    dragX += drag.x
                    dragY += drag.y
                }
            }
            .graphicsLayer {
                translationX = x.value + dragX
                translationY = y.value + dragY
                rotationZ = share * TILT
                val s = 1f - abs(share) * SHRINK
                scaleX = s
                scaleY = s
                // Drawn once into a texture that moves: a tilted, scaled layer otherwise rasterizes
                // its text again every frame.
                compositingStrategy = CompositingStrategy.Offscreen
            },
        propagateMinConstraints = true,
    ) {
        // The answers as actions of the card's button (the pressable inside), which TalkBack focuses.
        CompositionLocalProvider(
            LocalRNInheritedActions provides listOf(
                CustomAccessibilityAction(leftLabel) { left(); true },
                CustomAccessibilityAction(rightLabel) { right(); true },
            ),
        ) {
            Box(propagateMinConstraints = true) { content() }
        }
        Box(Modifier.clearAndSetSemantics {}.graphicsLayer { alpha = (-share / REVEAL).coerceIn(0f, 1f) }, propagateMinConstraints = true) { leftStamp() }
        Box(Modifier.clearAndSetSemantics {}.graphicsLayer { alpha = (share / REVEAL).coerceIn(0f, 1f) }, propagateMinConstraints = true) { rightStamp() }
    }
}

// Shared with `SwipeCard.swift`, in dp or shares of the card width.
/** Let go this far, the card flies off. */
private const val CARD = 0.2f
/** The stamp is fully shown this far. */
private const val REVEAL = 0.1f
/** How far the hint sways (the stamps are fully shown there). */
private const val HINT = 0.1f
/** A fling: velocity × 0.25 s (as iOS predicts the end of a drag) at least this far. */
private const val FLING = 400f
private const val TILT = 15f
private const val SHRINK = 0.2f
private const val RETURN_AFTER_MS = 600L
