package dev.realnative.examples.tasks

import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.FixMethodOrder
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.junit.runners.MethodSorters

/** `list(..)`, twin of the iOS `ListUITests`. */
@RunWith(AndroidJUnit4::class)
@FixMethodOrder(MethodSorters.NAME_ASCENDING)
class ListUiTest {
    @get:Rule val rule = createAndroidComposeRule<MainActivity>()

    private fun shown(text: String, substring: Boolean = false) =
        rule.waitUntil(5000) { rule.onAllNodesWithText(text, substring = substring).fetchSemanticsNodes().isNotEmpty() }

    @Test fun endReachedLoadsPagesAndRefreshResets() {
        rule.onNodeWithText("Settings").performClick()
        shown("Loaded 30")
        rule.onNodeWithText("Activity 90").assertDoesNotExist()
        val list = rule.onNode(hasScrollToIndexAction())
        // Header + 30 rows: scrolling to the last loaded row reaches the end → next page. The header
        // (with the count) is built only when it is in view again.
        list.performScrollToIndex(30)
        shown("Activity 30")
        list.performScrollToIndex(0)
        shown("Loaded 60")
        list.performScrollToIndex(60)
        shown("Activity 60")
        list.performScrollToIndex(0)
        shown("Loaded 90")
        list.performScrollToIndex(90)
        shown("Activity 90")
        list.performScrollToIndex(0)
        shown("Loaded 90")
        list.performTouchInput { swipeDown(startY = top + 10f, endY = bottom, durationMillis = 400) }
        shown("Loaded 30")
    }

    @Test fun rowsHeaderAndRowEvents() {
        shown("Home", substring = true)
        rule.onNode(hasText("Home · ", substring = true)).performClick()
        shown("Remove")
        // Tests of all classes share one process (and the store): count relative to what is there.
        val before = rule.onAllNodesWithText("Remove").fetchSemanticsNodes().size
        rule.onAllNodesWithText("Remove").onFirst().performClick()
        rule.waitUntil(3000) { rule.onAllNodesWithText("Remove").fetchSemanticsNodes().size == before - 1 }
    }
}
