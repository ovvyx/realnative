package dev.realnative.runtime

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

/**
 * `progress_bar(value)`: a bar filled to `value` (clamped to 0..1) from the start edge, its end
 * rounded. Changes move in 500 ms (ease in-out, as the iOS twin), from empty when it appears. The size
 * comes from [modifier] (the generated code always sets a height); the track is the box background.
 */
@Composable
fun RNProgressBar(value: Double, tint: Color, modifier: Modifier) {
    val target = value.coerceIn(0.0, 1.0).toFloat()
    val shown = remember { Animatable(0f) }
    LaunchedEffect(target) { shown.animateTo(target, tween(500, easing = CubicBezierEasing(0.45f, 0f, 0.55f, 1f))) }
    Box(modifier) {
        if (shown.value > 0f) {
            Box(Modifier.fillMaxHeight().fillMaxWidth(shown.value).background(tint, RoundedCornerShape(percent = 50)))
        }
    }
}

/**
 * `spinner()`: the system's indeterminate activity indicator (Material `CircularProgressIndicator`),
 * 20 dp like the platform's small progress bar, in [tint].
 */
@Composable
fun RNSpinner(tint: Color, modifier: Modifier) {
    androidx.compose.material3.CircularProgressIndicator(
        modifier = modifier.size(20.dp),
        color = tint,
        strokeWidth = 2.dp,
    )
}
