// Adapter: Speech contract → android.speech.tts.TextToSpeech (the system engine and its voices).
package dev.realnative.nm.speech

import android.content.Context
import android.os.Bundle
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import android.speech.tts.Voice
import java.util.Locale
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap
import kotlinx.coroutines.CompletableDeferred
import uniffi.speech.Speech
import uniffi.speech.SpeechException

class SystemSpeech(context: Context) : Speech {
    private val ready = CompletableDeferred<Boolean>()
    private val pending = ConcurrentHashMap<String, CompletableDeferred<Unit>>()
    private val tts: TextToSpeech = TextToSpeech(context.applicationContext) { status ->
        ready.complete(status == TextToSpeech.SUCCESS)
    }

    init {
        tts.setOnUtteranceProgressListener(object : UtteranceProgressListener() {
            override fun onStart(id: String) {}
            override fun onDone(id: String) { pending.remove(id)?.complete(Unit) }
            override fun onStop(id: String, interrupted: Boolean) { pending.remove(id)?.complete(Unit) }
            @Deprecated("API < 21") override fun onError(id: String) { pending.remove(id)?.complete(Unit) }
            override fun onError(id: String, code: Int) { pending.remove(id)?.complete(Unit) }
        })
    }

    override suspend fun speak(text: String, language: String, rate: Double): Boolean {
        if (!ready.await()) throw SpeechException.Platform("no text-to-speech engine")
        val voice = voice(language) ?: return false
        // Setting a voice can make the engine load it again (seconds on low-end phones): only on a change.
        synchronized(chosen) {
            if (current != voice) {
                tts.voice = voice
                current = voice
            }
        }
        tts.setSpeechRate(rate.toFloat())
        val id = UUID.randomUUID().toString()
        val done = CompletableDeferred<Unit>()
        pending[id] = done
        if (tts.speak(text, TextToSpeech.QUEUE_FLUSH, Bundle(), id) != TextToSpeech.SUCCESS) {
            pending.remove(id)
            throw SpeechException.Platform("speak failed")
        }
        done.await()
        return true
    }

    override suspend fun prepare(language: String): Boolean {
        if (!ready.await()) return false
        val voice = voice(language) ?: return false
        // Loads the voice now rather than on the first phrase.
        synchronized(chosen) {
            if (current != voice) {
                tts.voice = voice
                current = voice
            }
        }
        return true
    }

    override fun stop() {
        tts.stop()
        // `stop` reports onStop for the current utterance only; release every waiter.
        pending.keys.toList().forEach { pending.remove(it)?.complete(Unit) }
    }

    /** The voice in use (set by [speak]). */
    private var current: Voice? = null
    /** Chosen voices by language tag: listing the engine's voices is slow on some phones. */
    private val chosen = HashMap<String, Voice?>()

    /**
     * The voice chosen in the system settings for the language (the engine's default for it, what
     * the user hears elsewhere); without one, an installed voice of the language, the same region
     * first. Chosen once per language.
     */
    private fun voice(language: String): Voice? = synchronized(chosen) { chosen.getOrPut(language) {
        val wanted = Locale.forLanguageTag(language)
        val default = if (tts.setLanguage(wanted) >= TextToSpeech.LANG_AVAILABLE) {
            tts.voice?.takeIf { it.locale.language == wanted.language }
        } else null
        // `setLanguage` changed the engine's voice: the next phrase sets its own.
        current = null
        default ?: tts.voices.orEmpty()
            .filter { it.locale.language == wanted.language && !it.features.contains(TextToSpeech.Engine.KEY_FEATURE_NOT_INSTALLED) }
            .maxWithOrNull(compareBy<Voice>({ it.locale.country == wanted.country }, { !it.isNetworkConnectionRequired }))
    } }
}
