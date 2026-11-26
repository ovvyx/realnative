package dev.realnative.examples.tasks

import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** Twin of the iOS `LocalizationUITests`. */
@RunWith(AndroidJUnit4::class)
class LocalizationUiTest {
    @get:Rule val rule = createAndroidComposeRule<MainActivity>()

    private fun shown(text: String) = rule.waitUntil(5000) { rule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() }

    @Test fun instantLanguageSwitch() {
        shown("Settings")
        rule.onNodeWithText("Settings").performClick()
        shown("Total: 3 tasks")
        rule.onNodeWithText("Deutsch").performClick()
        shown("Gesamt: 3 Aufgaben")
        rule.onNodeWithText("Geladen: 30").assertExists()
        rule.onNodeWithText("Verbindung prüfen").assertExists()
        rule.onAllNodesWithText("Einstellungen").fetchSemanticsNodes().let { check(it.size == 2) { "tab + title: ${it.size}" } }
        rule.onNodeWithText("Projekte").performClick()
        shown("Meine Projekte")
        rule.onNodeWithText("Home · 2 Aufgaben").assertExists()
        rule.onNodeWithText("Work · 1 Aufgabe").assertExists()
        rule.onAllNodesWithText("Einstellungen")[0].performClick()
        shown("English")
        rule.onNodeWithText("English").performClick()
        shown("Total: 3 tasks")
    }
}
