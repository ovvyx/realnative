package dev.realnative.examples.showcase.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import dev.realnative.runtime.LocalRNEnabled
import dev.realnative.runtime.LocalRNTint
import dev.realnative.runtime.RNColor
import dev.realnative.runtime.RNText

/**
 * `checkbox(value, label, on_change)` of the `forms` module: the Material 3 checkbox with its label;
 * the whole row toggles it (TalkBack: one checkbox with the label and its state). Disabled, the row
 * fades to 40 % as on iOS. Twin of `CheckboxView` in `views/ios/Checkbox.swift`.
 */
@Composable
fun CheckboxView(value: Boolean, label: String, onChange: (Boolean) -> Unit, modifier: Modifier) {
    val enabled = LocalRNEnabled.current
    val tint = LocalRNTint.current ?: RNColor.primary
    Row(
        modifier
            .toggleable(value = value, enabled = enabled, role = Role.Checkbox, onValueChange = onChange)
            .alpha(if (enabled) 1f else 0.4f),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Checkbox(
            checked = value,
            onCheckedChange = null,
            colors = formColors(tint),
        )
        RNText(label)
    }
}

/** The tint when checked, the placeholder color when not; the same disabled (the row fades). */
@Composable
private fun formColors(tint: androidx.compose.ui.graphics.Color) = CheckboxDefaults.colors(
    checkedColor = tint,
    uncheckedColor = RNColor.placeholder,
    checkmarkColor = RNColor.onPrimary,
    disabledCheckedColor = tint,
    disabledUncheckedColor = RNColor.placeholder,
)
