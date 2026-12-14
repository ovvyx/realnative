package dev.realnative.examples.showcase.ui

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import dev.realnative.runtime.LocalRNEnabled
import dev.realnative.runtime.LocalRNTint
import dev.realnative.runtime.RNColor
import dev.realnative.runtime.RNText
import dev.realnative.runtime.rnFillOffer

/**
 * `segmented(options, selected, on_change)` of the `forms` module: Material 3 segmented buttons,
 * one chosen; the width offered, shared equally. `.tint(..)` colors the chosen segment. Twin of
 * `SegmentedView` in `views/ios/Segmented.swift`.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SegmentedView(options: List<String>, selected: String, onChange: (String) -> Unit, modifier: Modifier) {
    val enabled = LocalRNEnabled.current
    val tint = LocalRNTint.current ?: RNColor.primary
    SingleChoiceSegmentedButtonRow(modifier.rnFillOffer(width = true, height = false).fillMaxWidth()) {
        options.forEachIndexed { i, option ->
            SegmentedButton(
                selected = option == selected,
                onClick = { if (option != selected) onChange(option) },
                shape = SegmentedButtonDefaults.itemShape(i, options.size),
                enabled = enabled,
                colors = SegmentedButtonDefaults.colors(
                    activeContainerColor = tint.copy(alpha = 0.18f),
                    activeBorderColor = RNColor.border,
                    inactiveBorderColor = RNColor.border,
                ),
                icon = {},
                label = { RNText(option, maxLines = 1) },
            )
        }
    }
}
