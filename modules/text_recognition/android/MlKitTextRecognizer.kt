// Adapter: TextRecognizer contract → Google ML Kit. No logic: returns raw lines.
package dev.realnative.nm.text_recognition

import android.content.Context
import android.graphics.BitmapFactory
import com.google.mlkit.vision.common.InputImage
import com.google.mlkit.vision.text.TextRecognition
import com.google.mlkit.vision.text.latin.TextRecognizerOptions
import java.io.File
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlinx.coroutines.suspendCancellableCoroutine
import uniffi.text_recognition.TextRecognitionException
import uniffi.text_recognition.TextRecognizer

class MlKitTextRecognizer(@Suppress("unused") private val context: Context) : TextRecognizer {
    private val client = TextRecognition.getClient(TextRecognizerOptions.DEFAULT_OPTIONS)

    override suspend fun recognize(imagePath: String): List<String> {
        if (!File(imagePath).exists()) throw TextRecognitionException.Platform("no file at $imagePath")
        val bitmap = BitmapFactory.decodeFile(imagePath) ?: throw TextRecognitionException.Platform("cannot decode $imagePath")
        val image = InputImage.fromBitmap(bitmap, 0)
        return suspendCancellableCoroutine { cont ->
            client.process(image)
                .addOnSuccessListener { text -> cont.resume(text.textBlocks.flatMap { b -> b.lines.map { it.text } }) }
                .addOnFailureListener { e -> cont.resumeWithException(TextRecognitionException.Platform(e.message ?: "ML Kit failure")) }
        }
    }
}
