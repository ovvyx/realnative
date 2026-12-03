package dev.realnative.runtime

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.FiniteAnimationSpec
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.dp
import kotlin.math.PI

/**
 * Animations (ADR-0008), the same curves and springs as the Swift runtime. Compose applies the
 * system animator duration scale (0 = animations off) itself.
 */
object RNAnim {
    fun <T> linear(ms: Double): FiniteAnimationSpec<T> = tween(ms.toInt(), easing = LinearEasing)
    fun <T> easeIn(ms: Double): FiniteAnimationSpec<T> = tween(ms.toInt(), easing = CubicBezierEasing(0.42f, 0f, 1f, 1f))
    fun <T> easeOut(ms: Double): FiniteAnimationSpec<T> = tween(ms.toInt(), easing = CubicBezierEasing(0f, 0f, 0.58f, 1f))
    fun <T> easeInOut(ms: Double): FiniteAnimationSpec<T> = tween(ms.toInt(), easing = CubicBezierEasing(0.42f, 0f, 0.58f, 1f))

    /**
     * SwiftUI's `spring(response:dampingFraction:)` with mass 1: stiffness = (2π / response)², the
     * damping ratio is the damping fraction. Same physics → same motion.
     */
    fun <T> spring(response: Double, damping: Double): FiniteAnimationSpec<T> {
        val w = 2 * PI / response
        return androidx.compose.animation.core.spring(dampingRatio = damping.toFloat(), stiffness = (w * w).toFloat())
    }
}

/** Scale, rotation (degrees), opacity and offset: visual only, the layout keeps its box. */
fun Modifier.rnTransform(scale: Float = 1f, rotate: Float = 0f, opacity: Float = 1f, x: Float = 0f, y: Float = 0f): Modifier =
    graphicsLayer {
        scaleX = scale
        scaleY = scale
        rotationZ = rotate
        alpha = opacity
        translationX = x.dp.toPx()
        translationY = y.dp.toPx()
    }

/**
 * The animated form: values read while drawing, so an animation redraws the layer each frame without
 * composing or laying out the screen again (reading `animateFloatAsState(..).value` in composition
 * recomposed the whole screen every frame).
 */
fun Modifier.rnTransform(scale: () -> Float, rotate: () -> Float, opacity: () -> Float, x: () -> Float, y: () -> Float): Modifier =
    graphicsLayer {
        val s = scale()
        scaleX = s
        scaleY = s
        rotationZ = rotate()
        alpha = opacity()
        translationX = x().dp.toPx()
        translationY = y().dp.toPx()
    }

/** Repeating effects, the same formulas as `RNLoop` in Animation.swift. */
object RNLoop {
    /** Ease in-out (quadratic) of `x` in 0..1. */
    fun ease(x: Double): Double = if (x < 0.5) 2 * x * x else 1 - Math.pow(-2 * x + 2, 2.0) / 2

    /** `pulse_when`: 1 → `scale` → 1 every 2 × `half` ms, `t` ms after the start. */
    fun pulse(t: Double, scale: Double, half: Double): Double {
        val p = (t % (2 * half)) / half
        return 1 + (scale - 1) * ease(if (p <= 1) p else 2 - p)
    }
}

/** Animations off in the system settings (developer options / accessibility "remove animations"). */
@androidx.compose.runtime.Composable
private fun rnAnimationsOff(): Boolean {
    val ctx = androidx.compose.ui.platform.LocalContext.current
    return android.provider.Settings.Global.getFloat(ctx.contentResolver, android.provider.Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f
}

/** `pulse_when(cond, scale, half_period_ms)`: grows and shrinks while `on`, then settles at 1 (300 ms). */
@androidx.compose.runtime.Composable
fun Modifier.rnPulse(on: Boolean, scale: Float, halfPeriod: Float): Modifier {
    val off = rnAnimationsOff()
    val value = androidx.compose.runtime.remember { androidx.compose.runtime.mutableFloatStateOf(1f) }
    androidx.compose.runtime.LaunchedEffect(on, off) {
        if (on && !off) {
            val t0 = androidx.compose.runtime.withFrameMillis { it }
            while (true) {
                androidx.compose.runtime.withFrameMillis { t ->
                    value.floatValue = RNLoop.pulse((t - t0).toDouble(), scale.toDouble(), halfPeriod.toDouble()).toFloat()
                }
            }
        } else {
            androidx.compose.animation.core.animate(value.floatValue, 1f, animationSpec = tween(300)) { v, _ -> value.floatValue = v }
        }
    }
    return graphicsLayer { scaleX = value.floatValue; scaleY = value.floatValue }
}

/** `pulse_opacity_when(cond, opacity, half_period_ms)`: fades to `opacity` and back while `on`, then settles at 1 (300 ms). */
@androidx.compose.runtime.Composable
fun Modifier.rnPulseOpacity(on: Boolean, opacity: Float, halfPeriod: Float): Modifier {
    val off = rnAnimationsOff()
    val value = androidx.compose.runtime.remember { androidx.compose.runtime.mutableFloatStateOf(1f) }
    androidx.compose.runtime.LaunchedEffect(on, off) {
        if (on && !off) {
            val t0 = androidx.compose.runtime.withFrameMillis { it }
            while (true) {
                androidx.compose.runtime.withFrameMillis { t ->
                    value.floatValue = RNLoop.pulse((t - t0).toDouble(), opacity.toDouble(), halfPeriod.toDouble()).toFloat()
                }
            }
        } else {
            androidx.compose.animation.core.animate(value.floatValue, 1f, animationSpec = tween(300)) { v, _ -> value.floatValue = v }
        }
    }
    return graphicsLayer { alpha = value.floatValue }
}
