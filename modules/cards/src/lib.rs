//! Cards the user swipes away or turns over: native views drawn by SwiftUI and Jetpack Compose
//! (`views/ios`, `views/android`), compiled with the app's generated UI. Add to `app-ui/Cargo.toml`
//! and `use cards::{swipe_card, flip_card};`.
use realnative::prelude::*;

/// A card the user swipes left or right, as the top card of a deck.
///
/// It follows the finger (tilting up to 15°, shrinking to 80 % across a full width) and shows
/// `left_stamp` / `right_stamp` over it while dragged to that side (fully at a tenth of its width).
/// Let go past a fifth of its width, or flung, it flies off that way: `on_release` runs at once (show
/// the next card underneath now), `on_left` / `on_right` when it is gone. Otherwise it springs back.
///
/// `left_label` / `right_label` name the two answers for VoiceOver and TalkBack: actions of the
/// `pressable` inside the card (the one a screen reader focuses; make the card's content one).
/// `hint`: a second after it appears the card sways right, back, left and back (600 ms each, a tenth
/// of its width) showing the stamps, so a new user sees how to answer; a touch stops it, and it is
/// skipped with Reduce Motion on iOS.
///
/// It takes the whole size offered; give it `.key(..)` of the card so each card is a new view.
#[rn::native_view]
pub fn swipe_card(
    content: View,
    left_stamp: View,
    right_stamp: View,
    left_label: Str,
    right_label: Str,
    on_left: Handler,
    on_right: Handler,
    on_release: Handler,
    hint: bool,
) -> View;

/// Two faces of one card, turned around the vertical axis to `back` while `flipped` (300 ms), and
/// back again. Only the face shown takes touches and is read by VoiceOver and TalkBack. Both faces
/// take the whole size offered.
#[rn::native_view]
pub fn flip_card(flipped: bool, front: View, back: View) -> View;
