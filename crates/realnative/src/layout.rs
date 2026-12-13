//! Layout: size, padding, margins, flex, gaps, alignment (the same flexbox subset on both platforms).

use crate::*;

/// Main-axis distribution in `vstack!`/`hstack!`.
#[derive(Clone, Copy)]
pub enum Justify {
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

/// Cross-axis alignment of children. Default: `Stretch` in columns, `Start` in rows.
#[derive(Clone, Copy)]
pub enum Align {
    Start,
    Center,
    End,
    Stretch,
    /// In a row, children line up on their first text baseline (a view without text: its bottom
    /// edge). In a column, as `Start`.
    Baseline,
}

impl View {
    /// Space outside the box and its background, counted by the layout.
    pub fn margin(self, all: f64) -> View {
        self
    }

    /// Margin on the left and right.
    pub fn margin_h(self, v: f64) -> View {
        self
    }

    /// Margin above and below.
    pub fn margin_v(self, v: f64) -> View {
        self
    }

    /// The smallest width the layout may give.
    pub fn min_width(self, v: f64) -> View {
        self
    }

    /// The largest width the layout may give.
    pub fn max_width(self, v: f64) -> View {
        self
    }

    /// The smallest height the layout may give.
    pub fn min_height(self, v: f64) -> View {
        self
    }

    /// The largest height the layout may give.
    pub fn max_height(self, v: f64) -> View {
        self
    }

    /// width / height: `.width(..)` plus `.aspect_ratio(16.0 / 9.0)`.
    pub fn aspect_ratio(self, ratio: f64) -> View {
        self
    }

    /// Moves the view without changing the layout.
    pub fn offset(self, x: f64, y: f64) -> View {
        self
    }

    /// Space between children of `vstack!`/`hstack!`, in points (iOS) = dp (Android).
    pub fn gap(self, value: f64) -> View {
        self
    }

    pub fn justify(self, value: Justify) -> View {
        self
    }

    /// This view's alignment in its stack instead of the stack's (`alignSelf`): a full-width button
    /// in a centered column is `.align_self(Align::Stretch)`.
    /// The view's identity: when it changes, this is a new view whose state,
    /// gestures and animations start fresh (a swiped card replaced by the next one).
    /// In a `zstack!`: covers the whole stack without taking part in its size: an overlay, a backdrop, an effect layer.
    pub fn absolute_fill(self) -> View {
        self
    }

    pub fn key(self, value: impl Into<Str>) -> View {
        self
    }

    pub fn align_self(self, value: Align) -> View {
        self
    }

    pub fn align(self, value: Align) -> View {
        self
    }

    /// Wrap children onto new lines when the row is full.
    pub fn wrap(self) -> View {
        self
    }

    /// Grow factor along the parent's main axis.
    pub fn flex(self, grow: f64) -> View {
        self
    }

    /// Shrink factor along the parent's main axis (`flexShrink`): when the children are longer than
    /// the stack, this one gives up a share of the overflow (by the factor times its size) and is laid
    /// out at the smaller size, so a long text wraps or shrinks inside the stack instead of overflowing.
    pub fn flex_shrink(self, shrink: f64) -> View {
        self
    }

    pub fn width(self, value: f64) -> View {
        self
    }

    pub fn height(self, value: f64) -> View {
        self
    }

    /// Padding on all sides.
    pub fn padding(self, value: f64) -> View {
        self
    }

    /// Horizontal padding (left and right).
    pub fn padding_h(self, value: f64) -> View {
        self
    }

    /// Vertical padding (top and bottom).
    pub fn padding_v(self, value: f64) -> View {
        self
    }
}
