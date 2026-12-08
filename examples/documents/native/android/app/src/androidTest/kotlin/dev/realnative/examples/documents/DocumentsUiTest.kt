package dev.realnative.examples.documents

import android.accessibilityservice.AccessibilityServiceInfo
import android.graphics.Rect
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import android.view.accessibility.AccessibilityNodeInfo
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

// Drives the system pickers and sheets: the share chooser, the save and
// open dialogs of the documents UI, and the "open with" chooser.
@OptIn(ExperimentalTestApi::class)
@RunWith(AndroidJUnit4::class)
class DocumentsUiTest {
    @get:Rule val rule = createAndroidComposeRule<MainActivity>()

    private val automation = InstrumentationRegistry.getInstrumentation().uiAutomation.apply {
        serviceInfo = serviceInfo.apply { flags = flags or AccessibilityServiceInfo.FLAG_RETRIEVE_INTERACTIVE_WINDOWS }
    }

    private fun shell(cmd: String) {
        ParcelFileDescriptor.AutoCloseInputStream(automation.executeShellCommand(cmd)).use { it.readBytes() }
    }

    private fun find(n: AccessibilityNodeInfo?, match: (String) -> Boolean): AccessibilityNodeInfo? {
        if (n == null) return null
        val t = n.text?.toString() ?: n.contentDescription?.toString()
        if (t != null && match(t)) return n
        for (i in 0 until n.childCount) find(n.getChild(i), match)?.let { return it }
        return null
    }

    private fun system(match: (String) -> Boolean): AccessibilityNodeInfo? =
        automation.windows
            .mapNotNull { it.root }
            .filter { it.packageName != InstrumentationRegistry.getInstrumentation().targetContext.packageName }
            .firstNotNullOfOrNull { find(it, match) }

    private fun waitSystem(timeout: Long = 15_000, match: (String) -> Boolean): Boolean {
        val end = SystemClock.uptimeMillis() + timeout
        while (SystemClock.uptimeMillis() < end) {
            if (system(match) != null) return true
            Thread.sleep(300)
        }
        return false
    }

    // Clicks a node of another app's window, waiting for it to appear. The
    // click goes to the node's clickable ancestor, so a keyboard over it does
    // not matter.
    private fun tapSystem(timeout: Long = 15_000, match: (String) -> Boolean): Boolean {
        val end = SystemClock.uptimeMillis() + timeout
        while (SystemClock.uptimeMillis() < end) {
            var node = system(match)
            while (node != null && !node.isClickable) node = node.parent
            if (node != null && node.performAction(AccessibilityNodeInfo.ACTION_CLICK)) return true
            Thread.sleep(300)
        }
        return false
    }

    // Touches the middle of a node of another app's window: list items of
    // older document pickers ignore accessibility clicks.
    private fun touchSystem(long: Boolean = false, match: (String) -> Boolean): Boolean {
        if (!waitSystem(match = match)) return false
        val r = Rect().also { system(match)!!.getBoundsInScreen(it) }
        val (x, y) = r.centerX() to r.centerY()
        shell(if (long) "input swipe $x $y $x $y 1000" else "input tap $x $y")
        return true
    }

    // Waits for a window of another app whose package passes `match`.
    private fun waitForWindowOf(match: (String) -> Boolean) {
        val own = InstrumentationRegistry.getInstrumentation().targetContext.packageName
        val end = SystemClock.uptimeMillis() + 15_000
        while (automation.windows.none { w -> w.root?.packageName?.toString()?.let { it != own && match(it) } == true }) {
            check(SystemClock.uptimeMillis() < end) { "no window" }
            Thread.sleep(300)
        }
    }

    private fun back() = shell("input keyevent 4")

    // Waits for a node of the app's screen. Right after a system sheet closes the activity may not be
    // resumed yet, and the test rule then finds no screen at all instead of waiting.
    private fun waitFor(matcher: SemanticsMatcher) {
        val end = SystemClock.uptimeMillis() + 15_000
        while (true) {
            try {
                return rule.waitUntilAtLeastOneExists(matcher, end - SystemClock.uptimeMillis())
            } catch (e: IllegalStateException) {
                if (SystemClock.uptimeMillis() > end) throw e
                Thread.sleep(300)
            }
        }
    }

    private fun tap(label: String) {
        waitFor(hasText(label) and isEnabled())
        rule.onAllNodes(hasText(label) and isEnabled()).onFirst().performScrollTo().performClick()
    }

    private fun await(text: String, substring: Boolean = false) = waitFor(hasText(text, substring = substring))

    @Test fun pickShareSaveAndOpen() {
        await("Import documents")
        while (rule.onAllNodes(hasText("Remove")).fetchSemanticsNodes().isNotEmpty()) {
            tap("Remove")
            rule.waitForIdle()
        }
        await("No documents yet.")

        rule.onNode(hasSetTextAction()).performTextInput("Packing list")
        tap("Save as file")
        await("Saved Packing list.txt")
        await("12 bytes · text/plain")

        // Dismissing the chooser shares nothing.
        tap("Share")
        waitForWindowOf { it != "com.android.systemui" }
        Thread.sleep(1_000)
        back()
        await("Not shared")

        // The documents UI suggests the name; saving writes the copy.
        tap("Save a copy")
        check(waitSystem { it.equals("Save", ignoreCase = true) }) { "no save dialog" }
        // Older versions open the dialog in the recent files, where nothing
        // can be saved.
        if (system { it == "Recent" } != null && system { it == "Downloads" } == null) {
            check(tapSystem { it == "Show roots" }) { "no roots" }
            check(tapSystem { it == "Downloads" }) { "no downloads" }
            Thread.sleep(1_000)
        }
        check(tapSystem { it.equals("Save", ignoreCase = true) }) { "no save button" }
        await("Saved a copy of Packing list", substring = true)

        tap("Remove")
        await("No documents yet.")

        // The picker lists the copy just saved.
        tap("Import documents")
        val copy: (String) -> Boolean = { it.startsWith("Packing list") }
        check(touchSystem(match = copy)) { "no recent copy" }
        Thread.sleep(2_000)
        // Older pickers, when several files may be picked, open nothing on a tap: a long press
        // selects, and the toolbar opens the selection.
        if (system(copy) != null) {
            touchSystem(long = true, match = copy)
            check(tapSystem { it.equals("Open", ignoreCase = true) }) { "no open button" }
        }
        await("Imported Packing list", substring = true)
        await("12 bytes · text/plain")

        // A viewer opens the text; coming back leaves the screen as it was.
        tap("Open")
        // With several viewers the system asks which one; after a first choice it offers that one
        // ("Open with HTML Viewer") with "Just once" right away.
        tapSystem(5_000) { it == "HTML Viewer" }
        tapSystem(3_000) { it.equals("Just once", ignoreCase = true) }
        waitForWindowOf { it == "com.android.htmlviewer" }
        back()
        await("Import documents")
        rule.onAllNodes(hasText("Import documents") and isEnabled()).onFirst().assertExists()
    }
}
