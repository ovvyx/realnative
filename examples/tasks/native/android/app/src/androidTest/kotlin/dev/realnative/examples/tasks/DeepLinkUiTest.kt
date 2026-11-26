package dev.realnative.examples.tasks

import android.content.Intent
import android.net.Uri
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createEmptyComposeRule
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** Twin of the iOS `DeepLinkUITests`: VIEW intents, cold (launch intent) and warm (`onNewIntent`). */
@RunWith(AndroidJUnit4::class)
class DeepLinkUiTest {
    @get:Rule val rule = createEmptyComposeRule()

    private val context = ApplicationProvider.getApplicationContext<android.content.Context>()
    private fun view(url: String) = Intent(Intent.ACTION_VIEW, Uri.parse(url)).setPackage(context.packageName)
    private fun shown(text: String) = rule.waitUntil(5000) { rule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() }

    @Test fun linksOpenScreensColdAndWarm() {
        // Cold: the activity starts with the link.
        // Not closed by the test: the activity also gets later intents (singleTask); the orchestrator
        // clears the app after the test.
        ActivityScenario.launch<MainActivity>(view("tasks://projects/work")).let {
            shown("Work")
            shown("1 task")
            // Warm: the running activity gets the next links (singleTask → onNewIntent).
            context.startActivity(view("tasks://projects/home/tasks/1").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            shown("Task 2 of 2")
            context.startActivity(view("https://tasks.example.com/settings").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            shown("Token: none")
            // Back on the first tab, its root is below the linked screen.
            rule.onNodeWithText("Projects").performClick()
            shown("Task 2 of 2")
            rule.onNodeWithContentDescription("Back").performClick()
            shown("My projects")
        }
    }
}
