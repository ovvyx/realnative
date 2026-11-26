package dev.realnative.examples.tasks

import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.FixMethodOrder
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.junit.runners.MethodSorters

/** Navigation (ADR-0013), twin of the iOS `NavigationUITests`. */
@RunWith(AndroidJUnit4::class)
// One process for all tests (unlike iOS, which relaunches the app): `stackSheetAndRefresh` needs the
// seeded sets and runs first.
@FixMethodOrder(MethodSorters.NAME_ASCENDING)
class NavigationUiTest {
    @get:Rule val rule = createAndroidComposeRule<MainActivity>()

    private fun shown(text: String) = rule.waitUntil(3000) { rule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() }
    private fun gone(text: String) = rule.waitUntil(3000) { rule.onAllNodesWithText(text).fetchSemanticsNodes().isEmpty() }

    @Test fun stackSheetAndRefresh() {
        shown("Home · 2 tasks")
        rule.onNodeWithText("My projects").assertIsDisplayed()

        rule.onNodeWithText("Home · 2 tasks").performClick()
        shown("2 tasks")
        rule.onNodeWithText("Home").assertIsDisplayed()

        // Text fields in the sheet (see the iOS twin).
        rule.onNodeWithText("Add task").performClick()
        shown("New task")
        rule.onNodeWithText("Save").assertIsNotEnabled()
        val fields = rule.onAllNodes(hasSetTextAction())
        fields[0].assertIsFocused()
        fields[0].performTextInput("Buy milk")
        fields[1].performTextInput("2 liters")
        rule.onNodeWithText("Save").assertIsEnabled().performClick()
        shown("“Buy milk” is already in the project")
        rule.onNodeWithText("New task").assertIsDisplayed()
        fields[0].performTextReplacement("Call Anna")
        gone("“Buy milk” is already in the project")
        fields[1].performImeAction()
        gone("New task")
        shown("3 tasks")

        rule.onNodeWithText("Open first task").performClick()
        shown("Task 1 of 3")
        rule.onNodeWithText("Next task").performClick()
        shown("Task 2 of 3")
        rule.onNodeWithText("Back to projects").performClick()
        shown("Home · 3 tasks")
        rule.onNodeWithText("My projects").assertIsDisplayed()

        // Top app bar back arrow, then the system back (predictive back dispatcher).
        rule.onNodeWithText("Work · 1 task").performClick()
        shown("1 task")
        rule.onNodeWithContentDescription("Back").performClick()
        shown("Work · 1 task")
        rule.onNodeWithText("Work · 1 task").performClick()
        shown("1 task")
        rule.runOnUiThread { rule.activity.onBackPressedDispatcher.onBackPressed() }
        shown("Work · 1 task")
    }

    @Test fun tabsKeepTheirStacks() {
        shown("Work · 1 task")
        rule.onNodeWithText("Work · 1 task").performClick()
        shown("Delete project")

        // Tests share one process (and the app-logic store): count relative to what is there.
        rule.onNodeWithText("Settings").performClick()
        rule.waitUntil(3000) { rule.onAllNodes(hasText("Total:", substring = true)).fetchSemanticsNodes().isNotEmpty() }
        val before = total()
        rule.onNodeWithText("Projects").performClick()
        shown("Delete project")
        rule.onNodeWithText("Work").assertIsDisplayed()

        rule.onNodeWithText("Delete project").performClick()
        shown("Delete this project?")
        rule.onNode(hasText("Delete project") and hasAnyAncestor(isDialog())).performClick()
        shown("My projects")
        gone("Work · 1 task")
        rule.onNodeWithText("Settings").performClick()
        shown(if (before - 1 == 1) "Total: 1 task" else "Total: ${before - 1} tasks")
    }

    private fun total(): Int = rule.onNode(hasText("Total:", substring = true)).fetchSemanticsNode()
        .config[androidx.compose.ui.semantics.SemanticsProperties.Text].joinToString("") { it.text }
        .filter { it.isDigit() }.toInt()
}
