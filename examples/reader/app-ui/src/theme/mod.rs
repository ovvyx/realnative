//! The app's look in one place (ADR-0014): colors, sizes, type and reusable styles. Screens refer
//! to these names (`theme::PRIMARY`, `.apply(theme::panel)`) instead of literal values.
//!
//! Each file holds plain constants of one kind; `realnative check` validates them. Tokens and styles
//! used by a single screen can live next to that screen instead (any `app-ui` file); names are
//! unique across `app-ui`.
mod colors;
mod metrics;
mod styles;

pub use colors::*;
pub use metrics::*;
pub use styles::*;
