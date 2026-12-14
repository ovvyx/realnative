package dev.realnative.examples.showcase.ui

import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExposedDropdownMenuDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.realnative.runtime.LocalRNEnabled
import dev.realnative.runtime.LocalRNTint
import dev.realnative.runtime.RNColor
import dev.realnative.runtime.RNText
import dev.realnative.runtime.rnFillOffer

/**
 * `select(options, selected, placeholder, on_change)` of the `forms` module: a bordered field with
 * the chosen option (or the placeholder) and an arrow, opening a Material 3 dropdown menu of the
 * options under it. Takes the width offered. Twin of `SelectView` in `views/ios/Select.swift`.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SelectView(options: List<String>, selected: String, placeholder: String, onChange: (String) -> Unit, modifier: Modifier) {
    val enabled = LocalRNEnabled.current
    var expanded by remember { mutableStateOf(false) }
    val chosen = selected in options
    Box(modifier.rnFillOffer(width = true, height = false).fillMaxWidth()) {
        Row(
            Modifier
                .fillMaxWidth()
                .border(1.dp, RNColor.border, RoundedCornerShape(10.dp))
                .clickable(enabled = enabled, role = Role.DropdownList) { expanded = true }
                .semantics { contentDescription = if (chosen) selected else placeholder }
                .alpha(if (enabled) 1f else 0.4f)
                .padding(start = 12.dp, end = 4.dp, top = 10.dp, bottom = 10.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            RNText(
                if (chosen) selected else placeholder,
                color = if (chosen) RNColor.text else RNColor.placeholder,
                maxLines = 1,
                modifier = Modifier.weight(1f),
            )
            Box(Modifier.alpha(0.7f)) { ExposedDropdownMenuDefaults.TrailingIcon(expanded) }
        }
        DropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }) {
            options.forEach { option ->
                DropdownMenuItem(
                    text = { RNText(option, maxLines = 1) },
                    onClick = {
                        expanded = false
                        if (option != selected) onChange(option)
                    },
                    trailingIcon = if (option == selected) {
                        { Text("✓", color = LocalRNTint.current ?: RNColor.primary, style = MaterialTheme.typography.bodyLarge) }
                    } else null,
                )
            }
        }
    }
}
