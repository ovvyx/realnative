//! The app: its tabs or its single stack, deep links and the start screen.

use crate::*;

/// The app's root, returned by the `#[rn::app]` function.
pub struct App(());

impl App {
    /// A deep link: `<scheme>://<pattern>` (schemes and web hosts in `realnative.toml` `[links]`)
    /// opens `screen`; `{name}` segments fill its route parameters of that name. A tab's root screen
    /// selects that tab; another screen opens on top of the first tab's root.
    ///
    /// ```ignore
    /// tabs![..].link("projects/{id}", project_detail).link("settings", settings)
    /// ```
    pub fn link<S>(self, pattern: &'static str, screen: S) -> App {
        self
    }

    /// Shows a stack starting at `screen` instead of the app while `open()` is `false`: sign-in,
    /// onboarding (react-navigation "authentication flow"). `open` is an exported app-logic function;
    /// the UI reads it at start, after every event and after `realnative_logic::notify_ui()`.
    ///
    /// ```ignore
    /// tabs![..].gate(app_logic::signed_in, sign_in)
    /// ```
    pub fn gate<S>(self, open: fn() -> bool, screen: S) -> App {
        self
    }

    /// `false`: the tab bar shows icons only; titles stay
    /// the accessibility labels. Needs `.icon(..)` on every tab.
    pub fn show_labels(self, show: bool) -> App {
        self
    }
}

/// One tab of [`tabs!`].
pub struct Tab(());

impl Tab {
    /// Tab bar icon: an asset image (`assets/images/<name>.png`), drawn in the tab bar's colors.
    pub fn icon(self, asset: &'static str) -> Tab {
        self
    }
}

/// One navigation stack starting at `screen`: `#[rn::app] pub fn app() -> App { stack(home) }`.
/// Without an `#[rn::app]` function the app is `stack(<app.start_screen>)`.
pub fn stack<S>(screen: S) -> App {
    unreachable!("RealNative UI code is never executed")
}

/// A tab of the system tab bar; every tab keeps its own navigation stack.
pub fn tab<S>(screen: S, title: impl Into<Str>) -> Tab {
    unreachable!("RealNative UI code is never executed")
}

#[doc(hidden)]
pub fn __tabs(tabs: &[Tab]) -> App {
    unreachable!("RealNative UI code is never executed")
}
