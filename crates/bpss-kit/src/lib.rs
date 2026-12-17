//! Suite toolkit (X3-14): the shared look and controls of every suite app, drawn with its own
//! software renderer on top of the platform layer.

pub mod backdrop;
pub mod chrome;
pub mod files;
pub mod fonts;
pub mod gfx;
pub mod icons;
pub mod ribbon;
pub mod text;
pub mod theme;
pub mod ui;

pub mod math;
pub use bpss_platform as platform;
pub use gfx::{sk, Color, Rect};
