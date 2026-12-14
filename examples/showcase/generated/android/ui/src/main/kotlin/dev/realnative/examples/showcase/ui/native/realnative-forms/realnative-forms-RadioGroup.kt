package dev.realnative.examples.showcase.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.RadioButton
import androidx.compose.material3.RadioButtonDefaults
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
import dev.realnative.runtime.rnFillOffer

/**
 * `radio_group(options, selected, on_change)` of the `forms` module: one row per option with a
 * Material 3 radio button; the whole row selects it (TalkBack: radio buttons in a group). Takes the
 * width offered. Twin of `RadioGroupView` in `views/ios/RadioGroup.swift`.
 */
@Composable
fun RadioGroupView(options: List<String>, selected: String, onChange: (String) -> Unit, modifier: Modifier) {
    val enabled = LocalRNEnabled.current
    val tint = LocalRNTint.current ?: RNColor.primary
    Column(
        modifier
            .rnFillOffer(width = true, height = false)
            .fillMaxWidth()
            .selectableGroup()
            .alpha(if (enabled) 1f else 0.4f),
    ) {
        options.forEach { option ->
            val on = option == selected
            Row(
                Modifier
                    .fillMaxWidth()
                    .selectable(selected = on, enabled = enabled, role = Role.RadioButton) { if (!on) onChange(option) }
                    .padding(vertical = 10.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                RadioButton(
                    selected = on,
                    onClick = null,
                    colors = RadioButtonDefaults.colors(
                        selectedColor = tint,
                        unselectedColor = RNColor.placeholder,
                        disabledSelectedColor = tint,
                        disabledUnselectedColor = RNColor.placeholder,
                    ),
                )
                RNText(option)
            }
        }
    }
}
