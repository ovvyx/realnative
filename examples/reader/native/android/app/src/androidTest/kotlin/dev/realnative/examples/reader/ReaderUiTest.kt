package dev.realnative.examples.reader

import android.view.inputmethod.InputMethodManager
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.click
import androidx.compose.ui.test.doubleClick
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextClearance
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.pinch
import androidx.compose.ui.test.swipeLeft
import androidx.compose.ui.test.swipeUp
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The guide in the `pdf_view`: links, taps, the outline, paging, zoom (buttons, double tap, two
 * fingers), search, the layouts, the locked copy and the cover. Page points are turned into touches
 * by the scroll layout's geometry: a 420 × 595 pt page fitted to the view's width, 5 dp below its top.
 */
@OptIn(ExperimentalTestApi::class)
@RunWith(AndroidJUnit4::class)
class ReaderUiTest {
    @get:Rule val rule = createAndroidComposeRule<MainActivity>()

    private fun await(text: String, substring: Boolean = false) =
        rule.waitUntilAtLeastOneExists(hasText(text, substring = substring), 10_000)

    private fun tap(label: String) {
        // Buttons only: the outline's "Contents" entry shares its title with a heading.
        val button = hasText(label) and hasClickAction() and isEnabled()
        rule.waitUntilAtLeastOneExists(button, 10_000)
        rule.onAllNodes(button).onFirst().performScrollTo().performClick()
    }

    private fun pdf(): SemanticsNodeInteraction = rule.onNodeWithTag("pdf")

    /** A tap on page point (`x`, `y`) of the first page, scrolled to the top. */
    private fun tapPage(x: Float, y: Float) {
        // Let the previous tap's double-tap window pass, so this one counts on its own.
        Thread.sleep(400)
        pdf().performTouchInput {
            val k = width / 420f
            click(Offset(x * k, 5.dp.toPx() + y * k))
        }
    }

    @Test fun readsTheGuide() {
        await("Opened Ridge Trail Guide")
        await("Page 1 of 4 · 100 %")

        // A web link is reported, not opened; a tap elsewhere comes with page points.
        tapPage(150f, 240f)
        await("Link to https://example.com/trails")
        tapPage(210f, 270f)
        await("Tapped page 1 at", substring = true)
        // A link to a page of the document moves there.
        tapPage(100f, 196f)
        await("Page 4 of 4", substring = true)

        tap("Previous")
        await("Page 3 of 4", substring = true)
        tap("Getting there")
        await("Page 2 of 4", substring = true)
        pdf().performTouchInput { swipeUp() }
        rule.waitUntil(10_000) { rule.onAllNodesWithText("Page 2 of 4", substring = true).fetchSemanticsNodes().isEmpty() }

        // Zoom: the app, a double tap, two fingers.
        tap("Zoom 200 %")
        await("200 %", substring = true)
        tap("Fit")
        await("100 %", substring = true)
        pdf().performTouchInput { doubleClick(center) }
        await("200 %", substring = true)
        tap("Fit")
        await("100 %", substring = true)
        pdf().performTouchInput {
            pinch(center - Offset(40f, 0f), center - Offset(200f, 0f), center + Offset(40f, 0f), center + Offset(200f, 0f))
        }
        rule.waitUntil(10_000) { rule.onAllNodesWithText("· 100 %", substring = true).fetchSemanticsNodes().isEmpty() }
        tap("Fit")
        await("100 %", substring = true)

        // Search: both matches are on page 4.
        rule.onNodeWithTag("query").performScrollTo().performTextInput("water")
        tap("Find")
        await("Match 1 of 2")
        await("Page 4 of 4", substring = true)
        tap("Next match")
        await("Match 2 of 2")
        // The keyboard would leave the view a strip a page turn skips over.
        rule.runOnUiThread {
            val window = rule.activity.window.decorView
            rule.activity.getSystemService(InputMethodManager::class.java).hideSoftInputFromWindow(window.windowToken, 0)
        }

        // One page at a time (pages turn upwards), then side by side: a swipe turns the page.
        tap("Contents")
        await("Page 1 of 4", substring = true)
        tap("Layout: scroll")
        await("Layout: pages")
        // A slow swipe past the middle: the position turns one page, with no fling to add another.
        pdf().performTouchInput { swipeUp(centerY + height * 0.3f, centerY - height * 0.3f, durationMillis = 1_000) }
        await("Page 2 of 4", substring = true)
        tap("Layout: pages")
        await("Layout: side by side")
        pdf().performTouchInput { swipeLeft(centerX + width * 0.3f, centerX - width * 0.3f, durationMillis = 1_000) }
        rule.waitUntil(10_000) { rule.onAllNodesWithText("Page 2 of 4", substring = true).fetchSemanticsNodes().isEmpty() }
        tap("Layout: side by side")
        await("Layout: scroll")

        // The locked copy: a wrong password, then the right one.
        tap("Locked copy")
        await("This document needs a password")
        val password = rule.onNodeWithTag("password")
        password.performScrollTo().performTextInput("wrong")
        tap("Unlock")
        await("Wrong password")
        password.performTextClearance()
        password.performTextInput("ridge")
        tap("Unlock")
        await("Opened Ridge Trail Guide")

        tap("Draw the cover")
        await("Cover drawn: 240 × 340 px")
    }
}
