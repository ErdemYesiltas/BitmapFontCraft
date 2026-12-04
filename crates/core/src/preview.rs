//! A line of sample text set with the finished bitmap font, the way an engine draws it: each
//! character's atlas cell at its offset, advanced by `xadvance` plus the pair's kerning.

use std::collections::HashMap;

use crate::bmfont::BitmapChar;
use crate::generate::Generated;
use crate::image::Page;

/// Draws `text` (lines split at `\n`) with `generated`'s glyphs; characters the font lacks are
/// skipped. Returns `None` when nothing would be drawn.
pub fn render_text(generated: &Generated, text: &str) -> Option<Page> {
    let data = &generated.data;
    let chars: HashMap<u32, &BitmapChar> = data.chars.iter().map(|c| (c.id, c)).collect();
    let kerning: HashMap<(u32, u32), i32> = data.kernings.iter().map(|k| ((k.first, k.second), k.amount)).collect();

    let mut placed: Vec<(&BitmapChar, i64, i64)> = Vec::new();
    let (mut left, mut top, mut right, mut bottom) = (0i64, 0i64, 0i64, 0i64);
    for (line, row) in text.split('\n').enumerate() {
        let y = line as i64 * i64::from(data.common.line_height);
        let mut x = 0i64;
        let mut previous = None;
        for c in row.chars().map(u32::from) {
            let Some(&glyph) = chars.get(&c) else { continue };
            if let Some(before) = previous {
                x += i64::from(kerning.get(&(before, c)).copied().unwrap_or(0));
            }
            let (gx, gy) = (x + i64::from(glyph.xoffset), y + i64::from(glyph.yoffset));
            if glyph.width > 0 && glyph.height > 0 {
                if placed.is_empty() {
                    (left, top, right, bottom) = (gx, gy, gx, gy);
                }
                left = left.min(gx);
                top = top.min(gy);
                right = right.max(gx + i64::from(glyph.width));
                bottom = bottom.max(gy + i64::from(glyph.height));
                placed.push((glyph, gx, gy));
            }
            x += i64::from(glyph.xadvance);
            previous = Some(c);
        }
    }
    if placed.is_empty() {
        return None;
    }
    let (width, height) = ((right - left) as u32, (bottom - top) as u32);
    let mut out = Page { width, height, rgba: vec![0; width as usize * height as usize * 4] };
    for (glyph, gx, gy) in placed {
        let Some(page) = generated.pages.get(glyph.page as usize) else { continue };
        for row in 0..glyph.height {
            for column in 0..glyph.width {
                let source = page.pixel(glyph.x + column, glyph.y + row);
                let (tx, ty) = ((gx - left) as usize + column as usize, (gy - top) as usize + row as usize);
                let at = (ty * width as usize + tx) * 4;
                if let Some(target) = out.rgba.get_mut(at..at + 4) {
                    over(target, source);
                }
            }
        }
    }
    Some(out)
}

/// Source-over on straight RGBA8.
fn over(target: &mut [u8], source: [u8; 4]) {
    let sa = f32::from(source[3]) / 255.0;
    if sa <= 0.0 {
        return;
    }
    let da = f32::from(target[3]) / 255.0;
    let a = sa + da * (1.0 - sa);
    for channel in 0..3 {
        let mixed = (f32::from(source[channel]) * sa + f32::from(target[channel]) * da * (1.0 - sa)) / a;
        target[channel] = mixed.round().clamp(0.0, 255.0) as u8;
    }
    target[3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
}
