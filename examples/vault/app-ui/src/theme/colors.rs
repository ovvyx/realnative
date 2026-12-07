//! Colors: light value, then `.dark(..)` for the dark appearance.
use realnative::prelude::*;

// Roles: built-in buttons, fields and navigation chrome follow them.
pub const PRIMARY: Color = rgb(0x0F766E).dark(0x2DD4BF);
pub const ON_PRIMARY: Color = rgb(0xFFFFFF).dark(0x042F2E);

// The app's own colors.
pub const PANEL: Color = rgb(0xF0FDFA).dark(0x134E4A);
pub const MUTED: Color = rgb(0x4B5563).dark(0x9CA3AF);
