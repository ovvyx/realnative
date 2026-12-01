//! Colors: light value, then `.dark(..)` for the dark appearance.
use realnative::prelude::*;

// Roles: built-in buttons, fields and navigation chrome follow them.
pub const PRIMARY: Color = rgb(0x1F2937).dark(0xF5F5F4);
pub const ON_PRIMARY: Color = rgb(0xFFFFFF).dark(0x111111);
pub const PAGE: Color = rgb(0xF7F5F2).dark(0x0F0F10);

// The app's own colors.
pub const SURFACE: Color = rgb(0xFFFFFF).dark(0x1C1C1E);
pub const INK: Color = rgb(0x1C1917).dark(0xF5F5F4);
pub const MUTED: Color = rgb(0x78716C).dark(0xA8A29E);
pub const CHIP: Color = rgb(0xEDE9E3).dark(0x2A2A2D);
pub const SALE: Color = rgb(0xE11D48).dark(0xFB7185);
pub const STAR: Color = rgb(0x2F7F70).dark(0x6FCFBC);
pub const HEART: Color = rgb(0xE11D48).dark(0xFB7185);
pub const BANNER_FROM: Color = rgb(0x4B55C2).dark(0x434BA8);
pub const BANNER_TO: Color = rgb(0x3A9F8C).dark(0x2F7F70);
pub const WHITE: Color = rgb(0xFFFFFF);
pub const SHADOW: Color = rgb(0x1C1917).dark(0x000000);
