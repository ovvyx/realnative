//! RealNative UI authoring API.
//!
//! UI is written as ordinary Rust against these types so that rustc, rust-analyzer and rustfmt
//! work as usual. The functions are **never executed**: `realnative generate` reads the source
//! with `syn` and emits SwiftUI and Jetpack Compose. `#[rn::screen]` validates the restricted
//! UI subset during `cargo check`, so unsupported code is a compile error with a precise span.
//!
//! Start with `use realnative::prelude::*;`. What is where:
//!
//! | Area | Items |
//! |---|---|
//! | Views | [`text`], [`button`], [`pressable`], [`image`], [`asset_image`], [`input`], [`spinner`], [`progress_bar`], [`modal`], [`show_if`], [`empty`] |
//! | Containers | [`vstack!`], [`hstack!`], [`zstack!`], [`scroll`] |
//! | Lists | [`list`], [`section_list`], [`each`] |
//! | Modifiers | methods of [`View`]: layout, style, text, input, touch, animation, scroll and list settings |
//! | Screens | [`Ui`]: events, navigation, visual [`State`], dialogs, [`ScrollRef`] |
//! | App | [`App`], [`tabs!`], [`tab`], [`stack`] |
//! | Theme | [`Color`] ([`rgb`]), [`Font`] ([`font`]), [`Animation`] ([`spring`], [`ease_in_out`], ..) |
//! | Attributes | [`rn::screen`], [`rn::component`], [`rn::app`], [`rn::theme`], [`rn::style`] |
#![allow(unused_variables)]

// One module per area; everything is re-exported at the crate root and in the prelude.
mod animation;
mod app;
mod base;
mod input;
mod layout;
mod lists;
mod scroll;
mod style;
mod text;
mod touch;
mod ui;
mod views;

pub use animation::*;
pub use app::*;
pub use base::*;
pub use input::*;
pub use layout::*;
pub use lists::*;
pub use scroll::*;
pub use style::*;
pub use touch::*;
pub use ui::*;
pub use views::*;

/// Vertical flex container.
/// Named `vstack` because `column!` collides with `std::column!`.
#[macro_export]
macro_rules! vstack {
    ($($child:expr),* $(,)?) => { $crate::__container(&[$($child),*]) };
}

/// Horizontal flex container.
#[macro_export]
macro_rules! hstack {
    ($($child:expr),* $(,)?) => { $crate::__container(&[$($child),*]) };
}

/// Children stacked on top of each other, first at the bottom.
#[macro_export]
macro_rules! zstack {
    ($($child:expr),* $(,)?) => { $crate::__container(&[$($child),*]) };
}

/// System tab bar (`TabView` / Material `NavigationBar`): `tabs![tab(sets, tr!("tabs.sets")), ..]`.
#[macro_export]
macro_rules! tabs {
    ($($tab:expr),* $(,)?) => { $crate::__tabs(&[$($tab),*]) };
}

/// Localized string by key from `locales/<lang>.json`; keys are validated by `realnative generate`.
#[macro_export]
macro_rules! tr {
    ($key:literal) => {
        $crate::__tr($key)
    };
}

/// Attribute macros: `#[rn::screen(logic = Type)]`, `#[rn::component]`, `#[rn::native_view]`,
/// `#[rn::platform]`.
pub mod rn {
    pub use realnative_macros::{
        app, component, fragment, native_view, platform, screen, style, theme,
    };
}

pub mod prelude {
    pub use crate::{
        Align, Animation, App, Capitalize, Color, ColorScheme, Deceleration, Edge, Font, Handler, BoolHandler, TextHandler, NumHandler,
        HitShape, Justify, Keyboard, KeyboardDismiss, Resize, ReturnKey, ScrollRef, SnapAlign,
        State, Str, Swipe, Tab, TextAlign, TextStyle, Transition, Ui, View, Weight, asset_image,
        button, each, ease_in, ease_in_out, ease_out, empty, font, hstack, image, input, linear,
        list, modal, pressable, progress_bar, rgb, rgba, rn, scroll, section_list, show_if,
        spinner, spring, stack, tab, tabs, text, tr, vstack, zstack,
    };
}
