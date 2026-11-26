// Adapter: SpeechRecognizer contract → android.speech.SpeechRecognizer (the system recognition service).
package dev.realnative.nm.speech_recognition

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Bundle
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import androidx.activity.compose.ManagedActivityResultLauncher
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import androidx.core.content.ContextCompat
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.speech_recognition.RecognitionException
import uniffi.speech_recognition.SpeechRecognizer
import uniffi.speech_recognition.Transcript
import android.speech.SpeechRecognizer as SystemRecognizer

/** Factory used by the generated root composable (UI-scoped contract, ADR-0004). */
@Composable
fun rememberSpeechRecognizer(): SpeechRecognizer {
    val context = LocalContext.current.applicationContext
    val r = remember { SystemSpeechRecognizer(context) }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { r.onPermission(it) }
    DisposableEffect(r, launcher) {
        r.launcher = launcher
        onDispose { r.launcher = null; r.onPermission(false); r.stopNow() }
    }
    return r
}

class SystemSpeechRecognizer internal constructor(private val context: Context) : SpeechRecognizer {
    internal var launcher: ManagedActivityResultLauncher<String, Boolean>? = null
    private var pendingPermission: CompletableDeferred<Boolean>? = null
    private var recognizer: SystemRecognizer? = null
    private var current: CompletableDeferred<Result<String>>? = null

    override suspend fun isAvailable(language: String): Boolean = SystemRecognizer.isRecognitionAvailable(context)

    override suspend fun requestPermission(): Boolean = withContext(Dispatchers.Main) {
        if (granted()) return@withContext true
        val l = launcher ?: throw RecognitionException.Platform("no visible UI to ask for permission")
        val result = CompletableDeferred<Boolean>()
        pendingPermission = result
        l.launch(Manifest.permission.RECORD_AUDIO)
        result.await()
    }

    internal fun onPermission(granted: Boolean) {
        val p = pendingPermission
        pendingPermission = null
        p?.complete(granted)
    }

    private fun granted() =
        ContextCompat.checkSelfPermission(context, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED

    override suspend fun listen(language: String, transcript: Transcript): String = withContext(Dispatchers.Main) {
        if (!SystemRecognizer.isRecognitionAvailable(context)) throw RecognitionException.NotAvailable()
        if (!granted()) throw RecognitionException.PermissionDenied()
        recognizer?.destroy()
        val r = SystemRecognizer.createSpeechRecognizer(context)
        recognizer = r
        val done = CompletableDeferred<Result<String>>()
        current = done
        var heard = ""
        r.setRecognitionListener(object : RecognitionListener {
            override fun onPartialResults(partialResults: Bundle?) {
                best(partialResults)?.let { heard = it; transcript.update(it) }
            }
            override fun onResults(results: Bundle?) {
                best(results)?.let { heard = it; transcript.update(it) }
                done.complete(Result.success(heard))
            }
            override fun onError(error: Int) {
                when (error) {
                    // Nothing (more) understood, silence, or ended by `stop`: what was heard.
                    SystemRecognizer.ERROR_NO_MATCH, SystemRecognizer.ERROR_SPEECH_TIMEOUT,
                    SystemRecognizer.ERROR_CLIENT -> done.complete(Result.success(heard))
                    SystemRecognizer.ERROR_INSUFFICIENT_PERMISSIONS -> done.complete(Result.failure(RecognitionException.PermissionDenied()))
                    else -> done.complete(Result.failure(RecognitionException.Platform("recognizer error $error")))
                }
            }
            override fun onReadyForSpeech(params: Bundle?) {}
            override fun onBeginningOfSpeech() {}
            override fun onRmsChanged(rmsdB: Float) {}
            override fun onBufferReceived(buffer: ByteArray?) {}
            override fun onEndOfSpeech() {}
            override fun onEvent(eventType: Int, params: Bundle?) {}
        })
        r.startListening(Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
            putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            putExtra(RecognizerIntent.EXTRA_LANGUAGE, language)
            putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
            putExtra(RecognizerIntent.EXTRA_MAX_RESULTS, 1)
        })
        try {
            done.await().getOrThrow()
        } finally {
            r.destroy()
            if (recognizer === r) recognizer = null
            if (current === done) current = null
        }
    }

    override suspend fun stop() {
        // On the main thread, as the recognizer requires; the running `listen` gets the final result.
        withContext(Dispatchers.Main) { recognizer?.stopListening() }
    }

    /** The UI goes away: no more listening (main thread). */
    internal fun stopNow() {
        recognizer?.cancel()
        // A cancelled recognizer reports nothing more: the running `listen` ends with nothing.
        current?.complete(Result.success(""))
    }

    private fun best(b: Bundle?): String? =
        b?.getStringArrayList(SystemRecognizer.RESULTS_RECOGNITION)?.firstOrNull()?.takeIf { it.isNotBlank() }
}
