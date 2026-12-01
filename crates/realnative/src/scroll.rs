//! `scroll(..)`: the scroll view, its events and its methods.

use crate::*;

/// Scroll view, vertical by default; `.horizontal()` for a horizontal one.
/// A vertical scroll view takes all the height it is offered, so give it `.flex(1.0)` when it shares a
/// `vstack!` with other views. A horizontal one takes the offered width and is as tall as its content.
pub fn scroll(content: View) -> View {
    unreachable!("RealNative UI code is never executed")
}

/// When dragging a scroll view or list hides the keyboard.
#[derive(Clone, Copy)]
pub enum KeyboardDismiss {
    /// Dragging leaves the keyboard up (the default).
    None,
    /// The keyboard goes when a drag begins.
    OnDrag,
    /// iOS: the keyboard follows the finger and goes when dragged off; Android: as `OnDrag`.
    Interactive,
}

/// Where snap points sit relative to a scroll view.
#[derive(Clone, Copy)]
pub enum SnapAlign {
    Start,
    Center,
    End,
}

/// How quickly a scroll view stops after a fling.
#[derive(Clone, Copy)]
pub enum Deceleration {
    /// The platform default (0.998).
    Normal,
    /// 0.99.
    Fast,
    /// A custom rate between 0 and 1.
    Rate(f64),
}

impl View {
    /// Stops on multiples of the scroll view's size.
    pub fn paging(self) -> View {
        self
    }

    /// Scroll indicators of a `scroll(..)` (default `true`).
    pub fn shows_indicators(self, value: bool) -> View {
        self
    }

    /// A view-model field, visual state or `!ui.busy()`.
    pub fn scroll_enabled(self, value: bool) -> View {
        self
    }

    /// `scroll(..)` / `list(..)`: taps inside leave the keyboard up. By default a tap that no
    /// button, pressable or text field inside takes hides the keyboard.
    pub fn keyboard_persists_taps(self) -> View {
        self
    }

    /// `scroll(..)` / `list(..)`: whether dragging hides the keyboard (default `None`).
    pub fn keyboard_dismiss(self, mode: KeyboardDismiss) -> View {
        self
    }

    /// At most every `scroll_event_throttle` ms (default 100, at least
    /// 50 — scroll offsets do not cross into app logic every frame) and once when scrolling stops.
    pub fn on_scroll(self, handler: Handler) -> View {
        self
    }

    /// The shortest time between two `on_scroll` events, in ms; at least 50.
    pub fn scroll_event_throttle(self, ms: f64) -> View {
        self
    }

    /// The user started dragging the scroll view.
    pub fn on_scroll_begin_drag(self, handler: Handler) -> View {
        self
    }

    /// The user lifted the finger after dragging.
    pub fn on_scroll_end_drag(self, handler: Handler) -> View {
        self
    }

    /// The scroll view keeps moving after the finger is lifted.
    pub fn on_momentum_scroll_begin(self, handler: Handler) -> View {
        self
    }

    /// The scroll view came to rest after momentum.
    pub fn on_momentum_scroll_end(self, handler: Handler) -> View {
        self
    }

    /// The size of the scrolled content changed.
    pub fn on_content_size_change(self, handler: Handler) -> View {
        self
    }

    /// A `scroll(..)` stops on multiples of `points`.
    pub fn snap_to_interval(self, points: f64) -> View {
        self
    }

    /// A `scroll(..)` stops on these offsets (literal numbers).
    pub fn snap_to_offsets(self, offsets: &[f64]) -> View {
        self
    }

    /// Where `snap_to_interval` points sit (default `Start`).
    pub fn snap_to_alignment(self, align: SnapAlign) -> View {
        self
    }

    /// For `snap_to_offsets` (default `true`): `false` scrolls freely before the first offset.
    pub fn snap_to_start(self, value: bool) -> View {
        self
    }

    /// For `snap_to_offsets` (default `true`): `false` scrolls freely after the last offset.
    pub fn snap_to_end(self, value: bool) -> View {
        self
    }

    /// A fling stops at the next snap point, never further.
    pub fn disable_interval_momentum(self) -> View {
        self
    }

    /// How quickly the scroll view stops after a fling.
    pub fn deceleration_rate(self, rate: Deceleration) -> View {
        self
    }

    /// Pull to refresh on a vertical `scroll(..)`.
    pub fn on_refresh(self, handler: Handler) -> View {
        self
    }

    /// Whether the refresh indicator shows (a view-model field, visual state
    /// or `ui.busy()`). Also shows it without a pull.
    pub fn refreshing(self, value: bool) -> View {
        self
    }

    /// The refresh indicator's color.
    pub fn refresh_tint(self, color: Color) -> View {
        self
    }

    /// Text under the refresh indicator (iOS; Android has none).
    pub fn refresh_title(self, title: impl Into<Str>) -> View {
        self
    }

    /// Whether pull to refresh is available.
    pub fn refresh_enabled(self, value: bool) -> View {
        self
    }

    /// Attaches a [`ScrollRef`] to a `scroll(..)`.
    pub fn scroll_ref(self, r: &ScrollRef) -> View {
        self
    }

    /// Initial offset of a `scroll(..)` in points (= dp).
    pub fn content_offset(self, x: f64, y: f64) -> View {
        self
    }

    /// Space around the content of a `scroll(..)`,
    /// inside the scroll range. At rest at the start the offset is `-top` (`-left`); offset 0 is the
    /// content start. Points (= dp), not negative.
    pub fn content_inset(self, top: f64, left: f64, bottom: f64, right: f64) -> View {
        self
    }

    /// Moves the scroll indicators in from
    /// the edges of a `scroll(..)`.
    pub fn scroll_indicator_insets(self, top: f64, left: f64, bottom: f64, right: f64) -> View {
        self
    }

    /// `false` turns off the edge effect (iOS bounce,
    /// Android stretch/glow). Literal `true`/`false`.
    pub fn bounces(self, value: bool) -> View {
        self
    }

    /// Whether the edge effect (along the scroll axis) also shows when the content fits.
    /// Unset: the platform's default. Literal `true`/`false`.
    pub fn always_bounce(self, value: bool) -> View {
        self
    }

    /// Content smaller than the `scroll(..)` is centred along the scroll axis.
    pub fn center_content(self) -> View {
        self
    }
}
