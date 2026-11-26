package dev.realnative.examples.scan

import android.content.Context
import android.content.Intent
import android.util.Log
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.junit4.accessibility.enableAccessibilityChecks
import androidx.compose.ui.test.junit4.createEmptyComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.tryPerformAccessibilityChecks
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.roundToInt
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Cross-platform identity (ADR-0009) and accessibility checks of the start screen.
 * `dumpFrames` logs every labelled element's frame in dp under the logcat tag `RNFRAMES`;
 * the iOS twin writes the same in points.
 */
@RunWith(AndroidJUnit4::class)
class LayoutIdentityTest {
    @get:Rule val rule = createEmptyComposeRule()
    private val context = ApplicationProvider.getApplicationContext<Context>()

    @OptIn(ExperimentalTestApi::class)
    @Test fun dumpFrames() {
        val intent = Intent(context, MainActivity::class.java).putExtra("rn-width", "360")
        ActivityScenario.launch<MainActivity>(intent).use {
            rule.waitUntilExactlyOneExists(androidx.compose.ui.test.hasText("Choose photo"), 10_000)
            val density = context.resources.displayMetrics.density
            val out = JSONArray()
            fun walk(n: SemanticsNode) {
                val text = n.config.getOrNull(SemanticsProperties.Text)?.joinToString("") { it.text }
                val desc = n.config.getOrNull(SemanticsProperties.ContentDescription)?.joinToString("")
                val label = desc ?: text
                val b = n.boundsInRoot
                // Only what is fully visible (not clipped by a scroll view) in the shared comparison
                // window (360 × 700 dp from the top-left), as on iOS.
                val visible = b.width.roundToInt() == n.size.width && b.height.roundToInt() == n.size.height &&
                    b.left >= 0f && b.right / density <= 360f && b.top >= 0f && b.bottom / density <= 700f
                if (!label.isNullOrEmpty() && visible) {
                    out.put(JSONObject(mapOf(
                        "label" to label, "x" to b.left / density, "y" to b.top / density,
                        "w" to b.width / density, "h" to b.height / density,
                        "button" to (n.config.getOrNull(SemanticsProperties.Role) != null),
                    )))
                }
                n.children.forEach { walk(it) }
            }
            walk(rule.onRoot().fetchSemanticsNode())
            Log.i("RNFRAMES", out.toString())
        }
    }

    @Test fun accessibilityChecks() {
        rule.enableAccessibilityChecks()
        ActivityScenario.launch(MainActivity::class.java).use {
            rule.onNodeWithText("Choose photo").assertExists()
            rule.onNode(SemanticsMatcher.expectValue(SemanticsProperties.Heading, Unit)).assertExists()
            rule.onRoot().tryPerformAccessibilityChecks()
        }
    }
}
