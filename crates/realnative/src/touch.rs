//! Touch, gestures and accessibility.

use crate::*;

/// A swipe direction: the way the finger moves.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Swipe {
    Left,
    Right,
    Up,
    Down,
}

/// Shape of the touch area of a `pressable` / `button`.
#[derive(Clone, Copy)]
pub enum HitShape {
    Rect,
    /// Ellipse inscribed in the (expanded) box: a circle for square views.
    Circle,
    Capsule,
    RoundedRect(f64),
}

impl View {
    /// `false`: a button or pressable takes no taps; on any other view the controls inside (switches,
    /// pickers, native views) take no input and look disabled.
    pub fn enabled(self, value: bool) -> View {
        self
    }

    pub fn on_press(self, handler: Handler) -> View {
        self
    }

    /// `button` / `pressable`: held for 0.5 s; the press handler does not run then.
    pub fn on_long_press(self, handler: Handler) -> View {
        self
    }

    /// Any view: two taps in a row.
    pub fn on_double_tap(self, handler: Handler) -> View {
        self
    }

    /// Any view: a quick drag in `direction` (horizontal swipes leave vertical scrolling alone and the
    /// other way round).
    pub fn on_swipe(self, direction: Swipe, handler: Handler) -> View {
        self
    }

    /// Extra touch area around a `pressable`/`button` on every side; layout is unchanged.
    /// Touch areas are always at least 48 × 48 on both platforms.
    pub fn hit_slop(self, value: f64) -> View {
        self
    }

    /// Shape of the touch area of a `pressable`/`button` (default: the rectangle).
    pub fn hit_shape(self, shape: HitShape) -> View {
        self
    }

    /// Opacity while pressed; the view fades back over a quarter second on release, so a quick tap
    /// shows too. `pressable`: default 0.4. `button`: unset, the platform's own feedback (iOS dims to
    /// 0.7, Android shows a ripple); set, it dims to this value on both.
    pub fn pressed_opacity(self, value: f64) -> View {
        self
    }

    /// What VoiceOver/TalkBack read instead of the visible content.
    pub fn accessibility_label(self, label: impl Into<Str>) -> View {
        self
    }

    /// What UI tests find the view by (React Native `testID`): the accessibility identifier on iOS
    /// (a container becomes one element that keeps its children) and the test tag on Android.
    /// VoiceOver and TalkBack do not read it.
    pub fn test_id(self, id: impl Into<Str>) -> View {
        self
    }

    /// Hidden from VoiceOver/TalkBack (decorative content).
    pub fn accessibility_hidden(self) -> View {
        self
    }
}
