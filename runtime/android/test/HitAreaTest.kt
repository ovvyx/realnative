package dev.realnative.runtime

import java.io.File
import org.json.JSONArray
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Runs the shared touch-area table (runtime/conformance/hit-cases.json); the Swift runtime runs the same file. */
class HitAreaTest {
    @Test fun sharedCases() {
        val cases = JSONArray(File(System.getProperty("rn.hitCases")!!).readText())
        assertTrue(cases.length() > 10)
        for (i in 0 until cases.length()) {
            val c = cases.getJSONObject(i)
            val shape = when (c.getString("shape")) {
                "circle" -> RNHitShape.Circle
                "capsule" -> RNHitShape.Capsule
                "roundedRect" -> RNHitShape.RoundedRect(c.getDouble("radius").toFloat())
                else -> RNHitShape.Rect
            }
            val got = rnInHitArea(
                c.getDouble("x").toFloat(), c.getDouble("y").toFloat(),
                c.getDouble("w").toFloat(), c.getDouble("h").toFloat(),
                c.getDouble("slop").toFloat(), shape,
            )
            assertEquals(c.getString("name"), c.getBoolean("inside"), got)
        }
    }
}
