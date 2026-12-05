// The `barcode_camera` view on Android: CameraX preview of the back camera and frame analysis with
// zxing-cpp on a background thread. Found codes go to `BarcodeScans` (→ `next_scan`).
package dev.realnative.nm.barcode_scanner

import android.util.Size
import androidx.camera.core.Camera
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.Preview
import androidx.camera.core.resolutionselector.ResolutionSelector
import androidx.camera.core.resolutionselector.ResolutionStrategy
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.LifecycleResumeEffect
import java.util.concurrent.Executors

/**
 * The back camera's picture, reading codes while [active]; [torch] turns the light on. Black without
 * the camera permission (it starts once the permission is given). Fills the size it gets.
 */
@Composable
fun BarcodeCamera(active: Boolean, torch: Boolean, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    val owner = LocalLifecycleOwner.current
    val asked by BarcodeScans.cameraPermission.collectAsState()
    // Given in the system settings while the app was in the background: seen on return.
    var settings by remember { mutableStateOf(BarcodeScans.cameraAllowed(context)) }
    LifecycleResumeEffect(Unit) {
        settings = BarcodeScans.cameraAllowed(context)
        onPauseOrDispose {}
    }
    val allowed = asked || settings
    val preview = remember {
        PreviewView(context).apply {
            scaleType = PreviewView.ScaleType.FILL_CENTER
            // A TextureView: drawn in the Compose hierarchy (clipping, corners, overlays).
            implementationMode = PreviewView.ImplementationMode.COMPATIBLE
        }
    }
    var camera by remember { mutableStateOf<Camera?>(null) }
    DisposableEffect(active, allowed, owner) {
        if (!active || !allowed || owner.lifecycle.currentState == Lifecycle.State.DESTROYED) {
            return@DisposableEffect onDispose {}
        }
        BarcodeScans.clear()
        val executor = Executors.newSingleThreadExecutor()
        val reader = BarcodeScans.reader()
        val future = ProcessCameraProvider.getInstance(context)
        var provider: ProcessCameraProvider? = null
        var useCases: Array<androidx.camera.core.UseCase> = emptyArray()
        var disposed = false
        future.addListener({
            if (disposed) return@addListener
            val p = future.get()
            provider = p
            val shown = Preview.Builder().build().also { it.surfaceProvider = preview.surfaceProvider }
            val analysis = ImageAnalysis.Builder()
                // Enough for small codes, light enough for low-end phones.
                .setResolutionSelector(
                    ResolutionSelector.Builder()
                        .setResolutionStrategy(ResolutionStrategy(Size(1280, 720), ResolutionStrategy.FALLBACK_RULE_CLOSEST_HIGHER_THEN_LOWER))
                        .build(),
                )
                .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                .build()
            analysis.setAnalyzer(executor) { image ->
                try {
                    val found = reader.read(image)
                    if (found.isNotEmpty()) BarcodeScans.offer(found)
                } catch (_: Throwable) {
                    // A frame that cannot be read is skipped.
                } finally {
                    image.close()
                }
            }
            useCases = arrayOf(shown, analysis)
            camera = try {
                p.bindToLifecycle(owner, CameraSelector.DEFAULT_BACK_CAMERA, *useCases)
            } catch (_: Exception) {
                null // no back camera (an emulator without one): stays black
            }
        }, ContextCompat.getMainExecutor(context))
        onDispose {
            disposed = true
            provider?.unbind(*useCases)
            camera = null
            executor.shutdown()
        }
    }
    LaunchedEffect(camera, torch) {
        camera?.let { if (it.cameraInfo.hasFlashUnit()) it.cameraControl.enableTorch(torch) }
    }
    Box(modifier.background(Color.Black)) {
        if (allowed) AndroidView({ preview }, Modifier.matchParentSize())
    }
}
