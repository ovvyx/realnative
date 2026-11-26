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
        tts.voice = voice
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

    override fun stop() {
        tts.stop()
        // `stop` reports onStop for the current utterance only; release every waiter.
        pending.keys.toList().forEach { pending.remove(it)?.complete(Unit) }
    }

    /** The same language and region first, then the higher quality; installed voices only. */
    private fun voice(language: String): Voice? {
        val wanted = Locale.forLanguageTag(language)
        return tts.voices.orEmpty()
            .filter { it.locale.language == wanted.language && !it.features.contains(TextToSpeech.Engine.KEY_FEATURE_NOT_INSTALLED) }
            .maxWithOrNull(compareBy<Voice>({ it.locale.country == wanted.country }, { !it.isNetworkConnectionRequired }, { it.quality }))
    }
}
