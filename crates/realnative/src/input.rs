//! Text input and its modifiers.

use crate::*;

/// Text field. The value comes from the view model; edits go to app logic with
/// `.on_change(ui.send_with(Ev::Changed))`. Drawn the same on both platforms; the keyboard is native.
pub fn input(value: impl Into<Str>) -> View {
    unreachable!("RealNative UI code is never executed")
}

/// The software keyboard layout.
#[derive(Clone, Copy)]
pub enum Keyboard {
    Default,
    Email,
    Number,
    Decimal,
    Phone,
    Url,
}

/// Automatic capitalization of typed text.
#[derive(Clone, Copy)]
pub enum Capitalize {
    None,
    Words,
    Sentences,
    Characters,
}

/// The label of the keyboard's return key.
#[derive(Clone, Copy)]
pub enum ReturnKey {
    Default,
    Done,
    Go,
    Next,
    Search,
    Send,
}

impl View {
    /// Placeholder of an `input(..)`.
    /// The placeholder's color of an `input(..)`.
    pub fn placeholder_color(self, color: Color) -> View {
        self
    }

    /// An `input(..)` without its own box (border, background, padding): its container draws one.
    pub fn plain(self) -> View {
        self
    }

    pub fn placeholder(self, text: impl Into<Str>) -> View {
        self
    }

    /// Every edit: `ui.send_with(Ev::Changed)` where the variant is `Changed(String)`.
    pub fn on_change(self, handler: Handler) -> View {
        self
    }

    /// The return key was pressed.
    pub fn on_submit(self, handler: Handler) -> View {
        self
    }

    /// The field got focus.
    pub fn on_focus(self, handler: Handler) -> View {
        self
    }

    /// The field lost focus.
    pub fn on_blur(self, handler: Handler) -> View {
        self
    }

    /// The software keyboard layout.
    pub fn keyboard(self, keyboard: Keyboard) -> View {
        self
    }

    /// Automatic capitalization (default `Sentences`).
    pub fn capitalize(self, capitalize: Capitalize) -> View {
        self
    }

    /// Autocorrection on or off.
    pub fn autocorrect(self, on: bool) -> View {
        self
    }

    /// The label of the keyboard's return key.
    pub fn return_key(self, key: ReturnKey) -> View {
        self
    }

    /// Hidden input for passwords (single-line).
    pub fn secure(self) -> View {
        self
    }

    /// Several lines; grows with its text.
    pub fn multiline(self) -> View {
        self
    }

    /// At most this many characters.
    pub fn max_length(self, characters: u32) -> View {
        self
    }

    /// Focused when the screen appears.
    pub fn auto_focus(self) -> View {
        self
    }
}
