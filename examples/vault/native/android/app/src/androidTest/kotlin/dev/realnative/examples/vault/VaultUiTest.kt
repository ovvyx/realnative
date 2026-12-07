package dev.realnative.examples.vault

import android.accessibilityservice.AccessibilityServiceInfo
import android.view.accessibility.AccessibilityNodeInfo
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The `biometrics` module against the system prompt: unlock, a note stored as a secret that opens
 * after another prompt, a signing key whose signature app logic verifies. The prompts are answered
 * with the device PIN (a fingerprint cannot be touched from inside a test). Twin: VaultUITests (iOS).
 *
 * Run on an emulator in English with the PIN 1111: `adb shell locksettings set-pin 1111`.
 */
@OptIn(ExperimentalTestApi::class)
@RunWith(AndroidJUnit4::class)
class VaultUiTest {
    @get:Rule val rule = createAndroidComposeRule<MainActivity>()

    private val automation = InstrumentationRegistry.getInstrumentation().uiAutomation.apply {
        // The prompt is another window: list every window, not only the app's.
        serviceInfo = serviceInfo.apply { flags = flags or AccessibilityServiceInfo.FLAG_RETRIEVE_INTERACTIVE_WINDOWS }
    }

    /** Runs `cmd` on the device and waits for it to finish. */
    private fun shell(cmd: String) {
        android.os.ParcelFileDescriptor.AutoCloseInputStream(automation.executeShellCommand(cmd)).use { it.readBytes() }
    }

    /** A node of any window (the prompt is the system's) whose text or description is `label`. */
    private fun systemNode(label: String): AccessibilityNodeInfo? =
        automation.windows.firstNotNullOfOrNull { w ->
            w.root?.findAccessibilityNodeInfosByText(label)?.firstOrNull()
        }

    /** Waits up to `ms` for a node of any window with `label`. */
    private fun awaitSystem(label: String, ms: Long): AccessibilityNodeInfo? {
        val deadline = System.currentTimeMillis() + ms
        while (System.currentTimeMillis() < deadline) {
            systemNode(label)?.let { return it }
            Thread.sleep(250)
        }
        return null
    }

    /** The prompt is up: switches it to the PIN and enters it. */
    private fun enterPin() {
        val deadline = System.currentTimeMillis() + 8_000
        while (System.currentTimeMillis() < deadline) {
            // "Use PIN" (Android 9+), "Use password" (the support dialog on Android 7–8).
            val usePin = systemNode("Use PIN") ?: systemNode("Use password")
            if (usePin != null) {
                // A real touch: the label itself is not the clickable node.
                val r = android.graphics.Rect().also { usePin.getBoundsInScreen(it) }
                shell("input tap ${r.centerX()} ${r.centerY()}")
                break
            }
            Thread.sleep(250)
        }
        // Android 7–10 asks on a screen of its own, Android 11+ inside the prompt.
        awaitSystem("PIN", 5_000)
        Thread.sleep(700)
        shell("input text 1111")
        shell("input keyevent 66")
    }

    /** Waits for a text; on a timeout the error lists what the screen shows. */
    private fun waitText(text: String, ms: Long = 15_000) {
        try {
            rule.waitUntilAtLeastOneExists(hasText(text), ms)
        } catch (e: Throwable) {
            val shown = rule.onAllNodes(hasText("", substring = true)).fetchSemanticsNodes()
                .mapNotNull { it.config.getOrElseNullable(androidx.compose.ui.semantics.SemanticsProperties.Text) { null }?.joinToString() }
            throw AssertionError("no \"$text\" on screen: $shown", e)
        }
    }

    /** Waits until a button with `label` is enabled (not while the previous event runs), then taps it. */
    private fun tap(label: String) {
        rule.waitUntilAtLeastOneExists(hasText(label) and isEnabled(), 15_000)
        // Below the keyboard or the fold: a test click does not scroll there itself.
        rule.onNode(hasText(label) and isEnabled()).performScrollTo().performClick()
    }

    @Test fun unlockNoteAndSignature() {
        rule.waitUntilAtLeastOneExists(hasText("Unlock", substring = true), 15_000)
        rule.onNodeWithText("Unlock", substring = true).performClick()
        enterPin()
        waitText("Lock")

        // A clean start: a note or key left by an earlier run.
        if (rule.onAllNodes(hasText("Delete note")).fetchSemanticsNodes().isNotEmpty()) tap("Delete note")
        if (rule.onAllNodes(hasText("Delete key")).fetchSemanticsNodes().isNotEmpty()) tap("Delete key")

        rule.onNode(hasSetTextAction()).performTextInput("Locker 1234")
        tap("Save note")
        waitText("Note saved")
        tap("Open note")
        enterPin()
        waitText("Locker 1234")

        tap("Create key")
        tap("Sign in")
        enterPin()
        waitText("Signature verified")

        tap("Delete key")
        rule.waitUntilAtLeastOneExists(hasText("Create key"), 5_000)
        tap("Delete note")
        rule.waitUntilDoesNotExist(hasText("Open note"), 5_000)
        tap("Lock")
        rule.waitUntilAtLeastOneExists(hasText("Unlock", substring = true), 5_000)
    }
}
