package dev.realnative.examples.scan

import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.Until
import android.view.KeyEvent
import org.junit.Assert.assertNotNull
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * End to end: button → app logic (Rust) → PhotoPicker adapter (system Photo Picker) →
 * TextRecognizer adapter (ML Kit) → app logic → view model.
 * Needs the test photo as the newest image on the device:
 * `adb push words.png /sdcard/Pictures/ && adb shell content call --uri content://media --method scan_volume --arg external_primary`.
 */
@RunWith(AndroidJUnit4::class)
class ScanUiTest {
    @get:Rule val rule = createAndroidComposeRule<MainActivity>()
    private val device = UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())

    @OptIn(ExperimentalTestApi::class)
    // Needs the system photo picker: not on headless ATD images; runs in the full matrix.
    @androidx.test.filters.LargeTest
    @Test fun scanWordsFromPickedPhoto() {
        rule.onNodeWithText("Choose photo").performClick()
        pickNewestPhoto()
        rule.waitUntilExactlyOneExists(hasText("hello, native, world"), 20_000)
        rule.onNodeWithText("3 words").assertExists()
        rule.onNodeWithText("Choose photo").assertIsEnabled()
        rule.onNodeWithText("Clear").performClick()
        rule.waitUntilDoesNotExist(hasText("hello, native, world"), 5_000)
    }

    @OptIn(ExperimentalTestApi::class)
    // Needs the system photo picker: not on headless ATD images; runs in the full matrix.
    @androidx.test.filters.LargeTest
    @Test fun cancelledPick() {
        rule.onNodeWithText("Choose photo").performClick()
        // The picker activity covers ours, so the "Scanning…" state is not observable here (iOS checks it).
        if (device.wait(Until.hasObject(By.desc("Cancel")), 15_000)) {
            device.findObject(By.desc("Cancel")).click()
        } else {
            // Document picker (devices without the Photo Picker): back cancels.
            assertNotNull("photo picker did not appear", device.wait(Until.findObject(By.text("words.png")), 5_000))
            device.pressBack()
        }
        rule.waitUntilExactlyOneExists(hasText("No photo selected"), 10_000)
        rule.onNodeWithText("Scanning…").assertDoesNotExist()
    }

    /**
     * The system picker is another process: drive it with UI Automator. Android 11+ (or with the
     * Google Play backport) shows the Photo Picker, newest photo first; older devices without it get the
     * system document picker, where the photo is chosen with the keyboard (taps on its grid from UI
     * Automator did not register on the API 24 emulator).
     */
    private fun pickNewestPhoto() {
        val photo = device.wait(Until.findObject(By.descStartsWith("Photo taken on")), 15_000)
        if (photo != null) return photo.click()
        assertNotNull("photo picker did not appear", device.wait(Until.findObject(By.text("words.png")), 5_000))
        device.pressKeyCode(KeyEvent.KEYCODE_DPAD_DOWN)
        device.pressKeyCode(KeyEvent.KEYCODE_DPAD_DOWN)
        device.pressKeyCode(KeyEvent.KEYCODE_ENTER)
    }
}
