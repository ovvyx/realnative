//! Built-in views: text, buttons, pressables, images, progress, modals.

use crate::*;

/// Text in a built-in text style (default [`TextStyle::Body`]). Bundled font, explicit line height:
/// identical metrics on iOS and Android (ADR-0009).
pub fn text(s: impl Into<Str>) -> View {
    unreachable!("RealNative UI code is never executed")
}

/// Built-in button: label in [`TextStyle::Button`], min height 48, accessible as a button.
pub fn button(label: impl Into<Str>) -> View {
    unreachable!("RealNative UI code is never executed")
}

/// Makes any view tappable (`.on_press`, `.enabled`); exposed to VoiceOver/TalkBack as one button.
pub fn pressable(content: View) -> View {
    unreachable!("RealNative UI code is never executed")
}

/// Remote image, loaded and cached natively (`URLCache` / Coil).
/// Needs `.width(..)` and `.height(..)`; a gray box shows until it loads.
pub fn image(url: impl Into<Str>) -> View {
    unreachable!("RealNative UI code is never executed")
}

/// Bundled image `assets/images/<name>.png`, drawn at 3x (a 96 × 96 px file is 32 × 32 points / dp).
/// Needs `.width(..)` and `.height(..)`.
pub fn asset_image(name: impl Into<Str>) -> View {
    unreachable!("RealNative UI code is never executed")
}

/// How an image fills its box.
#[derive(Clone, Copy)]
pub enum Resize {
    /// Fills the box, cropping (default).
    Cover,
    /// Fits inside the box, keeping the aspect ratio.
    Contain,
    /// Fills the box, distorting.
    Stretch,
}

/// How the lines of a text line up (`.text_align(..)`).
#[derive(Clone, Copy)]
pub enum TextAlign {
    Leading,
    Center,
    Trailing,
}

/// `view` over the whole screen, tab bar included, while `cond` holds (a transparent modal): it
/// draws its own backdrop. The system back gesture / button runs `on_dismiss`, which
/// should clear `cond` in app logic. Put it in a `zstack!` over the screen.
pub fn modal(cond: bool, view: View, on_dismiss: Handler) -> View {
    unreachable!("RealNative UI code is never executed")
}

/// The system's activity indicator (spinning, indeterminate), 20 pt / dp, in `.tint(..)` (default
/// `PRIMARY`): `if vm.loading { spinner() } else { empty() }`.
pub fn spinner() -> View {
    unreachable!("RealNative UI code is never executed")
}

/// A horizontal bar filled to `value` (0.0 ..= 1.0, clamped) in `.tint(..)` (default `PRIMARY`).
/// The track is the background; `.height(..)` is required.
///
/// ```ignore
/// progress_bar(row.mastered).tint(theme::YES).background(theme::TRACK).height(6.0).corner_radius(3.0).clip()
/// ```
pub fn progress_bar(value: f64) -> View {
    unreachable!("RealNative UI code is never executed")
}

/// Font weights (100–900). The bundled Inter has Regular, Semibold and Bold (others map to the
/// nearest); an app family needs a file for each weight it uses.
#[derive(Clone, Copy)]
pub enum Weight {
    Thin,
    ExtraLight,
    Light,
    Regular,
    Medium,
    Semibold,
    Bold,
    ExtraBold,
    Black,
}

/// Built-in type scale (bundled Inter; size / line height in points = dp). Scales with the
/// platform text size setting by one shared factor.
#[derive(Clone, Copy)]
pub enum TextStyle {
    /// 24 / 30, bold
    Title,
    /// 17 / 24, semibold
    Headline,
    /// 15 / 22, regular (default)
    Body,
    /// 13 / 18, regular
    Caption,
    /// 15 / 20, semibold
    Button,
}
