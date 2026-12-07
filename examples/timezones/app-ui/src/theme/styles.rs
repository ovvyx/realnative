//! Reusable styles: a modifier chain applied with `.apply(theme::name)`.
use super::*;
use realnative::prelude::*;

/// A quiet block: a city, a group of formats.
#[rn::style]
pub fn panel(v: View) -> View {
    v.padding(SPACE_M).background(PANEL).corner_radius(RADIUS)
}
