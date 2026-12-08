// Adapter: Files contract → the Storage Access Framework (ACTION_OPEN_DOCUMENT, ACTION_CREATE_DOCUMENT),
// the system chooser for ACTION_SEND / ACTION_SEND_MULTIPLE and ACTION_VIEW, with the module's
// FileProvider handing files to other apps. No storage permission is needed. No logic.
package dev.realnative.nm.files

import android.app.Activity
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.ClipData
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.net.Uri
import android.os.Build
import android.provider.OpenableColumns
import androidx.activity.compose.ManagedActivityResultLauncher
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.ActivityResult
import androidx.activity.result.contract.ActivityResultContracts.StartActivityForResult
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import java.io.File
import java.util.UUID
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.files.Files
import uniffi.files.FilesException
import uniffi.files.PickOptions
import uniffi.files.PickedFile
import uniffi.files.ShareContent
import uniffi.files.ShareResult

/** Factory used by the generated root composable (UI-scoped contract, ADR-0004). */
@Composable
fun rememberFiles(): Files {
    val context = LocalContext.current.applicationContext
    val files = remember { SystemFiles(context) }
    val launcher = rememberLauncherForActivityResult(StartActivityForResult()) { files.onResult(it) }
    DisposableEffect(files, launcher) {
        files.launcher = launcher
        onDispose {
            files.launcher = null
            // The UI went away (e.g. activity recreated): the screen ends as cancelled.
            files.onResult(ActivityResult(Activity.RESULT_CANCELED, null))
        }
    }
    return files
}

class SystemFiles internal constructor(private val context: Context) : Files {
    // Main thread only.
    internal var launcher: ManagedActivityResultLauncher<Intent, ActivityResult>? = null
    private var pending: CompletableDeferred<ActivityResult>? = null

    private val authority = "${context.packageName}.realnative.files"

    /** Starts `intent` for a result and waits for it; one screen at a time. */
    private suspend fun launch(intent: Intent): ActivityResult = withContext(Dispatchers.Main) {
        val l = launcher ?: throw FilesException.Platform("no visible UI")
        if (pending != null) throw FilesException.Platform("a file screen is already open")
        val result = CompletableDeferred<ActivityResult>()
        pending = result
        try {
            l.launch(intent)
            result.await()
        } catch (e: android.content.ActivityNotFoundException) {
            throw FilesException.NoApp()
        } finally {
            if (pending === result) pending = null
        }
    }

    internal fun onResult(r: ActivityResult) {
        val p = pending
        pending = null
        p?.complete(r)
    }

    // pick

    override suspend fun pick(options: PickOptions): List<PickedFile> {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
        when (options.types.size) {
            0 -> intent.type = "*/*"
            1 -> intent.type = options.types[0]
            else -> intent.setType("*/*").putExtra(Intent.EXTRA_MIME_TYPES, options.types.toTypedArray())
        }
        intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, options.multiple)
        val r = launch(intent)
        if (r.resultCode != Activity.RESULT_OK) return emptyList()
        val data = r.data ?: return emptyList()
        val uris = data.clipData?.let { c -> (0 until c.itemCount).map { c.getItemAt(it).uri } }
            ?: listOfNotNull(data.data)
        return withContext(Dispatchers.IO) { uris.map { keep(it) } }
    }

    /** Copies picked content to cache/picked/<uuid>/<name> (the content grant is temporary). */
    private fun keep(uri: Uri): PickedFile {
        val resolver = context.contentResolver
        var name = "file"
        resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
            if (c.moveToFirst() && !c.isNull(0)) name = c.getString(0)
        }
        // A name is a name, not a path.
        name = name.substringAfterLast('/').ifEmpty { "file" }
        val dir = File(context.cacheDir, "picked/${UUID.randomUUID()}").apply { mkdirs() }
        val dest = File(dir, name)
        val input = resolver.openInputStream(uri) ?: throw FilesException.Platform("cannot open $uri")
        input.use { i -> dest.outputStream().use { o -> i.copyTo(o) } }
        return PickedFile(dest.absolutePath, name, dest.length().toULong(), resolver.getType(uri))
    }

    // save

    override suspend fun save(path: String, name: String, mimeType: String): Boolean {
        val source = File(path)
        if (!source.isFile) throw FilesException.NotFound(path)
        val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
            .setType(mimeType).putExtra(Intent.EXTRA_TITLE, name)
        val r = launch(intent)
        val uri = r.data?.data
        if (r.resultCode != Activity.RESULT_OK || uri == null) return false
        withContext(Dispatchers.IO) {
            val out = context.contentResolver.openOutputStream(uri, "wt")
                ?: throw FilesException.Platform("cannot write $uri")
            out.use { o -> source.inputStream().use { i -> i.copyTo(o) } }
        }
        return true
    }

    // share

    override suspend fun share(content: ShareContent): ShareResult {
        val uris = withContext(Dispatchers.IO) { content.files.map { shareable(it) } }
        val text = listOfNotNull(content.text, content.url).joinToString("\n").ifEmpty { null }
        if (uris.isEmpty() && text == null) throw FilesException.Platform("nothing to share")
        val send = if (uris.size > 1) {
            Intent(Intent.ACTION_SEND_MULTIPLE).putParcelableArrayListExtra(Intent.EXTRA_STREAM, ArrayList(uris))
        } else {
            Intent(Intent.ACTION_SEND).apply { uris.firstOrNull()?.let { putExtra(Intent.EXTRA_STREAM, it) } }
        }
        send.type = when {
            uris.isEmpty() -> "text/plain"
            else -> uris.map { context.contentResolver.getType(it) ?: "application/octet-stream" }.distinct()
                .singleOrNull() ?: "*/*"
        }
        text?.let { send.putExtra(Intent.EXTRA_TEXT, it) }
        content.subject?.let { send.putExtra(Intent.EXTRA_SUBJECT, it) }
        if (uris.isNotEmpty()) {
            // The target reads the files through the grant; ClipData shows a preview in the chooser.
            send.clipData = ClipData.newUri(context.contentResolver, "files", uris[0]).apply {
                uris.drop(1).forEach { addItem(ClipData.Item(it)) }
            }
            send.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }

        // The system reports the target the user picked to this receiver.
        val chosen = CompletableDeferred<String>()
        val action = "${context.packageName}.realnative.files.CHOSEN.${UUID.randomUUID()}"
        val receiver = object : BroadcastReceiver() {
            override fun onReceive(c: Context, intent: Intent) {
                @Suppress("DEPRECATION")
                val component = intent.getParcelableExtra<ComponentName>(Intent.EXTRA_CHOSEN_COMPONENT)
                chosen.complete(component?.flattenToShortString() ?: "")
            }
        }
        ContextCompat.registerReceiver(context, receiver, IntentFilter(action), ContextCompat.RECEIVER_NOT_EXPORTED)
        try {
            val flags = PendingIntent.FLAG_UPDATE_CURRENT or
                (if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0)
            val callback = PendingIntent.getBroadcast(
                context, 0, Intent(action).setPackage(context.packageName), flags,
            )
            launch(Intent.createChooser(send, content.title, callback.intentSender))
            // The broadcast may arrive just after the chooser returns.
            val target = withContext(Dispatchers.Default) {
                kotlinx.coroutines.withTimeoutOrNull(500) { chosen.await() }
            }
            return ShareResult(target != null, target?.ifEmpty { null })
        } finally {
            context.unregisterReceiver(receiver)
        }
    }

    // open

    override suspend fun openFile(path: String, mimeType: String) {
        val uri = withContext(Dispatchers.IO) { shareable(path) }
        val view = Intent(Intent.ACTION_VIEW).setDataAndType(uri, mimeType)
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        launch(view)
    }

    /**
     * A content URI other apps can read: files under the app's files or cache directory directly,
     * others through a copy in cache/shared/<uuid>/.
     */
    private fun shareable(path: String): Uri {
        val file = File(path).canonicalFile
        if (!file.isFile) throw FilesException.NotFound(path)
        val roots = listOf(context.filesDir.canonicalFile, context.cacheDir.canonicalFile)
        val inside = roots.any { file.path.startsWith(it.path + File.separator) }
        val target = if (inside) file else {
            File(context.cacheDir, "shared/${UUID.randomUUID()}").apply { mkdirs() }
                .let { File(it, file.name) }.also { file.copyTo(it) }
        }
        return FileProvider.getUriForFile(context, authority, target)
    }
}

/** The module's own provider, so it does not clash with a `FileProvider` the app declares itself. */
class FilesProvider : FileProvider()
