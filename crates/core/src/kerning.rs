//! Kerning from shaping (GPOS or `kern`), per ordered pair, the way fontkit's `layout` gives it.

use harfrust::{ShapeOptions, ShaperData, UnicodeBuffer};

use crate::font::Font;

/// Above this many characters the pair count makes live regeneration too slow
/// (FontsCraft measured ~1.2 s for 319 characters); kerning is then skipped.
pub const KERNING_LIMIT: usize = 320;

/// Kerning in font units for every ordered pair of the given code points that has any.
pub fn kerning_pairs(font: &Font, code_points: &[u32]) -> Vec<(u32, u32, f64)> {
    let (Ok(face), Some(glyphs)) = (harfrust::FontRef::from_index(font.sfnt(), font.face), font.glyphs()) else { return Vec::new() };
    let data = ShaperData::new(&face);
    let shaper = data.shaper(&face).build();
    let mut pairs = Vec::new();
    let mut buffer = UnicodeBuffer::new();
    for &first in code_points {
        let advance = glyphs.advance(first);
        let Some(a) = char::from_u32(first) else { continue };
        for &second in code_points {
            let Some(b) = char::from_u32(second) else { continue };
            buffer.push_str(&format!("{a}{b}"));
            buffer.guess_segment_properties();
            let shaped = shaper.shape(buffer, ShapeOptions::new());
            let positions = shaped.glyph_positions();
            // A ligature collapses the pair into one glyph; bitmap fonts cannot express that. HarfBuzz
            // splits a legacy `kern` value between both glyphs, so the pair's kerning is where the
            // second glyph lands, not the first one's advance alone.
            let amount = match positions {
                [a, b] => f64::from(a.x_advance) - advance + f64::from(b.x_offset) - f64::from(a.x_offset),
                _ => 0.0,
            };
            if amount != 0.0 {
                pairs.push((first, second, amount));
            }
            buffer = shaped.clear();
        }
    }
    pairs
}
