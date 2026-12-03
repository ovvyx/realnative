package dev.realnative.examples.showcase.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

/**
 * `plain_frame(content)` (app-ui): a native container that only places its content, which gets the
 * size it asks for (no minimum). Twin of `PlainFrameView` in `native/ios/Views/PlainFrame.swift`.
 */
@Composable
fun PlainFrameView(content: @Composable () -> Unit, modifier: Modifier) {
    Box(modifier) { content() }
}
