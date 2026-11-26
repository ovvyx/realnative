package dev.realnative.nm.text_recognition

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.text_recognition.TextRecognitionException

@RunWith(AndroidJUnit4::class)
class AdapterTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext

    private fun makeImage(text: String): String {
        val bmp = Bitmap.createBitmap(900, 300, Bitmap.Config.ARGB_8888)
        Canvas(bmp).apply {
            drawColor(Color.WHITE)
            drawText(text, 40f, 180f, Paint().apply { color = Color.BLACK; textSize = 72f; isFakeBoldText = true; isAntiAlias = true })
        }
        val f = File(context.cacheDir, "ocr-${System.nanoTime()}.png")
        f.outputStream().use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
        return f.absolutePath
    }

    @Test fun recognizesRenderedText() = runBlocking {
        val lines = MlKitTextRecognizer(context).recognize(makeImage("Hello Rust World"))
        assertEquals("hello rust world", lines.joinToString(" ").lowercase())
    }

    @Test fun missingFileIsATypedError() = runBlocking {
        try {
            MlKitTextRecognizer(context).recognize("/nonexistent.png"); fail("expected an error")
        } catch (e: TextRecognitionException.Platform) {
            assertTrue(e.detail, e.detail.contains("no file"))
        }
    }
}
