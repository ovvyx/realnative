package dev.realnative.examples.counter

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.*
import androidx.compose.ui.unit.dp
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** Smoke test of the template app: taps go through Rust and come back as a new view model. */
@RunWith(AndroidJUnit4::class)
class CounterUiTest {
    @get:Rule val rule = createAndroidComposeRule<MainActivity>()

    @Test fun incrementGoesThroughRust() {
        rule.onNodeWithText("Hello from Rust").assertExists()
        rule.onNodeWithText("Count: 0").assertExists()
        rule.onNodeWithText("Reset").assertIsNotEnabled()
        rule.onNodeWithText("Increment").performClick().performClick()
        rule.onNodeWithText("Count: 2").assertExists()
        rule.onNodeWithContentDescription("Details").performClick()
        rule.onNodeWithText("2 is even").assertExists()
        rule.onNodeWithText("Reset").performClick()
        rule.onNodeWithText("Count: 0").assertExists()
    }

    /** Circle touch area of radius 24 dp (16 + 8) around a 32-dp icon, reaching outside its row (see iOS twin). */
    @Test fun touchAreaOfRoundIconButton() {
        val info = rule.onNodeWithContentDescription("Details")
        info.assertWidthIsEqualTo(32.dp)
        // Corner of the expanded box, outside the circle: no reaction.
        info.performTouchInput { click(center + Offset((-21).dp.toPx(), (-21).dp.toPx())) }
        rule.onNodeWithText("0 is even").assertDoesNotExist()
        // 6 dp right of the visible circle (outside the row): inside the touch area.
        info.performTouchInput { click(center + Offset(22.dp.toPx(), 0f)) }
        rule.onNodeWithText("0 is even").assertExists()
    }
}
