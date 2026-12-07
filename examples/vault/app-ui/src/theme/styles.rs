//! Reusable styles: a modifier chain applied with `.apply(theme::name)`.
use super::*;
use realnative::prelude::*;

/// A quiet block: the opened note, the last action's result.
#[rn::style]
pub fn panel(v: View) -> View {
    v.padding(SPACE_M).background(PANEL).corner_radius(RADIUS)
}
