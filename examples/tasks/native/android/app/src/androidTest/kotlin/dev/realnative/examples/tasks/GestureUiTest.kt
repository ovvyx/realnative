package dev.realnative.examples.tasks

import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** Twin of the iOS `GestureUITests`. */
@RunWith(AndroidJUnit4::class)
class GestureUiTest {
    @get:Rule val rule = createAndroidComposeRule<MainActivity>()

    private fun shown(text: String) = rule.waitUntil(5000) { rule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() }
    private fun gone(text: String) = rule.waitUntil(5000) { rule.onAllNodesWithText(text).fetchSemanticsNodes().isEmpty() }

    @Test fun swipeCardDoubleTapAndLongPress() {
        shown("Home · 2 tasks")
        rule.onNodeWithText("Home · 2 tasks").performClick()
        shown("Open first task")
        rule.onNodeWithText("Open first task").performClick()
        shown("Task 1 of 2")

        rule.onNodeWithText("Buy milk").performTouchInput { swipeLeft() }
        shown("Task 2 of 2")
        shown("Water plants")
        rule.onNodeWithText("Water plants").performTouchInput { swipeRight() }
        shown("Task 1 of 2")
        // A short drag is not a swipe: still the same task.
        rule.onNodeWithText("Buy milk").performTouchInput {
            down(center); moveBy(androidx.compose.ui.geometry.Offset(-40f * density, 0f)); up()
        }
        rule.mainClock.advanceTimeBy(1000)
        shown("Task 1 of 2")

        rule.onAllNodesWithText("2 liters").assertCountEquals(0)
        rule.onNodeWithText("Buy milk").performTouchInput { doubleClick() }
        shown("2 liters")

        rule.onNodeWithText("Back to projects").performClick()
        shown("Work · 1 task")
        rule.onNodeWithText("Work · 1 task").performTouchInput { longClick(durationMillis = 1000) }
        shown("1 task")
        // A sheet over the list: the list is still the stack's screen (a push would have replaced it),
        // and "Work" is only the sheet's title.
        rule.onNodeWithText("Home · 2 tasks").assertExists()
        rule.onAllNodesWithText("Work").assertCountEquals(1)
    }
}
