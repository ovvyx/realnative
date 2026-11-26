package dev.realnative.examples.tasks

import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.UiDevice
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** Twin of the iOS `DialogUITests`. */
@RunWith(AndroidJUnit4::class)
class DialogUiTest {
    @get:Rule val rule = createAndroidComposeRule<MainActivity>()

    private fun shown(text: String) = rule.waitUntil(3000) { rule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() }
    private fun gone(text: String) = rule.waitUntil(3000) { rule.onAllNodesWithText(text).fetchSemanticsNodes().isEmpty() }

    @Test fun confirmAndAlert() {
        shown("Work · 1 task")
        rule.onNodeWithText("Work · 1 task").performClick()
        shown("Delete project")
        rule.onNodeWithText("Delete project").performClick()
        shown("Delete this project?")
        rule.onNodeWithText("Its tasks are deleted too.").assertIsDisplayed()
        rule.onNodeWithText("Cancel").performClick()
        gone("Delete this project?")
        rule.onNodeWithText("Work").assertIsDisplayed()

        rule.onNodeWithText("Settings").performClick()
        shown("About")
        rule.onNodeWithText("About").performClick()
        rule.waitUntil(3000) { rule.onAllNodes(hasText("Tasks ", substring = true)).fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithText("OK").performClick()
        rule.waitUntil(3000) { rule.onAllNodes(hasText("Tasks ", substring = true)).fetchSemanticsNodes().isEmpty() }
    }

    /** Needs a browser: not on ATD images; runs in the full matrix. */
    @androidx.test.filters.LargeTest
    @Test fun openUrl() {
        shown("Settings")
        rule.onNodeWithText("Settings").performClick()
        shown("Website")
        rule.onNodeWithText("Website").performClick()
        val device = UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
        rule.waitUntil(10_000) { device.currentPackageName != "dev.realnative.examples.tasks" }
    }
}
