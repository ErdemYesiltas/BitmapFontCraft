//! BitmapFontCraft's model: a font and its layered style in, a BMFont (pages + XML or text) out.
//!
//! ```text
//! font bytes ─▶ Font ─▶ rasterize (layers, supersampled) ─▶ effects ─▶ pack ─▶ pages + extrude ─▶ BMFont
//! ```
//!
//! Everything is pure and deterministic: no clock, no randomness, no file system.

pub mod bmfont;
pub mod charset;
pub mod color;
pub mod document;
pub mod effects;
pub mod export;
pub mod font;
pub mod generate;
pub mod image;
pub mod kerning;
pub mod pack;
pub mod preview;
pub mod raster;
pub mod settings;

/// `Math.round`: halves go up, also below zero, where Rust's `round` goes away from zero.
pub fn js_round(value: f64) -> f64 {
    (value + 0.5).floor()
}
