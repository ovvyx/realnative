//! Reusable styles: a modifier chain applied with `.apply(theme::name)`.
use super::*;
use realnative::prelude::*;

/// A quiet block of secondary text.
#[rn::style]
pub fn panel(v: View) -> View {
    v.padding(SPACE_M).background(NOTE_BACKGROUND).corner_radius(RADIUS)
}

/// A round icon button face.
#[rn::style]
pub fn round_icon(v: View) -> View {
    v.width(ICON_BUTTON).height(ICON_BUTTON).background(PRIMARY).corner_radius(ICON_BUTTON_RADIUS)
}
