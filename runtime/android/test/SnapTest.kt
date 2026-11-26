package dev.realnative.runtime

import java.io.File
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Runs the shared snapping table (runtime/conformance/snap-cases.json); the Swift runtime runs the same file. */
class SnapTest {
    @Test fun sharedCases() {
        val cases = JSONArray(File(System.getProperty("rn.snapCases")!!).readText())
        assertTrue(cases.length() > 10)
        for (i in 0 until cases.length()) {
            val c: JSONObject = cases.getJSONObject(i)
            val align = when (c.optString("align")) {
                "center" -> RNSnapAlignment.CENTER
                "end" -> RNSnapAlignment.END
                else -> RNSnapAlignment.START
            }
            val offsets = c.optJSONArray("offsets")?.let { a -> (0 until a.length()).map { a.getDouble(it) } }
            val start = c.optBoolean("snapToStart", true); val end = c.optBoolean("snapToEnd", true)
            val points = RNSnap.points(
                if (c.has("interval")) c.getDouble("interval") else null, offsets, align,
                c.getDouble("viewport"), c.getDouble("max"), start, end,
            )
            val got = RNSnap.target(
                points, c.getDouble("current"), c.getDouble("projected"), c.getInt("direction"),
                c.optBoolean("nextOnly", false),
                if (start) null else offsets?.first(), if (end) null else offsets?.last(),
            )
            assertEquals(c.getString("name"), c.getDouble("expect"), got, 0.001)
        }
        assertEquals(1.0, RNSnap.decelerationFactor(0.998), 1e-9)
        assertTrue(RNSnap.decelerationFactor(0.99) < 0.2)
    }
}
