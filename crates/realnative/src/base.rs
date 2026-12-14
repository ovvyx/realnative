//! The view type, strings, handlers, colors and fonts.

use crate::*;

/// The single view type. Every component returns `View`, so `if`/`else` branches type-check
/// without boxing.
pub struct View(());

/// A displayable string: a literal, a view-model field or `tr!(..)`.
#[derive(Clone, Copy)]
pub struct Str(());

/// An event handler value: `ui.send(Event::X)` or `state.toggle()`. Never a closure with logic.
#[derive(Clone, Copy)]
pub struct Handler(());

/// A native view's handler given a flag (the new state of a switch): `ui.send_with(Ev::Changed)`
/// with `Changed(bool)`, or `ui.send(..)` to ignore the value.
pub type BoolHandler = Handler;
/// A native view's handler given a text (the chosen option): `ui.send_with(Ev::Changed)` with
/// `Changed(String)`, or `ui.send(..)` to ignore the value.
pub type TextHandler = Handler;
/// A native view's handler given a number (a slider's value): `ui.send_with(Ev::Changed)` with
/// `Changed(f64)`, or `ui.send(..)` to ignore the value.
pub type NumHandler = Handler;

impl From<&str> for Str {
    fn from(_: &str) -> Self {
        Str(())
    }
}

impl From<&String> for Str {
    fn from(_: &String) -> Self {
        Str(())
    }
}

impl From<String> for Str {
    fn from(_: String) -> Self {
        Str(())
    }
}

impl Handler {
    /// After `ui.send(Event::X)`: runs `next` once app logic has handled the event (for an
    /// `async fn handle`, when it finished): `ui.send(Ev::Save).then(ui.pop())`.
    pub fn then(self, next: Handler) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
    /// As [`Handler::then`], only when `cond` holds in the view model the event returned:
    /// `ui.send(Ev::Save).then_if(vm.saved, ui.dismiss())`.
    pub fn then_if(self, cond: bool, next: Handler) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
}

/// The view while `cond` holds, entering and leaving with a transition:
/// `show_if(vm.expanded, text(&vm.details)).transition(Transition::Fade)`.
pub fn show_if(cond: bool, view: View) -> View {
    unreachable!("RealNative UI code is never executed")
}

pub fn empty() -> View {
    unreachable!("RealNative UI code is never executed")
}

/// An sRGB color, `rgb(0x2563EB)`.
#[derive(Clone, Copy)]
pub struct Color(());

pub const fn rgb(hex: u32) -> Color {
    Color(())
}

/// A see-through theme color: `rgba(0x4E3B2C, 0.15)` (a backdrop, a shadow tint). Theme constants only.
pub const fn rgba(hex: u32, alpha: f64) -> Color {
    Color(())
}

impl Color {
    /// The color in dark mode (theme constants): `rgb(0xFFFFFF).dark(0x111827)`.
    pub const fn dark(self, hex: u32) -> Color {
        self
    }
    /// A see-through color in dark mode: `rgba(0x4E3B2C, 0.15).dark_rgba(0x000000, 0.25)`.
    pub const fn dark_rgba(self, hex: u32, alpha: f64) -> Color {
        self
    }
}

/// A theme font: size and line height in points (= dp), `font(15.0, 22.0)`; the system font (SF Pro,
/// Roboto), regular by default. `.family("Lora")` uses `assets/fonts/Lora-<Weight>.ttf|otf`.
#[derive(Clone, Copy)]
pub struct Font(());

pub const fn font(size: f64, line_height: f64) -> Font {
    Font(())
}

impl Font {
    pub const fn weight(self, weight: Weight) -> Font {
        self
    }
    /// A family from `assets/fonts` (files `<Family>-<Weight>.ttf|otf`, e.g. `Lora-SemiBold.ttf`).
    pub const fn family(self, family: &'static str) -> Font {
        self
    }
}

#[doc(hidden)]
pub fn __container(children: &[View]) -> View {
    unreachable!("RealNative UI code is never executed")
}

#[doc(hidden)]
pub fn __tr(key: &'static str) -> Str {
    Str(())
}
