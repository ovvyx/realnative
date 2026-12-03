package dev.realnative.examples.showcase

import android.content.Context
import android.content.Intent
import android.util.Log
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createEmptyComposeRule
import androidx.compose.ui.test.onRoot
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The layout lab (`layout_lab` screen): every `box:` container's frame in dp, logged under the
 * logcat tag `RNLABFRAMES`. The iOS twin writes the same in points (`LabIdentityTests`);
 * `realnative identity` compares them, sizes included.
 */
@RunWith(AndroidJUnit4::class)
class LabIdentityTest {
    @get:Rule val rule = createEmptyComposeRule()
    private val context = ApplicationProvider.getApplicationContext<Context>()
    private val marks = listOf("A1", "Mark", "Caption", "Pic end", "Wide end", "End", "Lead title", "Right", "Bottom", "Tight")

    @OptIn(ExperimentalTestApi::class)
    @Test fun dumpLabFrames() {
        val intent = Intent(context, MainActivity::class.java).putExtra("rn-width", "360").putExtra("rn-screen", "layout_lab")
        ActivityScenario.launch<MainActivity>(intent).use {
            rule.waitUntilAtLeastOneExists(hasText("A1"), 10_000)
            val density = context.resources.displayMetrics.density
            val nodes = mutableListOf<SemanticsNode>()
            fun walk(n: SemanticsNode) { nodes += n; n.children.forEach { walk(it) } }
            walk(rule.onRoot(useUnmergedTree = true).fetchSemanticsNode())
            fun label(n: SemanticsNode) = n.config.getOrNull(SemanticsProperties.Text)?.joinToString("") { it.text }
            val top = nodes.first { label(it) == "A1" }.boundsInRoot.top
            val out = JSONArray(); val seen = mutableSetOf<String>()
            for (n in nodes) {
                val l = label(n) ?: continue
                val b = n.boundsInRoot.translate(0f, -top)
                if (l.isEmpty() || b.top < 0f || b.right / density > 360.5f || !seen.add(l)) continue
                out.put(JSONObject(mapOf(
                    "label" to l, "x" to b.left / density, "y" to b.top / density,
                    "w" to b.width / density, "h" to b.height / density, "button" to false,
                )))
            }
            for (m in marks) assertTrue("missing $m", seen.contains(m))
            Log.i("RNLABFRAMES", out.toString())
        }
    }
}
