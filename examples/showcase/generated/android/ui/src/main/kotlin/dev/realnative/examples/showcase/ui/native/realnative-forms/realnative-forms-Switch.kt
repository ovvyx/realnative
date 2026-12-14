package dev.realnative.examples.showcase.ui

import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import dev.realnative.runtime.LocalRNEnabled
import dev.realnative.runtime.LocalRNTint
import dev.realnative.runtime.RNColor

/**
 * `switch(value, on_change)` of the `forms` module: the Material 3 switch, sized by the platform.
 * `.tint(..)` colors its track when on, `.enabled(false)` greys it out. Twin of `SwitchView` in
 * `views/ios/Switch.swift`.
 */
@Composable
fun SwitchView(value: Boolean, onChange: (Boolean) -> Unit, modifier: Modifier) {
    Switch(
        checked = value,
        onCheckedChange = onChange,
        enabled = LocalRNEnabled.current,
        colors = SwitchDefaults.colors(
            checkedTrackColor = LocalRNTint.current ?: RNColor.primary,
            checkedThumbColor = RNColor.onPrimary,
            checkedBorderColor = androidx.compose.ui.graphics.Color.Transparent,
        ),
        modifier = modifier,
    )
}
