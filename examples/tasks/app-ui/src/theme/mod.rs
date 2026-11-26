//! The look of the tasks example in one place (ADR-0014): one file per kind of value. Screens refer
//! to these names (`theme::PRIMARY`, `.apply(theme::card)`) instead of literal values.
mod colors;
mod fonts;
mod metrics;
mod motion;
mod styles;

pub use colors::*;
pub use fonts::*;
pub use metrics::*;
pub use motion::*;
pub use styles::*;
