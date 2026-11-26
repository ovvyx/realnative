package dev.realnative.examples.tasks

import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import dev.realnative.runtime.RNApp
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** Twin of the iOS `AppearanceUITests` (the emulator runs in light mode). */
@RunWith(AndroidJUnit4::class)
class AppearanceUiTest {
    @get:Rule val rule = createAndroidComposeRule<MainActivity>()

    private fun shown(text: String) = rule.waitUntil(5000) { rule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() }

    @Test fun chosenSchemeOverridesSystemAndIsStored() {
        shown("Settings")
        rule.onNodeWithText("Settings").performClick()
        shown("Appearance: light")
        rule.onNodeWithText("Auto").assertIsNotEnabled()
        rule.onNodeWithText("Dark").performClick()
        shown("Appearance: dark")
        rule.onNodeWithText("Dark").assertIsNotEnabled()
        assertEquals(2, RNApp.prefs.getInt("rn.colorScheme", 0))
        // A new activity keeps it.
        rule.activityRule.scenario.recreate()
        shown("Appearance: dark")
        rule.onNodeWithText("Light").performClick()
        shown("Appearance: light")
        rule.onNodeWithText("Auto").performClick()
        shown("Appearance: light")
        assertEquals(0, RNApp.prefs.getInt("rn.colorScheme", -1))
    }
}
