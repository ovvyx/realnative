package dev.realnative.examples.showcase

import android.content.Context
import android.content.Intent
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createEmptyComposeRule
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The `forms` module (`form_demo` screen): each control changes the setting in the logic (the
 * summary line), a disabled checkbox ignores taps, TalkBack gets each control's role and state.
 * Twin: FormsTests (iOS).
 */
@OptIn(ExperimentalTestApi::class)
@RunWith(AndroidJUnit4::class)
class FormsTest {
    @get:Rule val rule = createEmptyComposeRule()
    private val context = ApplicationProvider.getApplicationContext<Context>()
    private val start = "notify on · digest off · terms off · Medium · Metric · none"

    private fun launch(body: () -> Unit) {
        val intent = Intent(context, MainActivity::class.java).putExtra("rn-screen", "form_demo")
        ActivityScenario.launch<MainActivity>(intent).use {
            rule.waitUntilAtLeastOneExists(hasText(start), 10_000)
            body()
        }
    }

    private fun summary(text: String) = rule.waitUntilAtLeastOneExists(hasText(text), 3_000)
    private fun role(r: Role) = SemanticsMatcher.expectValue(SemanticsProperties.Role, r)

    @Test fun switchAndCheckboxes() = launch {
        val digest = rule.onNode(hasText("Weekly digest") and role(Role.Checkbox))
        digest.assertIsOff().performClick()
        summary("notify on · digest on · terms off · Medium · Metric · none")
        digest.assertIsOn()

        val notify = rule.onNode(role(Role.Switch) and hasContentDescription("Notifications"))
        notify.assertIsOn().performClick()
        summary("notify off · digest off · terms off · Medium · Metric · none")
        // Off with notifications: disabled.
        digest.assertIsNotEnabled().performClick()
        rule.waitForIdle()
        rule.onNodeWithText("notify off · digest off · terms off · Medium · Metric · none").assertExists()

        rule.onNode(hasText("I accept the terms") and role(Role.Checkbox)).performClick()
        summary("notify off · digest off · terms on · Medium · Metric · none")
    }

    @Test fun radioSegmentedAndSelect() = launch {
        rule.onNode(hasText("Medium") and role(Role.RadioButton)).assertIsSelected()
        rule.onNode(hasText("Large") and role(Role.RadioButton)).performClick()
        summary("notify on · digest off · terms off · Large · Metric · none")
        rule.onNode(hasText("Large") and role(Role.RadioButton)).assertIsSelected()
        rule.onNode(hasText("Medium") and role(Role.RadioButton)).assertIsNotSelected()

        rule.onNodeWithText("Imperial").performClick()
        summary("notify on · digest off · terms off · Large · Imperial · none")

        rule.onNode(hasContentDescription("Choose a country") and role(Role.DropdownList)).performClick()
        rule.waitUntilAtLeastOneExists(hasText("Kenya"), 3_000)
        rule.onNodeWithText("Kenya").performClick()
        summary("notify on · digest off · terms off · Large · Imperial · Kenya")
        rule.onNode(hasContentDescription("Kenya") and role(Role.DropdownList)).assertExists("the field shows the choice")
    }
}
