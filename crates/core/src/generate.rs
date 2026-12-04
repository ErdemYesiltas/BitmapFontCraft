//! Settings and fonts in, a finished bitmap font out: draw every glyph, run the effects, pack,
//! fill the pages, extrude, kern (FontsCraft's `generate.ts`).

use std::collections::{BTreeMap, HashMap};

use tiny_skia::{Pixmap, PixmapPaint, Transform};

use crate::bmfont::{BitmapChar, BitmapFontData, Common, Info, Kerning, PageFile};
use crate::charset::{CurrencyReport, currency_report, resolve_charset};
use crate::effects;
use crate::font::{Font, Glyphs};
use crate::image::Page;
use crate::js_round;
use crate::kerning::{KERNING_LIMIT, kerning_pairs};
use crate::pack::{PackError, pack};
use crate::raster::{GlyphImage, line_metrics, rasterize_glyph};
use crate::settings::{BitmapSettings, Override, Recipe, scale_effects, scale_layers, scale_recipe};

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum GenerateError {
    #[error("no drawable characters")]
    Empty,
    #[error("a glyph is larger than a page")]
    GlyphTooLarge,
    #[error("the glyphs do not fit on one page")]
    AtlasFull,
    #[error("the font cannot be read")]
    Unreadable,
}

#[derive(Debug, Clone)]
pub struct Generated {
    pub data: BitmapFontData,
    pub pages: Vec<Page>,
    /// Characters asked for that their typeface does not have.
    pub missing: Vec<u32>,
    /// Kerning was on but the character count was over [`KERNING_LIMIT`].
    pub kerning_skipped: bool,
    pub currencies: Option<CurrencyReport>,
    /// Share of the atlas area covered by glyph images, 0–1.
    pub fill: f64,
}

pub fn page_file(name: &str, page: usize, pages: usize) -> String {
    if pages == 1 { format!("{name}.png") } else { format!("{name}_{page}.png") }
}

/// Repeats each glyph image's edge pixels `size` px outward, so filtering never samples a neighbour.
fn extrude(page: &mut Pixmap, chars: &[&BitmapChar], size: u32) {
    if size == 0 {
        return;
    }
    let width = page.width() as i64;
    let height = page.height() as i64;
    let pixels = page.pixels_mut();
    let mut copy = |from: (i64, i64), to: (i64, i64)| {
        if to.0 < 0 || to.1 < 0 || to.0 >= width || to.1 >= height || from.0 < 0 || from.1 < 0 || from.0 >= width || from.1 >= height {
            return;
        }
        if let Some(pixel) = pixels.get((from.1 * width + from.0) as usize).copied()
            && let Some(slot) = pixels.get_mut((to.1 * width + to.0) as usize)
        {
            *slot = pixel;
        }
    };
    let e = i64::from(size);
    for c in chars {
        let (x, y, w, h) = (i64::from(c.x), i64::from(c.y), i64::from(c.width), i64::from(c.height));
        if w == 0 || h == 0 {
            continue;
        }
        for d in 1..=e {
            for column in x..x + w {
                copy((column, y), (column, y - d));
                copy((column, y + h - 1), (column, y + h - 1 + d));
            }
        }
        for d in 1..=e {
            for row in y - e..y + h + e {
                copy((x, row), (x - d, row));
                copy((x + w - 1, row), (x + w - 1 + d, row));
            }
        }
    }
}

/// Generates the bitmap font. `fonts` holds the typefaces character styles name by font key; a
/// style whose typeface is missing draws with `main`.
pub fn generate(main: &Font, settings: &BitmapSettings, fonts: &HashMap<String, Font>) -> Result<Generated, GenerateError> {
    let bake = &settings.bake;
    let recipe = scale_recipe(&settings.recipe, bake.scale);
    let effects = scale_effects(&settings.effects, bake.scale);
    let margin = effects::margins(&effects);

    // A character style's characters join the charset; the last style naming a character wins.
    let mut style_of: BTreeMap<u32, usize> = BTreeMap::new();
    for (index, style) in settings.overrides.iter().enumerate() {
        for c in style.chars.chars() {
            if u32::from(c) >= 0x20 {
                style_of.insert(u32::from(c), index);
            }
        }
    }
    let charset = resolve_charset(&settings.charset);
    let mut requested = charset.code_points.clone();
    requested.extend(style_of.keys());
    requested.sort_unstable();
    requested.dedup();

    let font_of = |code_point: u32| -> &Font {
        style_of.get(&code_point).and_then(|&index| settings.overrides[index].font.as_ref()).and_then(|key| fonts.get(key)).unwrap_or(main)
    };
    let mut readers: Vec<(&Font, Glyphs<'_>)> = Vec::new();
    for font in std::iter::once(main).chain(fonts.values()) {
        if !readers.iter().any(|(known, _)| std::ptr::eq(*known, font)) {
            readers.push((font, font.glyphs().ok_or(GenerateError::Unreadable)?));
        }
    }
    let glyphs_of = |font: &Font| readers.iter().find(|(known, _)| std::ptr::eq(*known, font)).map(|(_, glyphs)| glyphs);
    // A space is always drawable, even when the font maps it to .notdef.
    let drawable = |code_point: u32| code_point == 0x20 || glyphs_of(font_of(code_point)).is_some_and(|glyphs| glyphs.has(code_point));
    let (code_points, missing): (Vec<u32>, Vec<u32>) = requested.iter().partition(|&&code_point| drawable(code_point));
    if !code_points.iter().any(|&code_point| code_point != 0x20) {
        return Err(GenerateError::Empty);
    }

    let base = line_metrics(main, &recipe).base;
    let styled: Vec<Recipe> = settings
        .overrides
        .iter()
        .map(|style: &Override| {
            let mut own = recipe.clone();
            own.font.size *= style.scale;
            if let Some(layers) = &style.layers {
                own.layers = scale_layers(layers, bake.scale);
            }
            own
        })
        .collect();
    let mut images: Vec<GlyphImage> = Vec::with_capacity(code_points.len());
    for &code_point in &code_points {
        let style = style_of.get(&code_point).copied();
        let face = font_of(code_point);
        let glyphs = glyphs_of(face).ok_or(GenerateError::Unreadable)?;
        let own = style.and_then(|index| styled.get(index)).unwrap_or(&recipe);
        let mut image = rasterize_glyph(face, glyphs, code_point, own, bake.supersample, margin, base);
        if let Some(style) = style.and_then(|index| settings.overrides.get(index)) {
            image.xoffset += js_round(style.offset.x * bake.scale) as i32;
            image.yoffset += js_round(style.offset.y * bake.scale) as i32;
            image.xadvance += js_round(style.advance * bake.scale) as i32;
        }
        if effects.any()
            && let Some(pixmap) = &image.image
        {
            image.image = Some(effects::apply(pixmap, &effects));
        }
        images.push(image);
    }

    let e = bake.extrude;
    let drawn: Vec<usize> = (0..images.len()).filter(|&index| images[index].image.is_some()).collect();
    let sizes: Vec<(u32, u32)> = drawn.iter().map(|&index| (images[index].width + 2 * e, images[index].height + 2 * e)).collect();
    let packed = pack(&sizes, bake.max_size, bake.padding, bake.pot, bake.multi_page).map_err(|error| match error {
        PackError::TooLarge => GenerateError::GlyphTooLarge,
        PackError::Full => GenerateError::AtlasFull,
    })?;

    let mut place = vec![(0usize, 0u32, 0u32); images.len()];
    for (slot, &index) in drawn.iter().enumerate() {
        let (page, x, y) = packed.places[slot];
        place[index] = (page, x + e, y + e);
    }
    let chars: Vec<BitmapChar> = images
        .iter()
        .zip(&place)
        .map(|(image, &(page, x, y))| BitmapChar {
            id: image.code_point,
            x,
            y,
            width: image.width,
            height: image.height,
            xoffset: image.xoffset,
            yoffset: image.yoffset,
            xadvance: image.xadvance,
            page: page as u32,
        })
        .collect();

    let mut pages = Vec::with_capacity(packed.pages);
    for page in 0..packed.pages {
        let mut pixmap = Pixmap::new(packed.width, packed.height).ok_or(GenerateError::AtlasFull)?;
        for &index in &drawn {
            let (on, x, y) = place[index];
            if on == page
                && let Some(image) = &images[index].image
            {
                pixmap.draw_pixmap(x as i32, y as i32, image.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
            }
        }
        let on_page: Vec<&BitmapChar> = chars.iter().filter(|c| c.page as usize == page && c.width > 0).collect();
        extrude(&mut pixmap, &on_page, e);
        pages.push(Page::from_pixmap(&pixmap));
    }

    let metrics = line_metrics(main, &recipe);
    // Kerning comes from the main typeface, so only pairs it draws itself.
    let kernable: Vec<u32> = code_points.iter().copied().filter(|&code_point| std::ptr::eq(font_of(code_point), main)).collect();
    let kerning_skipped = bake.kerning && kernable.len() > KERNING_LIMIT;
    let kernings = if bake.kerning && !kerning_skipped {
        kerning_pairs(main, &kernable)
            .into_iter()
            .map(|(first, second, units)| (first, second, units * metrics.scale * recipe.font.scale_x))
            .filter(|(_, _, amount)| amount.abs() >= 0.5)
            .map(|(first, second, amount)| Kerning { first, second, amount: js_round(amount) as i32 })
            .collect()
    } else {
        Vec::new()
    };

    let used: f64 = images.iter().map(|image| f64::from(image.width) * f64::from(image.height)).sum();
    let face = [&main.family_name, &main.postscript_name, &settings.name].into_iter().find(|name| !name.is_empty()).cloned().unwrap_or_default();
    let padding = bake.padding as i32;
    let page_count = packed.pages;
    Ok(Generated {
        data: BitmapFontData {
            info: Info { face, size: js_round(recipe.font.size) as i32, bold: false, italic: false, padding: [0; 4], spacing: [padding, padding] },
            common: Common { line_height: metrics.line_height, base: metrics.base, scale_w: packed.width, scale_h: packed.height },
            pages: (0..page_count).map(|id| PageFile { id: id as u32, file: page_file(&settings.name, id, page_count) }).collect(),
            chars,
            kernings,
        },
        pages,
        missing,
        kerning_skipped,
        currencies: (!charset.currencies.is_empty()).then(|| currency_report(&charset.currencies, drawable)),
        fill: used / (f64::from(packed.width) * f64::from(packed.height) * page_count as f64),
    })
}
