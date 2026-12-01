//! Reusable styles: a modifier chain applied with `.apply(theme::name)`.
use super::*;
use realnative::prelude::*;

/// A raised block: product cards, cart lines.
#[rn::style]
pub fn card(v: View) -> View {
    v.background(SURFACE).corner_radius(RADIUS).shadow(SHADOW, 0.06, 10.0, 0.0, 3.0)
}

/// Secondary text.
#[rn::style]
pub fn muted(v: View) -> View {
    v.font(SMALL).color(MUTED)
}

/// A crossed-out old price.
#[rn::style]
pub fn old_price(v: View) -> View {
    v.font(SMALL).color(MUTED).strikethrough()
}
