//! Appearance: background, corners, borders, shadows, gradients, opacity, reusable styles.

use crate::*;

/// The app's color scheme: follow the system, or always light / dark.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ColorScheme {
    System,
    Light,
    Dark,
}

impl View {
    /// A border drawn inside the box, following its corner radius.
    pub fn border(self, width: f64, color: Color) -> View {
        self
    }

    /// Clips the content to the box and its corner radius.
    pub fn clip(self) -> View {
        self
    }

    /// Opacity, 0.0 ..= 1.0.
    pub fn opacity(self, v: f64) -> View {
        self
    }

    /// A shadow under the box shape: color, opacity, blur radius, offset; the same on iOS and Android
    /// (not Android `elevation`).
    pub fn shadow(self, color: Color, opacity: f64, radius: f64, x: f64, y: f64) -> View {
        self
    }

    /// Linear gradient background, top to bottom.
    pub fn gradient(self, from: Color, to: Color) -> View {
        self
    }

    /// Linear gradient background, leading to trailing.
    pub fn gradient_horizontal(self, from: Color, to: Color) -> View {
        self
    }

    /// Applies a `#[rn::style]` function: `.apply(card)`. Modifiers after it
    /// refine it.
    pub fn apply(self, style: fn(View) -> View) -> View {
        self
    }

    /// How an image fills its box.
    pub fn resize(self, resize: Resize) -> View {
        self
    }

    /// On an image, a progress bar or a spinner: draws it in one color (an image keeps its alpha:
    /// icons). On any other view: the accent color of the controls inside (a switch's track, a
    /// checkbox, a picker of the `forms` module).
    pub fn tint(self, color: Color) -> View {
        self
    }

    pub fn background(self, color: Color) -> View {
        self
    }

    /// Each corner its own radius (a chat bubble's tail): top left, top right, bottom right, bottom
    /// left (in points; mirrored right to left with the layout direction on neither platform).
    pub fn corner_radii(
        self,
        top_left: f64,
        top_right: f64,
        bottom_right: f64,
        bottom_left: f64,
    ) -> View {
        self
    }

    pub fn corner_radius(self, value: f64) -> View {
        self
    }

    /// Text style of a `text(..)`.
    pub fn style(self, style: TextStyle) -> View {
        self
    }
}
