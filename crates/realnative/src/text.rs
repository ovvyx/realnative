//! Text modifiers: font, color, lines, alignment, decoration.

use crate::*;

impl View {
    /// A theme font for a `text(..)`: `.font(theme::LABEL)` (instead of a built-in `.style(..)`).
    pub fn font(self, font: Font) -> View {
        self
    }

    /// Text color of a `text(..)`.
    pub fn color(self, color: Color) -> View {
        self
    }

    /// Marks a `text(..)` as a heading for VoiceOver/TalkBack navigation.
    /// At most `n` lines; the last ends with "…".
    pub fn max_lines(self, n: u32) -> View {
        self
    }

    /// The font gets smaller until the text fits its width and `max_lines` (`adjustsFontSizeToFit`),
    /// down to `minimum_font_scale` of its size. Off unless set: a long word on one line,
    /// `.max_lines(1).adjusts_font_size_to_fit()`.
    pub fn adjusts_font_size_to_fit(self) -> View {
        self
    }

    /// The smallest font `adjusts_font_size_to_fit` goes to, as a fraction of the size (default 0.1).
    pub fn minimum_font_scale(self, scale: f64) -> View {
        self
    }

    /// `**bold**` and `*italic*` inside the text are styled (inline emphasis from data).
    pub fn markdown(self) -> View {
        self
    }

    /// How the lines line up in the text's box (`textAlign`): `.text_align(TextAlign::Center)`.
    pub fn text_align(self, align: TextAlign) -> View {
        self
    }

    /// Upper-case letters in the current language.
    pub fn uppercase(self) -> View {
        self
    }

    /// Extra space between characters, in points.
    pub fn letter_spacing(self, points: f64) -> View {
        self
    }

    /// A line under the text.
    pub fn underline(self) -> View {
        self
    }

    /// A line through the text.
    pub fn strikethrough(self) -> View {
        self
    }

    pub fn heading(self) -> View {
        self
    }
}
