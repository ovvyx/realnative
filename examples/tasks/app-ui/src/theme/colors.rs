//! Colors: light value, then `.dark(..)`.
use realnative::prelude::*;

// Roles: built-in buttons, fields and navigation chrome follow them.
pub const PRIMARY: Color = rgb(0x4F46E5).dark(0x818CF8);
pub const ON_PRIMARY: Color = rgb(0xFFFFFF).dark(0x0B0F19);
pub const PAGE: Color = rgb(0xF9FAFB).dark(0x0B0F19);

// The app's own colors.
pub const SURFACE: Color = rgb(0xFFFFFF).dark(0x1F2937);
pub const MUTED: Color = rgb(0x4B5563).dark(0x9CA3AF);
pub const DANGER: Color = rgb(0xB91C1C).dark(0xF87171);
pub const ACCENT: Color = rgb(0x7C3AED).dark(0xA78BFA);
pub const OUTLINE: Color = rgb(0xE5E7EB).dark(0x374151);
pub const SHADOW: Color = rgb(0x111827).dark(0x000000);
