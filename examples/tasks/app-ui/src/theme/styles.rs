//! Shared styles, applied with `.apply(theme::name)`.
use super::*;
use realnative::prelude::*;

/// A raised block: rows, panels.
#[rn::style]
pub fn card(v: View) -> View {
    v.padding(SPACE_L)
        .background(SURFACE)
        .corner_radius(RADIUS)
        .border(1.0, OUTLINE)
        .shadow(SHADOW, 0.08, 6.0, 0.0, 2.0)
}

/// Small gray text above a section.
#[rn::style]
pub fn label(v: View) -> View {
    v.font(LABEL).color(MUTED)
}
