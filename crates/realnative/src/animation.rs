//! Animations and transitions.

use crate::*;

/// How a change moves (ADR-0008). The same curve and spring on iOS and Android.
#[derive(Clone, Copy)]
pub struct Animation(());

/// Constant speed over `ms` milliseconds.
pub const fn linear(ms: f64) -> Animation {
    Animation(())
}

/// Slow start (cubic Bézier 0.42, 0, 1, 1).
pub const fn ease_in(ms: f64) -> Animation {
    Animation(())
}

/// Slow end (cubic Bézier 0, 0, 0.58, 1).
pub const fn ease_out(ms: f64) -> Animation {
    Animation(())
}

/// Slow start and end (cubic Bézier 0.42, 0, 0.58, 1).
pub const fn ease_in_out(ms: f64) -> Animation {
    Animation(())
}

/// A spring: `response` seconds (period without damping), `damping` 0 < d <= 1 (1 = no bounce).
pub const fn spring(response: f64, damping: f64) -> Animation {
    Animation(())
}

/// How a `show_if(..)` view enters and leaves.
#[derive(Clone, Copy)]
pub enum Transition {
    Fade,
    Scale,
    Slide(Edge),
}

#[derive(Clone, Copy)]
pub enum Edge {
    Top,
    Bottom,
    Leading,
    Trailing,
}

impl View {
    /// How a `show_if(..)` view enters and leaves (default `Transition::Fade`).
    pub fn transition(self, t: Transition) -> View {
        self
    }

    /// How this view's `*_when` effects (or a `show_if` transition) move: `.animation(spring(0.4, 0.8))`.
    pub fn animation(self, a: Animation) -> View {
        self
    }

    /// Scales the view; the layout keeps its size.
    pub fn scale(self, s: f64) -> View {
        self
    }

    /// Rotates the view by degrees.
    pub fn rotate(self, degrees: f64) -> View {
        self
    }

    /// Scaled while `cond` holds, animated with `.animation(..)`.
    /// While `cond` holds the view grows to `scale` and back, again and again (`half_period_ms` each
    /// way); then it settles at its size. A recording microphone, a live badge.
    pub fn pulse_when(self, cond: bool, scale: f64, half_period_ms: f64) -> View {
        self
    }

    /// While `cond` holds the view fades to `opacity` and back, again and again (`half_period_ms`
    /// each way); then it settles fully opaque. A placeholder while something loads.
    pub fn pulse_opacity_when(self, cond: bool, opacity: f64, half_period_ms: f64) -> View {
        self
    }

    pub fn scale_when(self, cond: bool, s: f64) -> View {
        self
    }

    /// Rotated by degrees while `cond` holds, animated with `.animation(..)`.
    pub fn rotate_when(self, cond: bool, degrees: f64) -> View {
        self
    }

    /// This opacity while `cond` holds, animated with `.animation(..)`.
    pub fn opacity_when(self, cond: bool, opacity: f64) -> View {
        self
    }

    /// Moved while `cond` holds, animated with `.animation(..)`.
    pub fn offset_when(self, cond: bool, x: f64, y: f64) -> View {
        self
    }

    /// Size changes of this view animate (Compose `animateContentSize`, SwiftUI implicit animation).
    pub fn animate_size(self, a: Animation) -> View {
        self
    }
}
