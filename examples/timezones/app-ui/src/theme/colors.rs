//! Colors: light value, then `.dark(..)` for the dark appearance.
use realnative::prelude::*;

// Roles: built-in buttons, fields and navigation chrome follow them.
pub const PRIMARY: Color = rgb(0x7C3AED).dark(0xA78BFA);
pub const ON_PRIMARY: Color = rgb(0xFFFFFF).dark(0x1E1B4B);

// The app's own colors.
pub const PANEL: Color = rgb(0xF5F3FF).dark(0x2E1065);
pub const MUTED: Color = rgb(0x4B5563).dark(0x9CA3AF);
