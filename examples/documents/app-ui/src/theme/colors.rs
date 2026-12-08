//! Colors: light value, then `.dark(..)` for the dark appearance.
use realnative::prelude::*;

// Roles: built-in buttons, fields and navigation chrome follow them.
pub const PRIMARY: Color = rgb(0xB45309).dark(0xFBBF24);
pub const ON_PRIMARY: Color = rgb(0xFFFFFF).dark(0x1C1917);

// The app's own colors.
pub const PANEL: Color = rgb(0xFFFBEB).dark(0x3B2A12);
pub const MUTED: Color = rgb(0x57534E).dark(0xA8A29E);
