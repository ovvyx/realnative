//! Colors: light value, then `.dark(..)` for the dark appearance.
use realnative::prelude::*;

// Roles: built-in buttons, fields and navigation chrome follow them.
pub const PRIMARY: Color = rgb(0x15803D).dark(0x4ADE80);
pub const ON_PRIMARY: Color = rgb(0xFFFFFF).dark(0x052E16);

// The app's own colors.
pub const NOTE_BACKGROUND: Color = rgb(0xF3F4F6).dark(0x1F2937);
pub const NOTE_TEXT: Color = rgb(0x374151).dark(0xD1D5DB);
pub const MUTED: Color = rgb(0x6B7280).dark(0x9CA3AF);
