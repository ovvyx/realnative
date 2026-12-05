package dev.realnative.examples.barcode.ui

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import dev.realnative.nm.barcode_scanner.BarcodeCamera
import dev.realnative.runtime.rnFillOffer

/** `barcode_camera(active, torch)` of the `barcode_scanner` module: the whole size offered. */
@Composable
fun BarcodeCameraView(active: Boolean, torch: Boolean, modifier: Modifier) {
    BarcodeCamera(active, torch, modifier.rnFillOffer(width = true, height = true).fillMaxSize())
}
