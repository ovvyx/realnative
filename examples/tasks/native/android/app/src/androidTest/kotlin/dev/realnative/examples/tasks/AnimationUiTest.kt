package dev.realnative.examples.tasks

import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** Twin of the iOS `AnimationUITests`; also checks the transition is in progress mid-way (test clock). */
@RunWith(AndroidJUnit4::class)
class AnimationUiTest {
    @get:Rule val rule = createAndroidComposeRule<MainActivity>()

    private fun shown(text: String) = rule.waitUntil(5000) { rule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() }

    @Test fun noteEntersAndLeaves() {
        shown("Home · 2 tasks")
        rule.onNodeWithText("Home · 2 tasks").performClick()
        shown("Open first task")
        rule.onNodeWithText("Open first task").performClick()
        shown("Task 1 of 2")
        rule.onNodeWithText("2 liters").assertDoesNotExist()
        // Hold the clock: halfway through the 200 ms transition the note is already there.
        rule.mainClock.autoAdvance = false
        rule.onNodeWithText("Show note").performClick()
        rule.mainClock.advanceTimeBy(100)
        rule.onNodeWithText("2 liters").assertExists()
        rule.mainClock.autoAdvance = true
        rule.onNodeWithText("Show note").performClick()
        rule.waitUntil(3000) { rule.onAllNodesWithText("2 liters").fetchSemanticsNodes().isEmpty() }
    }

    /** A tap on a scroll view inside a pressable is the pressable's (no keyboard up). */
    @Test fun tapOnScrollInsidePressable() {
        shown("Home · 2 tasks")
        rule.onNodeWithText("Home · 2 tasks").performClick()
        shown("Open first task")
        rule.onNodeWithText("Open first task").performClick()
        shown("Task 1 of 2")
        val card = rule.onNodeWithContentDescription("Note card")
        // On the scroll view (the upper part), not on the control below it.
        card.performTouchInput { click(percentOffset(0.8f, 0.25f)) }
        shown("2 liters")
        card.performTouchInput { click(percentOffset(0.8f, 0.25f)) }
        rule.waitUntil(3000) { rule.onAllNodesWithText("2 liters").fetchSemanticsNodes().isEmpty() }
    }
}
