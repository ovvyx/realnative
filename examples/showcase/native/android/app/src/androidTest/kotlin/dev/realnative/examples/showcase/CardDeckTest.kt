package dev.realnative.examples.showcase

import android.content.Context
import android.content.Intent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createEmptyComposeRule
import androidx.compose.ui.unit.dp
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The `cards` module (`card_deck` screen): a tap turns the card over and back, a drag past a fifth
 * of its width answers, a short one springs back, TalkBack actions answer. Twin: CardDeckTests (iOS).
 */
@OptIn(ExperimentalTestApi::class)
@RunWith(AndroidJUnit4::class)
class CardDeckTest {
    @get:Rule val rule = createEmptyComposeRule()
    private val context = ApplicationProvider.getApplicationContext<Context>()

    private fun launch(body: () -> Unit) {
        val intent = Intent(context, MainActivity::class.java).putExtra("rn-screen", "card_deck")
        ActivityScenario.launch<MainActivity>(intent).use {
            rule.waitUntilAtLeastOneExists(hasText("Known 0 · Again 0"), 10_000)
            body()
        }
    }

    private fun waitFor(text: String) = rule.waitUntilAtLeastOneExists(hasText(text), 3_000)
    private fun gone(text: String) = rule.waitUntilDoesNotExist(hasText(text), 3_000)

    private fun SemanticsNodeInteraction.drag(dx: Float, ms: Long) {
        performTouchInput { swipe(center, center + Offset(dx.dp.toPx(), 0f), durationMillis = ms) }
    }
    private fun SemanticsNodeInteraction.centerX() = getUnclippedBoundsInRoot().let { (it.left + it.right).value / 2 }

    @Test fun tapTurnsTheCardOverAndBack() = launch {
        rule.onNodeWithText("France").performClick()
        waitFor("Paris")
        gone("France")
        // The back takes the tap now (the front is out of reach).
        rule.onNodeWithText("Paris").performClick()
        waitFor("France")
        gone("Paris")
    }

    @Test fun dragsAnswerOrSpringBack() = launch {
        val x = rule.onNodeWithText("France").centerX()
        rule.onNodeWithText("France").drag(30f, 800)
        Thread.sleep(1_000)
        rule.waitForIdle()
        rule.onNodeWithText("Known 0 · Again 0").assertExists("a short drag answered")
        assertEquals("the card did not spring back", x, rule.onNodeWithText("France").centerX(), 1f)

        rule.onNodeWithText("France").drag(200f, 200)
        waitFor("Known 1 · Again 0")
        waitFor("Japan")

        rule.onNodeWithText("Japan").drag(-200f, 200)
        waitFor("Known 1 · Again 1")
        waitFor("Kenya")
        rule.waitForIdle()
        assertEquals(x, rule.onNodeWithText("Kenya").centerX(), 1f)
    }

    // The answers are actions of the card's button, the element TalkBack focuses (it reads the word).
    @Test fun talkBackActionsAnswer() = launch {
        rule.onNodeWithText("France").performCustomAccessibilityActionWithLabel("Known")
        waitFor("Known 1 · Again 0")
        waitFor("Japan")
        rule.onNodeWithText("Japan").performCustomAccessibilityActionWithLabel("Again")
        waitFor("Known 1 · Again 1")
        // Only that button has them: no other node offers the answers.
        assertEquals(1, rule.onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsActions.CustomActions)).fetchSemanticsNodes().size)
    }
}
