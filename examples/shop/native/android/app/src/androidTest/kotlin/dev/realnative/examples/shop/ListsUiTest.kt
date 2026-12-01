package dev.realnative.examples.shop

import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs

/**
 * The shop's lists: visible rows reported to app logic and `scroll_to_index`, a section list with
 * sticky headers and `scroll_to_section`, a horizontal grid, and new rows on top after pull to
 * refresh. Twin of the iOS `ListsUITests`.
 */
@RunWith(AndroidJUnit4::class)
class ListsUiTest {
    @get:Rule val rule = createAndroidComposeRule<MainActivity>()

    private fun shown(text: String, substring: Boolean = false) =
        rule.waitUntil(8000) { rule.onAllNodesWithText(text, substring = substring).fetchSemanticsNodes().isNotEmpty() }

    private fun seenText(): String = rule.onAllNodesWithText("Showing ", substring = true)
        .fetchSemanticsNodes().firstOrNull()?.config
        ?.let { c -> if (androidx.compose.ui.semantics.SemanticsProperties.Text in c) c[androidx.compose.ui.semantics.SemanticsProperties.Text] else null }
        ?.joinToString("") ?: ""

    @Test fun theGridReportsVisibleProductsAndScrollsBackToTheTop() {
        shown("Showing 1–", substring = true)
        // The grid (the first scrollable; the category chips in its header scroll too).
        val grid = rule.onAllNodes(hasScrollToIndexAction()).onFirst()
        repeat(4) { grid.performTouchInput { swipeUp(durationMillis = 150) } }
        rule.waitUntil(5000) { seenText().isNotEmpty() && !seenText().startsWith("Showing 1–") }
        rule.onNodeWithText("Top").performClick()
        rule.waitUntil(5000) { seenText().startsWith("Showing 1–") }
    }

    @Test fun sectionsJumpToACategoryAndKeepTheirHeaderOnTop() {
        rule.onNodeWithText("Deals").performClick()
        shown("1025 deals")
        val chips = rule.onAllNodesWithText("Lamps").onFirst().fetchSemanticsNode().boundsInRoot
        rule.onAllNodesWithText("Ceramics").onFirst().performClick()
        // The header: the "Ceramics" text below the chips that is not a row (rows, pressable, show
        // their category too).
        fun top() = rule.onAllNodes(hasText("Ceramics") and hasClickAction().not()).fetchSemanticsNodes()
            .map { it.boundsInRoot }.filter { it.top > chips.bottom - 1 }.minByOrNull { it.top }
        rule.waitUntil(5000) { top()?.let { abs(it.top - chips.bottom) < 80 * rule.density.density } == true }
        val header = top()!!
        // A slow drag in the list, within the section.
        rule.onRoot().performTouchInput { swipeUp(startY = bottom - 400f, endY = bottom - 700f, durationMillis = 600) }
        rule.waitForIdle()
        val after = top()!!
        val all = rule.onAllNodesWithText("Ceramics").fetchSemanticsNodes().map { it.boundsInRoot }
        assertTrue("header moved from $header to $after; chips $chips; all $all", abs(after.top - header.top) < 2)
    }

    @Test fun quickPicksAreATwoRowGridAndRefreshAddsAShelfOnTop() {
        rule.onNodeWithText("Discover").performClick()
        shown("Quick picks")
        val below = rule.onNodeWithText("Quick picks").fetchSemanticsNode().boundsInRoot.bottom
        // The first column of the grid: two picks one above the other.
        val picks = rule.onAllNodes(hasClickAction()).fetchSemanticsNodes().map { it.boundsInRoot }
            .filter { it.top > below && it.top < below + 140 * rule.density.density && it.width > 150 * rule.density.density }
            .sortedWith(compareBy({ it.left }, { it.top }))
        assertTrue("$picks", picks.size >= 2)
        assertTrue("$picks", abs(picks[0].left - picks[1].left) < 1 && picks[1].top > picks[0].bottom)
        // Pull to refresh: new arrivals on top, shown.
        rule.onAllNodes(hasScrollToIndexAction()).onFirst()
            .performTouchInput { swipeDown(startY = top + 10f, endY = bottom, durationMillis = 400) }
        shown("Just in: drop 1")
        rule.onNodeWithText("Just in: drop 1").assertIsDisplayed()
    }
}
