// Adapter: BarcodeScanner contract → the camera permission (ActivityResultContracts.RequestPermission),
// codes from the `barcode_camera` view (BarcodeCamera.kt) and zxing-cpp for image files. No logic:
// codes are passed on as read, once per appearance.
package dev.realnative.nm.barcode_scanner

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.graphics.BitmapFactory
import androidx.activity.compose.ManagedActivityResultLauncher
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import androidx.core.content.ContextCompat
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.withContext
import uniffi.barcode_scanner.Barcode
import uniffi.barcode_scanner.BarcodeFormat
import uniffi.barcode_scanner.BarcodeScanner
import uniffi.barcode_scanner.BarcodeScannerException
import zxingcpp.BarcodeReader

/** Factory used by the generated root composable (UI-scoped contract, ADR-0004). */
@Composable
fun rememberBarcodeScanner(): BarcodeScanner {
    val context = LocalContext.current.applicationContext
    val scanner = remember { SystemBarcodeScanner(context) }
    val launcher = rememberLauncherForActivityResult(RequestPermission()) { granted -> scanner.onPermission(granted) }
    DisposableEffect(scanner, launcher) {
        scanner.launcher = launcher
        onDispose {
            scanner.launcher = null
            scanner.onPermission(BarcodeScans.cameraAllowed(context))
        }
    }
    return scanner
}

class SystemBarcodeScanner internal constructor(private val context: Context) : BarcodeScanner {
    // Main thread only.
    internal var launcher: ManagedActivityResultLauncher<String, Boolean>? = null
    private var pending: CompletableDeferred<Boolean>? = null

    override suspend fun requestCamera(): Boolean = withContext(Dispatchers.Main) {
        if (BarcodeScans.cameraAllowed(context)) return@withContext true.also { BarcodeScans.setAllowed(true) }
        val l = launcher ?: throw BarcodeScannerException.Platform("no visible UI to ask for the camera")
        val answer = pending ?: CompletableDeferred<Boolean>().also {
            pending = it
            l.launch(Manifest.permission.CAMERA)
        }
        answer.await()
    }

    internal fun onPermission(granted: Boolean) {
        BarcodeScans.setAllowed(granted)
        pending?.complete(granted)
        pending = null
    }

    override suspend fun nextScan(): Barcode = BarcodeScans.next()

    override suspend fun scanImage(path: String): List<Barcode> = withContext(Dispatchers.Default) {
        val bitmap = BitmapFactory.decodeFile(path)
            ?: throw BarcodeScannerException.Platform("not an image: $path")
        try {
            BarcodeScans.reader().read(bitmap)
                .sortedBy { it.position.topLeft.y }
                .mapNotNull { BarcodeScans.barcode(it) }
        } finally {
            bitmap.recycle()
        }
    }
}

/**
 * Codes read by the camera view on their way to `next_scan`, and the camera permission the view
 * waits for. Shared by the adapter and the view (one camera on screen at a time).
 */
object BarcodeScans {
    private val scans = Channel<Barcode>(Channel.CONFLATED)
    private val allowed = MutableStateFlow(false)
    private var last: String? = null
    private var lastSeen = 0L

    /** Read again after a code was out of view this long. */
    private const val AGAIN_AFTER_MS = 2000L

    /** The formats read: every common 1D and 2D symbology. */
    val FORMATS: Set<BarcodeReader.Format> = setOf(
        BarcodeReader.Format.QR_CODE, BarcodeReader.Format.MICRO_QR_CODE, BarcodeReader.Format.DATA_MATRIX,
        BarcodeReader.Format.AZTEC, BarcodeReader.Format.PDF_417, BarcodeReader.Format.EAN_UPC,
        BarcodeReader.Format.CODE_39, BarcodeReader.Format.CODE_93, BarcodeReader.Format.CODE_128,
        BarcodeReader.Format.ITF, BarcodeReader.Format.CODABAR, BarcodeReader.Format.DATA_BAR,
    )

    fun reader(): BarcodeReader = BarcodeReader(
        BarcodeReader.Options(formats = FORMATS, tryHarder = true, tryRotate = true, tryInvert = true, tryDownscale = true),
    )

    fun cameraAllowed(context: Context): Boolean =
        ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED

    val cameraPermission: StateFlow<Boolean> get() = allowed

    internal fun setAllowed(value: Boolean) {
        allowed.value = value
    }

    internal suspend fun next(): Barcode = scans.receive()

    /** The camera starts: nothing from an earlier session is reported, a code in view is new. */
    @Synchronized
    internal fun clear() {
        while (scans.tryReceive().isSuccess) Unit
        last = null
    }

    /** Called by the camera view for each frame's codes (its analysis thread). */
    @Synchronized
    fun offer(results: List<BarcodeReader.Result>) {
        val now = System.currentTimeMillis()
        val first = results.firstNotNullOfOrNull { barcode(it) }
        if (first == null) return
        // The same code still in view: not again until it was gone for a while.
        if (first.text == last && now - lastSeen < AGAIN_AFTER_MS) {
            lastSeen = now
            return
        }
        last = first.text
        lastSeen = now
        scans.trySend(first)
    }

    fun barcode(r: BarcodeReader.Result): Barcode? {
        val text = r.text ?: return null
        if (r.error != null || text.isEmpty()) return null
        return Barcode(format(r.format), text)
    }

    private fun format(f: BarcodeReader.Format): BarcodeFormat = when (f) {
        BarcodeReader.Format.QR_CODE, BarcodeReader.Format.QR_CODE_MODEL_1, BarcodeReader.Format.QR_CODE_MODEL_2,
        BarcodeReader.Format.RMQR_CODE -> BarcodeFormat.QR
        BarcodeReader.Format.MICRO_QR_CODE -> BarcodeFormat.MICRO_QR
        BarcodeReader.Format.DATA_MATRIX -> BarcodeFormat.DATA_MATRIX
        BarcodeReader.Format.AZTEC, BarcodeReader.Format.AZTEC_CODE, BarcodeReader.Format.AZTEC_RUNE -> BarcodeFormat.AZTEC
        BarcodeReader.Format.PDF_417, BarcodeReader.Format.COMPACT_PDF_417, BarcodeReader.Format.MICRO_PDF_417 -> BarcodeFormat.PDF417
        BarcodeReader.Format.EAN_8 -> BarcodeFormat.EAN8
        BarcodeReader.Format.EAN_13, BarcodeReader.Format.ISBN -> BarcodeFormat.EAN13
        BarcodeReader.Format.UPC_A -> BarcodeFormat.UPC_A
        BarcodeReader.Format.UPC_E -> BarcodeFormat.UPC_E
        BarcodeReader.Format.CODE_39, BarcodeReader.Format.CODE_39_STD, BarcodeReader.Format.CODE_39_EXT,
        BarcodeReader.Format.CODE_32, BarcodeReader.Format.PZN -> BarcodeFormat.CODE39
        BarcodeReader.Format.CODE_93 -> BarcodeFormat.CODE93
        BarcodeReader.Format.CODE_128 -> BarcodeFormat.CODE128
        BarcodeReader.Format.ITF, BarcodeReader.Format.ITF_14 -> BarcodeFormat.ITF
        BarcodeReader.Format.CODABAR -> BarcodeFormat.CODABAR
        BarcodeReader.Format.DATA_BAR, BarcodeReader.Format.DATA_BAR_OMNI, BarcodeReader.Format.DATA_BAR_STK,
        BarcodeReader.Format.DATA_BAR_STK_OMNI -> BarcodeFormat.DATA_BAR
        BarcodeReader.Format.DATA_BAR_EXP, BarcodeReader.Format.DATA_BAR_EXP_STK -> BarcodeFormat.DATA_BAR_EXPANDED
        BarcodeReader.Format.DATA_BAR_LTD -> BarcodeFormat.DATA_BAR_LIMITED
        else -> BarcodeFormat.OTHER
    }
}
