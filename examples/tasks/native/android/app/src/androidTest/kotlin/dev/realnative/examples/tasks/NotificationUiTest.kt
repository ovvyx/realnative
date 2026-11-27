package dev.realnative.examples.tasks

import android.app.NotificationManager
import android.os.Build
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** Twin of the iOS `NotificationUITests`: the notification is posted later and its tap opens the link. */
@RunWith(AndroidJUnit4::class)
class NotificationUiTest {
    // Granted before the activity starts: the app asks for it on launch, and the system dialog over
    // the app hides its Compose hierarchy from the test.
    private val grant: org.junit.rules.TestRule =
        if (Build.VERSION.SDK_INT >= 33) androidx.test.rule.GrantPermissionRule.grant(android.Manifest.permission.POST_NOTIFICATIONS)
        else org.junit.rules.TestRule { base, _ -> base }
    private val compose = createAndroidComposeRule<MainActivity>()
    @get:Rule val chain: org.junit.rules.RuleChain = org.junit.rules.RuleChain.outerRule(grant).around(compose)
    private val rule get() = compose

    private fun shown(text: String, ms: Long = 5000) = rule.waitUntil(ms) { rule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() }

    @Test fun reminderIsPostedAndOpensItsLink() {
        val ctx = rule.activity
        shown("Settings")
        rule.onNodeWithText("Settings").performClick()
        shown("Remind me")
        rule.onNodeWithText("Remind me").performClick()
        shown("Reminder in 3 s")

        val manager = ctx.getSystemService(NotificationManager::class.java)
        rule.waitUntil(20_000) { manager.activeNotifications.any { it.tag == "work" } }
        val posted = manager.activeNotifications.first { it.tag == "work" }
        assertEquals("Prepare slides for Monday", posted.notification.extras.getString("android.text"))
        // What a tap does: the content intent opens the deep link in this app.
        posted.notification.contentIntent.send()
        shown("1 task")
    }

    @Test fun weeklyReminderIsScheduledWithItsDataAndNextTime() {
        shown("Settings")
        rule.onNodeWithText("Settings").performClick()
        shown("Every Monday")
        rule.onNodeWithText("Every Monday").performScrollTo().performClick()
        // App logic read it back from `pending()`: trigger, data, next showing within a week.
        shown("Every Monday at 09:00")
    }
}
