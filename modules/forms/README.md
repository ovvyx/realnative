# forms

Form controls drawn by the platform: SwiftUI on iOS, Material 3 (Jetpack Compose) on Android. A
view module: no adapters to pass, the views are compiled with the app's generated UI.

| View | Reports | iOS | Android |
|---|---|---|---|
| `switch(value, on_change)` | `bool` | `Toggle`, switch style | `Switch` |
| `checkbox(value, label, on_change)` | `bool` | a `Toggle` drawn as a box (SF Symbols) | `Checkbox` in a toggleable row |
| `radio_group(options, selected, on_change)` | `String` | rows with radio marks (SF Symbols) | `RadioButton` rows in a selectable group |
| `segmented(options, selected, on_change)` | `String` | `Picker`, segmented style | `SingleChoiceSegmentedButtonRow` |
| `select(options, selected, placeholder, on_change)` | `String` | a field opening a `Menu` | a field opening a `DropdownMenu` |

Each control shows the value from the view model and reports a new one; the logic stores it and
the control follows the model (a value the logic refuses springs back). Options are texts from
the view model (`Vec<String>`); a choice is reported as the option's text.

## Setup

1. `app-ui/Cargo.toml` (not app-logic: the module has no logic):
   ```toml
   realnative-forms = "0.1.0-alpha.12"   # or { path = "<framework>/modules/forms" }
   ```
2. Events that carry the value, in app-logic:
   ```rust
   #[derive(uniffi::Enum, Clone, Debug)]
   pub enum SettingsEvent {
       Notify(bool),
       Size(String),
   }
   ```
3. Use the views in a screen:
   ```rust
   use forms::{radio_group, switch};

   hstack![
       text("Notifications").flex(1.0),
       switch(vm.notify, ui.send_with(SettingsEvent::Notify)).accessibility_label("Notifications"),
   ],
   radio_group(&vm.sizes, &vm.size, ui.send_with(SettingsEvent::Size)),
   ```
4. `realnative generate`: the views are copied into the generated UI on both platforms.

`realnative check` reports an event whose payload is not what the view reports
(`Notify(String)` for a switch). `ui.send(..)` instead of `ui.send_with(..)` ignores the value.

`.enabled(cond)` on a control, or on a stack around several, greys it out and stops input (iOS
`.disabled`, Material's `enabled`). `.tint(color)` sets the accent color: the switch's track, the
checked box, the chosen radio mark and segment (the theme's `PRIMARY` otherwise; the iOS segmented
control keeps the system look).

`radio_group`, `segmented` and `select` take the width offered; `switch` and `checkbox` their own
size.

A demo with UI tests on both platforms: `examples/showcase`, screen `form_demo`
(`realnative run ios --screen form_demo`).
