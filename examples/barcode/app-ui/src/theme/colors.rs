//! Colors: light value, then `.dark(..)` for the dark appearance.
use realnative::prelude::*;

// Roles: built-in buttons, fields and navigation chrome follow them.
pub const PRIMARY: Color = rgb(0x0F766E).dark(0x2DD4BF);
pub const ON_PRIMARY: Color = rgb(0xFFFFFF).dark(0x042F2E);

// The app's own colors.
/// The card that shows a code, over the camera.
pub const CARD: Color = rgb(0xFFFFFF).dark(0x1F2937);
pub const CARD_TEXT: Color = rgb(0x111827).dark(0xF9FAFB);
pub const MUTED: Color = rgb(0x6B7280).dark(0x9CA3AF);
/// Text and controls over the camera picture.
pub const OVER_CAMERA: Color = rgb(0xFFFFFF);
pub const SCRIM: Color = rgb(0x000000);
pub const PILL: Color = rgba(0x000000, 0.55);
pub const ROW_BACKGROUND: Color = rgb(0xF3F4F6).dark(0x1F2937);
