// Adapter: PhotoPicker contract → Android Photo Picker (ActivityResultContracts.PickVisualMedia) and the
// system camera (ActivityResultContracts.TakePicture). No storage or camera permission is needed (the
// app does not declare CAMERA). No logic: returns a file path or null.
package dev.realnative.nm.photo_picker

import android.content.Context
import android.net.Uri
import androidx.activity.compose.ManagedActivityResultLauncher
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.activity.result.contract.ActivityResultContracts.TakePicture
import androidx.core.content.FileProvider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import java.io.File
import java.util.UUID
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.photo_picker.PhotoPicker
import uniffi.photo_picker.PhotoPickerException

/** Factory used by the generated root composable (UI-scoped contract, ADR-0004). */
@Composable
fun rememberPhotoPicker(): PhotoPicker {
    val context = LocalContext.current.applicationContext
    val picker = remember { SystemPhotoPicker(context) }
    val launcher = rememberLauncherForActivityResult(PickVisualMedia()) { uri -> picker.onResult(uri) }
    val camera = rememberLauncherForActivityResult(TakePicture()) { saved -> picker.onPhoto(saved) }
    DisposableEffect(picker, launcher, camera) {
        picker.launcher = launcher
        picker.camera = camera
        onDispose {
            picker.launcher = null
            picker.camera = null
            // The UI went away (e.g. activity recreated): the pick ends as cancelled.
            picker.onResult(null)
            picker.onPhoto(false)
        }
    }
    return picker
}

class SystemPhotoPicker internal constructor(private val context: Context) : PhotoPicker {
    // Main thread only.
    internal var launcher: ManagedActivityResultLauncher<PickVisualMediaRequest, Uri?>? = null
    private var pending: CompletableDeferred<Uri?>? = null
    internal var camera: ManagedActivityResultLauncher<Uri, Boolean>? = null
    private var pendingPhoto: CompletableDeferred<Boolean>? = null

    override suspend fun pickImage(): String? {
        val uri = withContext(Dispatchers.Main) {
            val l = launcher ?: throw PhotoPickerException.Platform("no visible UI to present the photo picker")
            if (pending != null) throw PhotoPickerException.Platform("a photo picker is already open")
            val result = CompletableDeferred<Uri?>()
            pending = result
            try {
                l.launch(PickVisualMediaRequest(PickVisualMedia.ImageOnly))
                result.await()
            } finally {
                if (pending === result) pending = null
            }
        } ?: return null
        return withContext(Dispatchers.IO) { copyToCache(context, uri) }
    }

    override suspend fun takePhoto(): String? {
        val file = withContext(Dispatchers.IO) {
            File(context.cacheDir, "camera").apply { mkdirs() }.let { File(it, "photo-${UUID.randomUUID()}.jpg") }
        }
        val saved = withContext(Dispatchers.Main) {
            val l = camera ?: throw PhotoPickerException.Platform("no visible UI to open the camera")
            if (pendingPhoto != null) throw PhotoPickerException.Platform("the camera is already open")
            val uri = FileProvider.getUriForFile(context, "${context.packageName}.realnative.camera", file)
            val result = CompletableDeferred<Boolean>()
            pendingPhoto = result
            try {
                l.launch(uri)
                result.await()
            } catch (e: android.content.ActivityNotFoundException) {
                throw PhotoPickerException.Platform("no camera app")
            } finally {
                if (pendingPhoto === result) pendingPhoto = null
            }
        }
        if (!saved || file.length() == 0L) {
            file.delete()
            return null
        }
        return file.absolutePath
    }

    internal fun onPhoto(saved: Boolean) {
        val p = pendingPhoto
        pendingPhoto = null
        p?.complete(saved)
    }

    internal fun onResult(uri: Uri?) {
        val p = pending
        pending = null
        p?.complete(uri)
    }
}

/** Copies the picked content into the app's cache directory (the content URI grant is temporary). */
internal fun copyToCache(context: Context, uri: Uri): String {
    val dest = File(context.cacheDir, "picked-${UUID.randomUUID()}")
    val input = context.contentResolver.openInputStream(uri)
        ?: throw PhotoPickerException.Platform("cannot open $uri")
    input.use { i -> dest.outputStream().use { o -> i.copyTo(o) } }
    return dest.absolutePath
}

/**
 * The module's own provider for camera photos (declared in its manifest), so it does not clash with
 * a `FileProvider` the app declares itself.
 */
class CameraFileProvider : FileProvider()
