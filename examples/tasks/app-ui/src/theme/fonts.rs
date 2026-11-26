//! Type: built-in text style roles and the app's own fonts.
use realnative::prelude::*;

// An app font family: `assets/fonts/NotoSerif-{Regular,Bold}.ttf` (OFL).
pub const TITLE: Font = font(26.0, 32.0).weight(Weight::Bold).family("NotoSerif");
pub const HEADLINE: Font = font(17.0, 24.0).weight(Weight::Bold).family("NotoSerif");
pub const LABEL: Font = font(13.0, 18.0).weight(Weight::Semibold);
