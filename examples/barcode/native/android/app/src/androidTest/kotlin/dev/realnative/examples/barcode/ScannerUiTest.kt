package dev.realnative.examples.barcode

import android.Manifest
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.rule.GrantPermissionRule
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith

/**
 * The scanner with the camera allowed: its photo button, the history tab and its empty state.
 * Twin: ScannerUITests (iOS). Run on an emulator in English.
 */
@RunWith(AndroidJUnit4::class)
class ScannerUiTest {
    private val compose = createAndroidComposeRule<MainActivity>()
    @get:Rule val rules: RuleChain = RuleChain.outerRule(GrantPermissionRule.grant(Manifest.permission.CAMERA)).around(compose)

    @Test fun scannerAndEmptyHistory() {
        compose.waitUntil(10_000) { compose.onAllNodes(androidx.compose.ui.test.hasText("Scan a photo")).fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("History").performClick()
        compose.onNodeWithText("Codes you scan show up here. They stay on this device.").assertExists()
        compose.onNodeWithText("Scan").performClick()
        compose.onNodeWithText("Scan a photo").assertExists()
    }
}
