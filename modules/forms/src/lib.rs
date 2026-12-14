//! Form controls drawn by the platform: SwiftUI and Material 3 (`views/ios`, `views/android`),
//! compiled with the app's generated UI. Add to `app-ui/Cargo.toml` and
//! `use forms::{switch, checkbox, radio_group, segmented, select};`.
//!
//! Each control shows the value from the view model and reports a new one through its handler:
//! `ui.send_with(Ev::Changed)` with `Changed(bool)` (switch, checkbox) or `Changed(String)` (the
//! chosen option's text). The logic stores it and the control follows the model: a value the logic
//! refuses springs back. `.enabled(cond)` on a control (or on a stack around several) greys it out
//! and stops input; `.tint(color)` sets its accent color (the theme's `PRIMARY` otherwise).
use realnative::prelude::*;

/// An on/off switch (`Toggle` with the switch style; Material 3 `Switch`), sized by the platform.
/// Reports the new state. Give it a label with `.accessibility_label(..)`, or put it in a row with
/// a text the screen reader reads first.
#[rn::native_view]
pub fn switch(value: bool, on_change: BoolHandler) -> View;

/// A checkbox with its label to the right; the whole row toggles it. Reports the new state.
/// VoiceOver and TalkBack read the label, the state and that it toggles.
#[rn::native_view]
pub fn checkbox(value: bool, label: Str, on_change: BoolHandler) -> View;

/// A column of radio buttons, one per option, each with its text; the whole row selects it.
/// `selected`: the text of the chosen option (none if no option has it). Reports the text of the
/// option tapped. The group takes the width offered.
#[rn::native_view]
pub fn radio_group(options: &[String], selected: Str, on_change: TextHandler) -> View;

/// A segmented control (`Picker` with the segmented style; Material 3 segmented buttons): a few
/// short options side by side, one chosen. Takes the width offered. `selected` and the report as
/// in `radio_group`.
#[rn::native_view]
pub fn segmented(options: &[String], selected: Str, on_change: TextHandler) -> View;

/// A field showing the chosen option that opens the list of options (a menu on iOS, an exposed
/// dropdown menu on Android). `placeholder` shows while no option is chosen. Takes the width
/// offered. `selected` and the report as in `radio_group`.
#[rn::native_view]
pub fn select(options: &[String], selected: Str, placeholder: Str, on_change: TextHandler) -> View;
