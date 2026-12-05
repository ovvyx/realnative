package dev.realnative.examples.showcase.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.IntOffset
import dev.realnative.runtime.rnFillOffer

/**
 * `flip_card(flipped, front, back)` of the `cards` module: two faces of one card turned around the
 * vertical axis in 300 ms. Only the face shown takes touches and is read by TalkBack. Both faces take
 * the card's size. Twin of `FlipCardView` in `views/ios/FlipCard.swift`.
 */
@Composable
fun FlipCardView(flipped: Boolean, front: @Composable () -> Unit, back: @Composable () -> Unit, modifier: Modifier) {
    val angle by animateFloatAsState(if (flipped) 180f else 0f, tween(300), label = "flip")
    val density = LocalDensity.current.density
    // The whole offered size, as `.frame(maxWidth: .infinity, maxHeight: .infinity)` on iOS.
    Box(modifier.rnFillOffer(width = true, height = true).fillMaxSize(), propagateMinConstraints = true) {
        Box(
            Modifier.graphicsLayer {
                rotationY = angle
                cameraDistance = 12f * density
                // Drawn once into a texture that turns: text in a 3D-turned layer is otherwise
                // rasterized again every frame.
                compositingStrategy = CompositingStrategy.Offscreen
                alpha = if (angle < 90f) 1f else 0f
            }
                // A hidden face is placed far away once the turn is over: an invisible face still
                // takes touches in Compose. Placement only: no recomposition, no relayout.
                .offset { IntOffset(if (flipped && angle == 180f) AWAY else 0, 0) }
                .then(if (flipped) Modifier.clearAndSetSemantics {} else Modifier),
            propagateMinConstraints = true,
        ) { front() }
        Box(
            Modifier.graphicsLayer {
                rotationY = angle - 180f
                cameraDistance = 12f * density
                compositingStrategy = CompositingStrategy.Offscreen
                alpha = if (angle >= 90f) 1f else 0f
            }
                .offset { IntOffset(if (!flipped && angle == 0f) AWAY else 0, 0) }
                .then(if (!flipped) Modifier.clearAndSetSemantics {} else Modifier),
            propagateMinConstraints = true,
        ) { back() }
    }
}

/** Where a hidden face waits, off the card (px). */
private const val AWAY = 100_000
