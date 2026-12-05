//! Reusable styles: a modifier chain applied with `.apply(theme::name)`.
use super::*;
use realnative::prelude::*;

/// The card over the camera that shows a code.
#[rn::style]
pub fn code_card(v: View) -> View {
    v.padding(SPACE_L).background(CARD).corner_radius(CARD_RADIUS).shadow(SCRIM, 0.25, 12.0, 0.0, 4.0)
}

/// A line of text on a dark pill over the camera.
#[rn::style]
pub fn camera_pill(v: View) -> View {
    v.padding_h(SPACE_M).padding_v(SPACE_S).background(PILL).corner_radius(RADIUS)
}

/// A row of the history.
#[rn::style]
pub fn history_row(v: View) -> View {
    v.padding(SPACE_M).background(ROW_BACKGROUND).corner_radius(RADIUS)
}
