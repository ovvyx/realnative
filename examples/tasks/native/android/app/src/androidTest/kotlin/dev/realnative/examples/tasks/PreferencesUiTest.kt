package dev.realnative.examples.tasks

import android.database.sqlite.SQLiteDatabase
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import dev.realnative.runtime.RNApp
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.app_logic.rnLoconStart

/**
 * Twin of the iOS `PreferencesUITests`. The process is not restarted inside a test, so the checks
 * read what the next launch reads: the key-value file (with the system SQLite) and the stored
 * language, which `rnLoconStart` restores.
 */
@RunWith(AndroidJUnit4::class)
class PreferencesUiTest {
    @get:Rule val rule = createAndroidComposeRule<MainActivity>()

    private fun shown(text: String) = rule.waitUntil(5000) { rule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() }
    private fun top(text: String) = rule.onNodeWithText(text).fetchSemanticsNode().boundsInRoot.top
    /** Small screens (API 24 Pixel 2): the lazy list composes only what is on screen. */
    private fun reveal(text: String) = rule.onNode(hasScrollAction()).performScrollToNode(hasText(text))

    @Test fun sortOrderIsStored() {
        shown("Home · 2 tasks")
        rule.onNodeWithText("Home · 2 tasks").performClick()
        shown("Add task")
        rule.onNodeWithText("Add task").performClick()
        shown("New task")
        rule.onAllNodes(hasSetTextAction())[0].performTextInput("Call Anna")
        rule.onNodeWithText("Save").performClick()
        shown("3 tasks")
        reveal("Call Anna")
        assertTrue("in the order added", top("Water plants") < top("Call Anna"))
        rule.onNode(hasScrollAction()).performScrollToNode(hasText("Sort: added"))
        rule.onNodeWithText("Sort: added").performClick()
        shown("Sort: A–Z")
        reveal("Water plants")
        assertTrue("by title", top("Call Anna") < top("Water plants"))

        val file = rule.activity.filesDir.resolve("kv.db")
        SQLiteDatabase.openDatabase(file.path, null, SQLiteDatabase.OPEN_READONLY).use { db ->
            db.rawQuery("SELECT value FROM kv WHERE key = 'sort_by_title'", null).use { c ->
                assertTrue(c.moveToFirst())
                assertEquals("true", c.getString(0))
            }
        }
        // A new activity: open the project again; its new screen model reads the order back.
        rule.activityRule.scenario.recreate()
        rule.waitUntil(5000) {
            rule.onAllNodesWithText("Sort: A–Z").fetchSemanticsNodes().isNotEmpty() ||
                rule.onAllNodesWithText("Home · 3 tasks").fetchSemanticsNodes().isNotEmpty()
        }
        if (rule.onAllNodesWithText("Home · 3 tasks").fetchSemanticsNodes().isNotEmpty()) {
            rule.onNodeWithText("Home · 3 tasks").performClick()
        }
        shown("Sort: A–Z")
        reveal("Water plants")
        assertTrue(top("Call Anna") < top("Water plants"))
    }

    @Test fun languageChoiceIsStored() {
        shown("Settings")
        rule.onNodeWithText("Settings").performClick()
        shown("Deutsch")
        rule.onNodeWithText("Deutsch").performClick()
        shown("Einstellungen")
        assertEquals("de", RNApp.prefs.getString("rn.language", null))
        // What the next start does: the stored choice wins over the device language.
        assertEquals("de", rnLoconStart(listOf("en-US"), "de").locale)

        rule.onNodeWithText("System").performClick()
        shown("Settings")
        assertNull(RNApp.prefs.getString("rn.language", null))
    }
}
