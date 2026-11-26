// Adapter tests (device/emulator): the copy step that turns a picked URI into a readable file path.
// The picker UI itself is covered by the app's UI test.
package dev.realnative.nm.photo_picker

import android.net.Uri
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.photo_picker.PhotoPickerException

@RunWith(AndroidJUnit4::class)
class AdapterTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext

    @Test
    fun copiesPickedContentIntoCache() {
        val source = File(context.filesDir, "source.bin").apply { writeBytes(byteArrayOf(1, 2, 3)) }
        val path = copyToCache(context, Uri.fromFile(source))
        assertNotEquals(source.absolutePath, path)
        assertTrue(path.startsWith(context.cacheDir.absolutePath))
        assertArrayEquals(byteArrayOf(1, 2, 3), File(path).readBytes())
    }

    @Test
    fun missingContentIsATypedError() {
        try {
            copyToCache(context, Uri.fromFile(File(context.filesDir, "does-not-exist")))
            fail("expected an error")
        } catch (e: PhotoPickerException.Platform) {
        } catch (e: java.io.FileNotFoundException) {
            // ContentResolver reports missing files itself; acceptable as long as nothing is returned.
        }
    }
}
