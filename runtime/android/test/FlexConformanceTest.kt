package dev.realnative.runtime

import java.io.File
import kotlin.math.ceil
import org.json.JSONArray
import org.junit.Assert.assertEquals
import org.junit.Test

/** Runs the shared case table (runtime/conformance/flex-cases.json); the Swift runtime runs the same file. */
class FlexConformanceTest {
    @Test fun sharedCases() {
        val cases = JSONArray(File(System.getProperty("rn.flexCases")!!).readText())
        for (ci in 0 until cases.length()) {
            val c = cases.getJSONObject(ci)
            val st = c.getJSONObject("style")
            val style = FlexStyle(
                FlexDirection.valueOf(st.getString("direction").uppercase()),
                st.optDouble("gap", 0.0),
                FlexJustify.valueOf(st.optString("justify", "start").uppercase().replace('-', '_')),
                FlexAlign.valueOf(st.optString("align", "stretch").uppercase()),
                st.optBoolean("wrap", false),
            )
            val kidsJ = c.getJSONArray("children")
            val kids = (0 until kidsJ.length()).map { ki ->
                val k = kidsJ.getJSONObject(ki)
                FlexChild(
                    k.optDouble("grow", 0.0), k.optBoolean("fixed"),
                    k.optString("alignSelf").takeIf { it.isNotEmpty() }?.let { FlexAlign.valueOf(it.uppercase()) },
                    shrink = k.optDouble("shrink", 0.0),
                    baseline = if (k.has("baseline")) { _, _ -> k.getDouble("baseline") } else null,
                ) { wp, hp ->
                    if (k.has("text")) {
                        val ideal = k.getDouble("text") * k.getDouble("charW"); val lh = k.getDouble("lineH")
                        val w = when (wp) { Proposal.Ideal -> ideal; is Proposal.AtMost -> minOf(ideal, wp.v); is Proposal.Exactly -> wp.v }
                        val lines = if (w > 0) ceil(ideal / w) else 1.0
                        Pair(w, if (hp is Proposal.Exactly) hp.v else lines * lh)
                    } else if (k.optBoolean("fixed")) {
                        // A fixed-size view (`.width(..)` / `.height(..)`) keeps its size under any proposal.
                        Pair(k.getDouble("w"), k.getDouble("h"))
                    } else {
                        Pair(if (wp is Proposal.Exactly) wp.v else k.getDouble("w"), if (hp is Proposal.Exactly) hp.v else k.getDouble("h"))
                    }
                }
            }
            fun proposal(key: String): Proposal = when {
                c.has("exact" + key.replaceFirstChar { it.uppercase() }) -> Proposal.Exactly(c.getDouble("exact" + key.replaceFirstChar { it.uppercase() }))
                c.has(key) -> Proposal.AtMost(c.getDouble(key))
                else -> Proposal.Ideal
            }
            val r = flexLayout(style, kids, proposal("width"), proposal("height"))
            val frames = r.frames.map { listOf(it.x, it.y, it.w, it.h) }
            val e = c.getJSONObject("expect")
            val es = e.getJSONArray("size")
            assertEquals("${c.getString("name")} size", listOf(es.getDouble(0), es.getDouble(1)), listOf(r.w, r.h))
            val ef = e.getJSONArray("frames")
            val expFrames = (0 until ef.length()).map { j -> val a = ef.getJSONArray(j); (0 until 4).map { a.getDouble(it) } }
            assertEquals("${c.getString("name")} frames", expFrames, frames)
        }
    }
}
