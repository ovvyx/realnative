//! Reusable styles: a modifier chain applied with `.apply(theme::name)`.
use super::*;
use realnative::prelude::*;

/// A place's card over the map.
#[rn::style]
pub fn card(v: View) -> View {
    v.padding(SPACE_L).background(CARD).corner_radius(CARD_RADIUS).shadow(SHADOW, 0.2, 12.0, 0.0, 4.0)
}

/// A message over the map.
#[rn::style]
pub fn pill(v: View) -> View {
    v.padding_h(SPACE_M).padding_v(SPACE_S).background(PILL).corner_radius(RADIUS)
}

/// A place in the list.
#[rn::style]
pub fn row(v: View) -> View {
    v.padding(SPACE_M).background(ROW_BACKGROUND).corner_radius(RADIUS)
}
