package dev.realnative.examples.tasks

import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** The token goes through app logic into the Keystore-backed storage and is read back (twin of iOS). */
@RunWith(AndroidJUnit4::class)
class SecureStorageUiTest {
    @get:Rule val rule = createAndroidComposeRule<MainActivity>()

    private fun shown(text: String) = rule.waitUntil(5000) { rule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() }

    @Test fun tokenRoundTrip() {
        shown("Settings")
        rule.onNodeWithText("Settings").performClick()
        shown("Token: none")
        rule.onNodeWithText("Sign in").performClick()
        shown("Token: saved")
        // A new activity (new screen models) reads it from storage again; the selected tab is restored.
        rule.activityRule.scenario.recreate()
        shown("Token: saved")
        rule.onNodeWithText("Sign out").performClick()
        shown("Token: none")
    }
}
