package dev.realnative.examples.showcase

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** `scroll(..)` with RN ScrollView props. Twin of the iOS `ShowcaseUITests` (same gestures, same checks). */
@RunWith(AndroidJUnit4::class)
class ShowcaseUiTest {
    @get:Rule val rule = createAndroidComposeRule<MainActivity>()

    private fun SemanticsNodeInteraction.drag(dx: Float = 0f, dy: Float = 0f) {
        performTouchInput {
            val end = center + Offset(dx.dp.toPx(), dy.dp.toPx())
            swipe(center, end, durationMillis = 800)
        }
        rule.waitForIdle()
    }
    private fun waitForText(text: String, ms: Long = 5_000) =
        rule.waitUntil(ms) { rule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() }

    private fun SemanticsNodeInteraction.left() = getUnclippedBoundsInRoot().left.value
    private fun SemanticsNodeInteraction.top() = getUnclippedBoundsInRoot().top.value
    private fun SemanticsNodeInteraction.centerX() = getUnclippedBoundsInRoot().let { (it.left + it.right).value / 2 }

    @Test fun swipeOnButtonScrollsWithoutPressing() {
        val first = rule.onNodeWithText("First")
        val top = first.top()
        first.drag(dy = -150f)
        assertTrue("the page did not scroll", first.top() < top - 100)
        rule.onNodeWithText("Nothing tapped").assertExists()
        rule.onNodeWithText("Last").performScrollTo().performClick()
        rule.onNodeWithText("Tapped: Last").assertExists()
    }

    @Test fun tapOnButtonInsideScroll() {
        rule.onNodeWithText("First").performClick()
        rule.onNodeWithText("Tapped: First").assertExists()
    }

    @Test fun horizontalScrollWithButtons() {
        val chip = rule.onNodeWithText("Chip 1"); val first = rule.onNodeWithText("First")
        val x0 = chip.left(); val y0 = first.top()
        chip.drag(dx = -150f)
        assertTrue("the carousel did not scroll", chip.left() < x0 - 100)
        assertEquals("a horizontal drag scrolled the page", y0, first.top(), 1f)
        rule.onNodeWithText("Nothing tapped").assertExists()
        rule.onNodeWithText("Chip 8").performScrollTo().performClick()
        rule.onNodeWithText("Tapped: Chip").assertExists()
    }

    @Test fun verticalDragOnCarouselScrollsPage() {
        val chip = rule.onNodeWithText("Chip 1"); val first = rule.onNodeWithText("First")
        val x0 = chip.left(); val y0 = first.top()
        chip.drag(dy = -150f)
        assertTrue("the page did not scroll", first.top() < y0 - 100)
        assertEquals(x0, chip.left(), 1f)
    }

    @Test fun scrollEnabled() {
        rule.onNodeWithText("Lock carousel").performClick()
        val chip = rule.onNodeWithText("Chip 1")
        val x0 = chip.left()
        chip.drag(dx = -150f)
        assertEquals("a locked carousel scrolled", x0, chip.left(), 1f)
        rule.onNodeWithText("Lock carousel").performClick()
        chip.drag(dx = -150f)
        assertTrue(chip.left() < x0 - 100)
    }

    @Test fun paging() {
        val p1 = rule.onNodeWithText("Page 1"); val p2 = rule.onNodeWithText("Page 2")
        val center = p1.centerX()
        p1.drag(dx = -200f)
        assertEquals("did not settle on page 2", center, p2.centerX(), 1f)
        waitForText("Paging: page 2")
        p2.drag(dx = 100f)
        assertEquals("did not settle back on page 2", center, p2.centerX(), 1f)
    }

    @Test fun nestedVerticalScroll() {
        val inner3 = reveal("Inner 3")
        val inner = rule.onNodeWithText("Inner 1"); val first = rule.onNodeWithText("First")
        val y0 = inner.top(); val page0 = first.top()
        inner3.drag(dy = -60f)
        assertTrue("the inner scroll view did not scroll", inner.top() < y0 - 30)
        assertEquals("the page scrolled instead of the inner view", page0, first.top(), 1f)
    }

    @Test fun contentOffsetAndDragEvents() {
        waitForText("Inner: offset")
        reveal("Inner 3").drag(dy = -60f)
        waitForText("Inner: scrolled")
    }

    @Test fun contentInset() {
        waitForText("Inset: y=-40")
        reveal("Inset 1")
        val buttons = rule.onNodeWithText("Inset to 0")
        val first = rule.onNodeWithText("Inset 1"); val last = rule.onNodeWithText("Inset 6")
        fun below(n: SemanticsNodeInteraction, bottom: Boolean = false) =
            n.getUnclippedBoundsInRoot().let { if (bottom) it.bottom else it.top }.value -
                buttons.getUnclippedBoundsInRoot().bottom.value
        // Text bounds sit a little inside their padding; measure that once (same on both edges).
        val start = below(first)
        assertEquals("top inset not shown", 8f + 40 + 8, start, 2.5f)
        buttons.performClick()
        waitForText("Inset: y=0")
        rule.waitForIdle()
        assertEquals("content start not at the top", start - 40, below(first), 1f)
        rule.onNodeWithText("Inset to end").performClick()
        waitForText("Inset: end")
        rule.waitForIdle()
        assertEquals("bottom inset not shown", (8f + 120 - 40) - (start - 48), below(last, bottom = true), 1f)
    }

    @Test fun centerContent() {
        val b = rule.onNodeWithText("Centered").getUnclippedBoundsInRoot()
        val root = rule.onRoot().getUnclippedBoundsInRoot()
        assertEquals((root.left + root.right).value / 2, (b.left + b.right).value / 2, 1f)
    }

    /** Screen pixels inside [b] (window coordinates, px). */
    private fun pixels(b: androidx.compose.ui.geometry.Rect): IntArray {
        Thread.sleep(400)
        val shot = InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot()
        val x = b.left.toInt(); val y = b.top.toInt(); val w = b.width.toInt(); val h = b.height.toInt()
        return IntArray(w * h).also { shot.getPixels(it, 0, w, x, y, w, h) }
    }

    /** A real touch event (window = screen coordinates for this full-screen activity). */
    private fun touch(action: Int, x: Float, y: Float, down: Long) {
        val e = android.view.MotionEvent.obtain(down, android.os.SystemClock.uptimeMillis(), action, x, y, 0)
        e.source = android.view.InputDevice.SOURCE_TOUCHSCREEN
        InstrumentationRegistry.getInstrumentation().uiAutomation.injectInputEvent(e, true)
        e.recycle()
    }

    /**
     * Whether holding a drag on [text] (at the start of its scroll view, dragged towards the start) draws
     * an edge effect over it (stretch or glow). Compose does not move the scroll offset past the edge, so
     * the screen pixels under the text are compared before and while the finger holds. The drag is made
     * of real touch events: Compose test input waits for idle, which never comes while an edge effect is
     * held or springs back.
     */
    private fun edgeEffect(text: String, dx: Float = 0f, dy: Float = 0f): Boolean {
        val node = rule.onNodeWithText(text)
        rule.waitForIdle()
        val b = node.fetchSemanticsNode().boundsInWindow
        val metrics = InstrumentationRegistry.getInstrumentation().targetContext.resources.displayMetrics
        val density = metrics.density
        // The whole row band: below API 31 the effect is a glow at the container edge, not a stretch of the tile.
        val band = androidx.compose.ui.geometry.Rect(0f, b.top, metrics.widthPixels.toFloat(), b.bottom)
        val before = pixels(band)
        val x = b.center.x; val y = b.center.y
        val t = android.os.SystemClock.uptimeMillis()
        touch(android.view.MotionEvent.ACTION_DOWN, x, y, t)
        for (i in 1..10) {
            Thread.sleep(16)
            touch(android.view.MotionEvent.ACTION_MOVE, x + dx * density * i / 10, y + dy * density * i / 10, t)
        }
        val during = pixels(band)
        touch(android.view.MotionEvent.ACTION_UP, x + dx * density, y + dy * density, t)
        Thread.sleep(1500)
        return !before.contentEquals(during)
    }

    /** Pixel test (screenshots): skipped in the fast loop on headless ATD images (`notAnnotation=LargeTest`). */
    @androidx.test.filters.LargeTest
    @Test fun bounces() {
        reveal("Bounce 1")
        assertTrue("default edges: no effect", edgeEffect("Bounce 1", dx = 80f))
        assertTrue("bounces(false): an effect", !edgeEffect("Stiff 1", dx = 80f))
        assertTrue("always_bounce(true) on fitting content: no effect", edgeEffect("Centered", dx = 80f))
    }

    @Test fun scrollMethodsAndOnScroll() {
        rule.onNodeWithText("Flash").performClick()
        rule.onNodeWithText("To end").performClick()
        waitForText("Main: bottom")
        rule.onNodeWithText("Last").assertIsDisplayed()
        rule.onNodeWithText("To top").performClick()
        waitForText("Main: top")
        rule.onNodeWithText("First").assertIsDisplayed()
    }

    @Test fun momentumEvents() {
        // From a control near the top (visible on small screens too), as the iOS twin.
        rule.onNodeWithText("Lock carousel").performTouchInput {
            swipe(center, center + Offset(0f, -300.dp.toPx()), durationMillis = 80)
        }
        waitForText("Momentum: began, ended")
    }

    /**
     * Swipes the page until the node is well inside the screen, as the iOS twin. `performScrollTo` left a
     * node in a horizontal scroll inside the vertical one below the screen on a small device (API 24).
     */
    private fun reveal(text: String): SemanticsNodeInteraction {
        val node = rule.onNodeWithText(text)
        val rootBottom = rule.onRoot().getUnclippedBoundsInRoot().bottom.value
        repeat(10) {
            val b = node.getUnclippedBoundsInRoot()
            if (b.top.value > 150 && b.bottom.value < rootBottom - 100) return node
            rule.onRoot().performTouchInput {
                // In the page's left margin: a drag there moves the page, not a scroll view inside it.
                val start = Offset(6.dp.toPx(), this.height * 0.8f)
                swipe(start, start + Offset(0f, -200.dp.toPx()), durationMillis = 800)
            }
            rule.waitForIdle()
        }
        return node
    }

    private fun SemanticsNodeInteraction.flick(dx: Float) {
        performTouchInput { swipe(center, center + Offset(dx.dp.toPx(), 0f), durationMillis = 60) }
        rule.mainClock.advanceTimeBy(3_000)
        rule.waitForIdle()
    }

    @Test fun snapToInterval() {
        val s1 = reveal("Snap 1")
        val x0 = s1.left()
        // From a tile further right, as the iOS twin (a touch dragged past the screen edge is lost there).
        rule.onNodeWithText("Snap 3").drag(dx = -130f)
        assertEquals(100f, x0 - s1.left(), 1f)
        rule.onNodeWithText("Snap 3").flick(-250f)
        val off = x0 - s1.left(); val r = off % 100
        assertTrue("the fling did not carry on", off > 200)
        assertTrue("rested at $off, not on a multiple of 100", minOf(r, 100 - r) < 1)
    }

    @Test fun snapToOffsets() {
        val o1 = reveal("Offset 1")
        val x0 = o1.left()
        rule.onNodeWithText("Offset 3").drag(dx = -200f)
        assertEquals(250f, x0 - o1.left(), 1f)
    }

    @Test fun decelerationRate() {
        val f1 = reveal("Fast 1"); val n1 = rule.onNodeWithText("Normal 1")
        val n0 = n1.left(); val f0 = f1.left()
        n1.flick(-150f); f1.flick(-150f)
        val dn = n0 - n1.left(); val df = f0 - f1.left()
        assertTrue("normal fling $dn", dn > 150)
        assertTrue("fast $df vs normal $dn", df < dn * 0.6f)
    }

    private val indicator = SemanticsMatcher.keyIsDefined(androidx.compose.ui.semantics.SemanticsProperties.ProgressBarRangeInfo)

    @Test fun pullToRefresh() {
        rule.onNodeWithText("First").drag(dy = 300f)
        waitForText("Refresh: 1 (refreshing)")
        rule.onNode(indicator).assertExists()
        rule.onNodeWithText("Pull to refresh").assertIsDisplayed()  // refresh_title under the indicator
        rule.onNodeWithText("Finish refresh").performClick()
        waitForText("Refresh: 1 (done)")
        rule.waitUntil(3_000) { rule.onAllNodes(indicator).fetchSemanticsNodes().isEmpty() }
        rule.waitUntil(3_000) { rule.onAllNodesWithText("Pull to refresh").fetchSemanticsNodes().isEmpty() }
        rule.onNodeWithText("Start refresh").performClick()
        rule.waitUntil(3_000) { rule.onAllNodes(indicator).fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithText("Finish refresh").performClick()
        rule.waitUntil(3_000) { rule.onAllNodes(indicator).fetchSemanticsNodes().isEmpty() }
        rule.onNodeWithText("Lock carousel").performClick()
        rule.onNodeWithText("First").drag(dy = 300f)
        rule.onNodeWithText("Refresh: 1 (done)").assertExists()
    }
}

