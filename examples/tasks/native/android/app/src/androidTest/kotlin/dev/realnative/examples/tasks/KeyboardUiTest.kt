package dev.realnative.examples.tasks

import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** Keyboard avoidance, twin of the iOS `KeyboardUITests`. */
@RunWith(AndroidJUnit4::class)
class KeyboardUiTest {
    @get:Rule val rule = createAndroidComposeRule<MainActivity>()

    private fun shown(text: String) = rule.waitUntil(5000) { rule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() }

    private fun imeBottom(): Int {
        val root = rule.activity.window.decorView
        return ViewCompat.getRootWindowInsets(root)?.getInsets(WindowInsetsCompat.Type.ime())?.bottom ?: 0
    }

    @Test fun actionsStayAboveKeyboard() {
        shown("Home · 2 tasks")
        rule.onNodeWithText("Home · 2 tasks").performClick()
        shown("Add task")
        rule.onNodeWithText("Add task").performClick()
        shown("New task")
        val field = rule.onAllNodes(hasSetTextAction())[0]
        field.assertIsFocused()
        // `auto_focus` asks for the keyboard; wait until the window reports it.
        rule.waitUntil(5000) { imeBottom() > 0 }
        field.performTextInput("Book flights")
        val windowHeight = rule.activity.window.decorView.height
        rule.waitUntil(3000) {
            val cancel = rule.onNodeWithText("Cancel").fetchSemanticsNode().boundsInWindow
            cancel.bottom <= windowHeight - imeBottom()
        }
        val cancel = rule.onNodeWithText("Cancel").fetchSemanticsNode().boundsInWindow
        val density = rule.activity.resources.displayMetrics.density
        // Pinned to the bottom: right above the keyboard, not left at the top of the sheet.
        assertTrue("${windowHeight - imeBottom() - cancel.bottom}px gap",
            windowHeight - imeBottom() - cancel.bottom < 80 * density)
        // A tap beside the fields hides the keyboard; a tap on a field brings it back, and it stays.
        rule.onAllNodes(isRoot()).onLast().performTouchInput { click(androidx.compose.ui.geometry.Offset(width / 2f, height * 0.42f)) }
        rule.waitUntil(3000) { imeBottom() == 0 }
        field.performClick()
        rule.waitUntil(3000) { imeBottom() > 0 }
        Thread.sleep(1000)
        rule.waitForIdle()
        assertTrue("a tap on a field keeps the keyboard", imeBottom() > 0)
        rule.onNodeWithText("Save").assertIsDisplayed().performClick()
        rule.waitUntil(3000) { rule.onAllNodesWithText("New task").fetchSemanticsNodes().isEmpty() }
        shown("3 tasks")
    }
}
