package dev.realnative.examples.places

import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The `maps` module on a live Google map: a long press saves a place and opens its card, the list
 * shows it, the map type switches. Twin: PlacesUITests (iOS). Run on an emulator in English.
 */
@OptIn(ExperimentalTestApi::class)
@RunWith(AndroidJUnit4::class)
class PlacesUiTest {
    @get:Rule val rule = createAndroidComposeRule<MainActivity>()

    @Test fun longPressSavesAPlace() {
        rule.waitUntilAtLeastOneExists(hasText("My location"), 15_000)
        rule.onNodeWithText("Satellite").performClick()
        rule.waitUntilAtLeastOneExists(hasText("Hybrid"), 5_000)
        rule.onNodeWithText("Hybrid").performClick()
        rule.onNodeWithText("Terrain").performClick()
        rule.onNodeWithText("Standard").performClick()
        // Give the map a moment to lay out its tiles before the gesture.
        Thread.sleep(2_000)
        // A real touch (the map is an Android view: Compose test input does not reach its gestures).
        val b = rule.onRoot().fetchSemanticsNode().boundsInWindow
        val (x, y) = ((b.left + b.right) / 2).toInt() to ((b.top + b.bottom) / 2).toInt()
        InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand("input swipe $x $y $x $y 1500").close()
        rule.waitUntilAtLeastOneExists(hasText("Remove place"), 15_000)
        rule.onNodeWithText("Places").performClick()
        rule.waitUntilAtLeastOneExists(hasText(",", substring = true), 5_000)
        rule.onNodeWithText("Map").performClick()
        rule.onNodeWithText("Remove place").performClick()
        rule.waitUntilDoesNotExist(hasText("Remove place"), 3_000)
    }
}
