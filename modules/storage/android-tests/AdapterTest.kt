package dev.realnative.nm.storage

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class AdapterTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext

    @Test fun directoriesExistAndAreWritable() {
        val p = AndroidAppPaths(context)
        for (d in listOf(p.dataDir(), p.cacheDir())) assertTrue(d, File(d).canWrite())
    }

    @Test fun keystoreRoundTripAndCiphertextOnDisk() {
        val name = "rn_test_${System.nanoTime()}"
        val s = KeystoreSecureStorage(context, name)
        assertNull(s.get("token"))
        s.set("token", "secret-1")
        assertEquals("secret-1", s.get("token"))
        // Stored encrypted.
        val raw = context.getSharedPreferences("${name}_values", 0).getString("token", null)!!
        assertTrue(!raw.contains("secret"))
        // A new instance (app restart) reads it back with the Keystore master key.
        assertEquals("secret-1", KeystoreSecureStorage(context, name).get("token"))
        s.delete("token")
        assertNull(s.get("token"))
    }
}
