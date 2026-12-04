//! One glyph drawn with every visible layer, the way FontsCraft's `rasterize.ts` draws it on a
//! canvas: supersampled, bottom layer first, stroke under the fill (inside strokes clipped over it),
//! tinted, shadowed, composited with opacity and blend mode, then downsampled and cropped to its ink.

use tiny_skia::{
    BlendMode as SkBlend, FillRule, FilterQuality, GradientStop, LineCap, LineJoin, LinearGradient, Mask, Paint as SkPaint, Pixmap, PixmapPaint,
    Point, Shader, SpreadMode, Stroke as SkStroke, Transform,
};

use crate::color::Rgba;
use crate::font::{Font, Glyphs};
use crate::image::{Plane, colorize};
use crate::js_round;
use crate::settings::{BlendMode, GradientBox, Layer, Paint, Recipe, Shadow, StrokeAlign};

/// Transparent pixels kept around a glyph's ink, room for the effects.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Margins {
    pub left: u32,
    pub right: u32,
    pub top: u32,
    pub bottom: u32,
}

/// A drawn glyph. `image` is `None` for a glyph without ink (a space); offsets follow BMFont.
pub struct GlyphImage {
    pub code_point: u32,
    pub image: Option<Pixmap>,
    pub width: u32,
    pub height: u32,
    pub xoffset: i32,
    pub yoffset: i32,
    pub xadvance: i32,
}

pub struct LineMetrics {
    /// Font units to pixels.
    pub scale: f64,
    pub base: i32,
    pub line_height: i32,
}

/// Line metrics in output pixels for a recipe already multiplied by the bake scale.
pub fn line_metrics(font: &Font, recipe: &Recipe) -> LineMetrics {
    let style = &recipe.font;
    let scale = style.size / font.units_per_em;
    LineMetrics {
        scale,
        base: js_round(font.ascent * scale * style.scale_y) as i32,
        line_height: js_round((font.ascent - font.descent + font.line_gap) * scale * style.scale_y * style.line_spacing) as i32,
    }
}

/// How far a layer can draw past the outline, in pixels before scaleX/scaleY.
fn reach(layer: &Layer) -> f64 {
    let stroke = match &layer.stroke {
        Some(stroke) if stroke.align == StrokeAlign::Outside => stroke.width,
        Some(stroke) if stroke.align == StrokeAlign::Center => stroke.width / 2.0,
        _ => 0.0,
    };
    let offset = layer.offset.x.abs().max(layer.offset.y.abs());
    let shadow = layer.shadow.as_ref().map_or(0.0, |shadow| shadow.distance + 1.5 * shadow.blur);
    stroke + offset + shadow
}

pub fn blend_of(mode: BlendMode) -> SkBlend {
    match mode {
        BlendMode::Normal => SkBlend::SourceOver,
        BlendMode::Add => SkBlend::Plus,
        BlendMode::Multiply => SkBlend::Multiply,
        BlendMode::Screen => SkBlend::Screen,
        BlendMode::Overlay => SkBlend::Overlay,
        BlendMode::Darken => SkBlend::Darken,
        BlendMode::Lighten => SkBlend::Lighten,
        BlendMode::ColorDodge => SkBlend::ColorDodge,
        BlendMode::ColorBurn => SkBlend::ColorBurn,
        BlendMode::HardLight => SkBlend::HardLight,
        BlendMode::SoftLight => SkBlend::SoftLight,
        BlendMode::Difference => SkBlend::Difference,
    }
}

struct GradientArea {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

/// A paint as a shader in font units (y up). A gradient runs through the centre of its box,
/// `angle` 90 from top to bottom, reaching the box's edges along that direction.
fn shader_of(paint: &Paint, area: &GradientArea) -> Option<Shader<'static>> {
    match paint {
        Paint::Color(color) => Some(Shader::SolidColor(Rgba::parse(color)?.to_skia())),
        Paint::Gradient(gradient) => {
            let radians = gradient.angle.to_radians();
            let (cx, cy) = ((area.x0 + area.x1) / 2.0, (area.y0 + area.y1) / 2.0);
            let hx = radians.cos() * (area.x1 - area.x0) / 2.0;
            let hy = radians.sin() * (area.y1 - area.y0) / 2.0;
            let mut stops = gradient.stops.clone();
            stops.sort_by(|a, b| a.0.total_cmp(&b.0));
            let stops = stops
                .iter()
                .map(|(offset, color)| GradientStop::new(*offset as f32, Rgba::parse(color).unwrap_or(Rgba::TRANSPARENT).to_skia()))
                .collect();
            // Screen y grows downwards, font units upwards.
            let start = Point::from_xy((cx - hx) as f32, (cy + hy) as f32);
            let end = Point::from_xy((cx + hx) as f32, (cy - hy) as f32);
            LinearGradient::new(start, end, stops, SpreadMode::Pad, Transform::identity())
        }
    }
}

fn paint_of(shader: Shader<'static>) -> SkPaint<'static> {
    SkPaint { shader, anti_alias: true, ..SkPaint::default() }
}

/// The canvas shadow of an image: its alpha in the shadow colour, blurred (sigma = blur / 2) and moved.
fn shadow_of(sheet: &Pixmap, shadow: &Shadow, dx: f32, dy: f32, blur: f32) -> Option<Pixmap> {
    let color = Rgba::parse(&shadow.color)?.with_alpha(shadow.alpha as f32);
    let mut plane = Plane::alpha_of(sheet);
    plane.gaussian_blur(blur / 2.0);
    let mut moved = plane.clone();
    for y in 0..plane.height {
        for x in 0..plane.width {
            if let Some(value) = moved.values.get_mut(y * plane.width + x) {
                *value = plane.sample(x as f32 + 0.5 - dx, y as f32 + 0.5 - dy);
            }
        }
    }
    colorize(&moved, color)
}

/// Averages `factor`×`factor` blocks of premultiplied pixels.
fn downsample(source: &Pixmap, factor: u32, width: u32, height: u32) -> Option<Pixmap> {
    if factor == 1 {
        return Some(source.clone());
    }
    let mut small = Pixmap::new(width, height)?;
    let pixels = source.pixels();
    let stride = source.width() as usize;
    let count = factor * factor;
    for y in 0..height {
        for x in 0..width {
            let mut sum = [0u32; 4];
            for sy in 0..factor {
                for sx in 0..factor {
                    let at = (y * factor + sy) as usize * stride + (x * factor + sx) as usize;
                    if let Some(pixel) = pixels.get(at) {
                        sum[0] += u32::from(pixel.red());
                        sum[1] += u32::from(pixel.green());
                        sum[2] += u32::from(pixel.blue());
                        sum[3] += u32::from(pixel.alpha());
                    }
                }
            }
            let avg = sum.map(|value| ((value + count / 2) / count) as u8);
            if let (Some(pixel), Some(color)) =
                (small.pixels_mut().get_mut((y * width + x) as usize), tiny_skia::PremultipliedColorU8::from_rgba(avg[0], avg[1], avg[2], avg[3]))
            {
                *pixel = color;
            }
        }
    }
    Some(small)
}

/// The ink bounds (alpha > 1) of a pixmap: x, y, width, height.
fn ink_bounds(pixmap: &Pixmap) -> Option<(u32, u32, u32, u32)> {
    let (width, height) = (pixmap.width(), pixmap.height());
    let (mut x0, mut y0, mut x1, mut y1) = (width, height, 0, 0);
    let mut any = false;
    for (index, pixel) in pixmap.pixels().iter().enumerate() {
        if pixel.alpha() > 1 {
            let (x, y) = (index as u32 % width, index as u32 / width);
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
            any = true;
        }
    }
    any.then(|| (x0, y0, x1 - x0 + 1, y1 - y0 + 1))
}

/// Copies a rectangle of `source` into a new pixmap at (`dx`, `dy`) of the given size.
pub fn crop(source: &Pixmap, (x, y, width, height): (u32, u32, u32, u32), size: (u32, u32), (dx, dy): (u32, u32)) -> Option<Pixmap> {
    let mut out = Pixmap::new(size.0, size.1)?;
    let stride = source.width() as usize;
    for row in 0..height {
        for column in 0..width {
            let from = (y + row) as usize * stride + (x + column) as usize;
            let to = (dy + row) as usize * size.0 as usize + (dx + column) as usize;
            if let (Some(pixel), Some(slot)) = (source.pixels().get(from), out.pixels_mut().get_mut(to)) {
                *slot = *pixel;
            }
        }
    }
    Some(out)
}

/// Draws one glyph with every visible layer of the recipe, bottom first, at `supersample`× and then
/// downsampled, cropped to its ink and surrounded by `margin` transparent pixels.
/// `base` is the main typeface's baseline, so glyphs from another typeface sit on the same line.
pub fn rasterize_glyph(
    font: &Font,
    glyphs: &Glyphs<'_>,
    code_point: u32,
    recipe: &Recipe,
    supersample: u32,
    margin: Margins,
    base: i32,
) -> GlyphImage {
    let scale = recipe.font.size / font.units_per_em;
    let (sx, sy) = (recipe.font.scale_x, recipe.font.scale_y);
    let xadvance = js_round(glyphs.advance(code_point) * scale * sx + recipe.font.letter_spacing) as i32;
    let empty = GlyphImage { code_point, image: None, width: 0, height: 0, xoffset: 0, yoffset: 0, xadvance };
    let layers: Vec<&Layer> = recipe.layers.iter().filter(|layer| layer.visible).collect();
    let Some(outline) = glyphs.outline(code_point) else { return empty };
    let [min_x, min_y, max_x, max_y] = outline.bounds;
    if layers.is_empty() || max_x - min_x <= 0.0 || max_y - min_y <= 0.0 {
        return empty;
    }
    let pad = (layers.iter().map(|layer| reach(layer)).fold(0.0, f64::max) * sx.max(sy) + 2.0).ceil();
    let left = (min_x * scale * sx).floor() - pad;
    let right = (max_x * scale * sx).ceil() + pad;
    let top = (max_y * scale * sy).ceil() + pad;
    let bottom = (min_y * scale * sy).floor() - pad;
    let (width, height) = ((right - left) as u32, (top - bottom) as u32);
    let ss = supersample.max(1);
    let ssf = f64::from(ss);

    let area = match recipe.gradient_box {
        GradientBox::Line => GradientArea { x0: 0.0, x1: font.units_per_em, y0: font.descent, y1: font.ascent },
        GradientBox::Glyph => GradientArea { x0: min_x, x1: max_x, y0: min_y, y1: max_y },
    };
    let Some(mut stack) = Pixmap::new(width * ss, height * ss) else { return empty };
    for layer in layers {
        let Some(mut sheet) = Pixmap::new(width * ss, height * ss) else { continue };
        // Font units (y up) to supersampled pixels, moved by the layer's offset (y down).
        let transform = Transform::from_row(
            (ssf * scale * sx) as f32,
            0.0,
            0.0,
            (-ssf * scale * sy) as f32,
            ((-left + layer.offset.x * sx) * ssf) as f32,
            ((top + layer.offset.y * sy) * ssf) as f32,
        );
        let stroke_with =
            |width: f64| SkStroke { width: (width / scale) as f32, line_join: LineJoin::Round, line_cap: LineCap::Round, ..SkStroke::default() };
        let stroke = layer.stroke.as_ref().filter(|stroke| stroke.width > 0.0);
        if let Some(stroke) = stroke.filter(|stroke| stroke.align != StrokeAlign::Inside)
            && let Some(shader) = shader_of(&stroke.paint, &area)
        {
            let factor = if stroke.align == StrokeAlign::Outside { 2.0 } else { 1.0 };
            sheet.stroke_path(&outline.path, &paint_of(shader), &stroke_with(factor * stroke.width), transform, None);
        }
        if let Some(shader) = layer.fill.as_ref().and_then(|fill| shader_of(fill, &area)) {
            sheet.fill_path(&outline.path, &paint_of(shader), FillRule::Winding, transform, None);
        }
        if let Some(stroke) = stroke.filter(|stroke| stroke.align == StrokeAlign::Inside)
            && let Some(shader) = shader_of(&stroke.paint, &area)
            && let Some(mut clip) = Mask::new(sheet.width(), sheet.height())
        {
            clip.fill_path(&outline.path, FillRule::Winding, true, transform);
            sheet.stroke_path(&outline.path, &paint_of(shader), &stroke_with(2.0 * stroke.width), transform, Some(&clip));
        }
        if let Some(tint) = layer.tint.as_deref().and_then(Rgba::parse) {
            // Each pixel's colour times the tint, its alpha kept, so soft edges take the tint too.
            for pixel in sheet.pixels_mut() {
                let channel = |value: u8, by: f32| (f32::from(value) * by + 0.5) as u8;
                if let Some(tinted) = tiny_skia::PremultipliedColorU8::from_rgba(
                    channel(pixel.red(), tint.r),
                    channel(pixel.green(), tint.g),
                    channel(pixel.blue(), tint.b),
                    pixel.alpha(),
                ) {
                    *pixel = tinted;
                }
            }
        }
        let paint = PixmapPaint { opacity: layer.opacity as f32, blend_mode: blend_of(layer.blend), quality: FilterQuality::Nearest };
        if let Some(shadow) = &layer.shadow {
            let radians = shadow.angle.to_radians();
            let dx = (radians.cos() * shadow.distance * sx * ssf) as f32;
            let dy = (radians.sin() * shadow.distance * sy * ssf) as f32;
            if let Some(cast) = shadow_of(&sheet, shadow, dx, dy, (shadow.blur * ssf) as f32) {
                stack.draw_pixmap(0, 0, cast.as_ref(), &paint, Transform::identity(), None);
            }
        }
        stack.draw_pixmap(0, 0, sheet.as_ref(), &paint, Transform::identity(), None);
    }

    let Some(small) = downsample(&stack, ss, width, height) else { return empty };
    let Some(ink) = ink_bounds(&small) else { return empty };
    let size = (ink.2 + margin.left + margin.right, ink.3 + margin.top + margin.bottom);
    let Some(image) = crop(&small, ink, size, (margin.left, margin.top)) else { return empty };
    GlyphImage {
        code_point,
        image: Some(image),
        width: size.0,
        height: size.1,
        xoffset: left as i32 + ink.0 as i32 - margin.left as i32,
        yoffset: base - top as i32 + ink.1 as i32 - margin.top as i32,
        xadvance,
    }
}
