package dev.realnative.examples.timezones

import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The meeting (Sunday, March 29, 2026, 09:30 in Berlin, the day Berlin moves to summer time) in five
 * cities, formatted by ICU4X in the app's language, then once more by the system's formatters.
 * Twin: TimeZonesUITests (iOS).
 *
 * Run on an emulator set to English (United States).
 */
@OptIn(ExperimentalTestApi::class)
@RunWith(AndroidJUnit4::class)
class TimeZonesUiTest {
    @get:Rule val rule = createAndroidComposeRule<MainActivity>()

    /** ICU writes a narrow no-break space before AM / PM. */
    private val nnbsp = " "

    private fun shell(cmd: String): String =
        android.os.ParcelFileDescriptor.AutoCloseInputStream(
            InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand(cmd),
        ).use { it.readBytes().decodeToString().trim() }

    private fun waitText(text: String, substring: Boolean = false, ms: Long = 15_000) {
        try {
            rule.waitUntilAtLeastOneExists(hasText(text, substring), ms)
        } catch (e: Throwable) {
            val shown = rule.onAllNodes(hasText("", substring = true)).fetchSemanticsNodes()
                .mapNotNull { it.config.getOrElseNullable(androidx.compose.ui.semantics.SemanticsProperties.Text) { null }?.joinToString() }
            throw AssertionError("no \"$text\" on screen: $shown", e)
        }
    }

    /** Scrolls to the button with `label` and taps it. */
    private fun tap(label: String) {
        val button: SemanticsMatcher = hasText(label)
        rule.waitUntilAtLeastOneExists(button, 15_000)
        rule.onNode(button).performScrollTo().performClick()
    }

    @Test fun meetingInEveryCityAndLanguage() {
        tap("English")
        waitText("Mar 29, 2026, 4:30${nnbsp}PM") // Tokyo
        waitText("Mar 29, 2026, 3:30${nnbsp}AM") // New York
        waitText("UTC+5:30 · same day") // Kolkata
        waitText("Sunday, March 29, 2026 at 9:30${nnbsp}AM in Berlin")
        waitText("Berlin to Tokyo: 8,918.4 km")

        // Seven hours earlier crosses the clock change: 01:30 in winter time, the evening before in New York.
        repeat(7) { tap("1 hour earlier") }
        waitText("Mar 29, 2026, 1:30${nnbsp}AM")
        waitText("UTC+1 · same day")
        waitText("Mar 28, 2026, 8:30${nnbsp}PM")
        waitText("UTC−4 · previous day")
        repeat(7) { tap("1 hour later") }

        tap("Deutsch")
        waitText("Tokio")
        waitText("29.03.2026, 16:30")
        waitText("Sonntag, 29. März 2026 um 09:30 in Berlin")
        waitText("Berlin–Tokio: 8.918,4 km")
        // The system's formatters: German words, the system's 12-hour clock (en-US): "…um 9:30 AM",
        // on Android 7 "…, 9:30 vorm.". Android takes the number separators from the language (iOS:
        // from the region).
        waitText("Sonntag, 29. März 2026", substring = true)
        waitText(" 9:30", substring = true)
        waitText("12-Stunden-Format", substring = true)

        tap("Русский")
        waitText("Токио")
        waitText("29 мар. 2026${nnbsp}г., 16:30")
        waitText("Берлин — Токио: 8 918,4 км")
        tap("English")
        waitText("Tokyo")
        // The device's time zone, on every API level.
        waitText(shell("getprop persist.sys.timezone"), substring = true)
        // "Now: December 7, 2026 at 1:05 PM": the hour the device shows (not UTC's).
        val hour = (shell("date +%H").toInt() + 11) % 12 + 1
        val now = rule.onAllNodes(hasText("Now: ", substring = true)).fetchSemanticsNodes().first()
            .config[androidx.compose.ui.semantics.SemanticsProperties.Text].joinToString()
        org.junit.Assert.assertTrue("$now, device hour $hour", now.contains(" $hour:"))
    }

    /** The user turned on 24-hour time: the system formats follow it, the app's own (ICU4X) keep the language's clock. */
    @Test fun systemFormatsFollowThe24HourSetting() {
        val before = shell("settings get system time_12_24")
        shell("settings put system time_12_24 24")
        try {
            tap("Deutsch") // a new event: the screen reads the formats again
            tap("English")
            waitText("Mar 29, 2026, 4:30${nnbsp}PM") // Tokyo, ICU4X
            waitText("24-hour clock", substring = true)
            waitText("Sunday, March 29, 2026", substring = true)
            waitText("09:30", substring = true)
            tap("Deutsch")
            waitText("24-Stunden-Format", substring = true)
            tap("English")
        } finally {
            if (before == "null" || before.isEmpty()) shell("settings delete system time_12_24")
            else shell("settings put system time_12_24 $before")
        }
    }
}
