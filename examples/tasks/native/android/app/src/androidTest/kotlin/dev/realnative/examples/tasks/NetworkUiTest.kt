package dev.realnative.examples.tasks

import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** Twin of the iOS `NetworkUITests` (OkHttp). */
@RunWith(AndroidJUnit4::class)
class NetworkUiTest {
    @get:Rule val rule = createAndroidComposeRule<MainActivity>()

    @Test fun httpThroughNativeStack() {
        rule.waitUntil(5000) { rule.onAllNodesWithText("Settings").fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithText("Settings").performClick()
        // A cached query fetches when the tab is shown and the screen updates without an event
        // (realnative_logic::Query + notify_ui); the button refetches and waits.
        rule.waitUntil(15_000) { rule.onAllNodesWithText("Online").fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithText("Check connection").performClick()
        rule.waitUntil(15_000) { rule.onAllNodesWithText("Online").fetchSemanticsNodes().isNotEmpty() }
    }
}
