package dev.realnative.examples.tasks

import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** Twin of the iOS `ImageUITests`. */
@RunWith(AndroidJUnit4::class)
class ImageUiTest {
    @get:Rule val rule = createAndroidComposeRule<MainActivity>()

    @Test fun imageBoxesAndTabIcons() {
        rule.waitUntil(5000) { rule.onAllNodesWithText("Home · 2 tasks").fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithText("Home · 2 tasks").performClick()
        rule.waitUntil(3000) { rule.onAllNodesWithContentDescription("Project picture").fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithContentDescription("Project picture").assertWidthIsEqualTo(96.dp).assertHeightIsEqualTo(96.dp)
        rule.onNodeWithText("Settings").performClick()
        rule.waitUntil(5000) { rule.onAllNodesWithContentDescription("Logo").fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithContentDescription("Logo").assertWidthIsEqualTo(136.dp).assertHeightIsEqualTo(46.dp)
        Thread.sleep(3000) // network
        rule.waitForIdle()
    }
}
