//! Whole-glyph effects on the CPU, after the Pixi filters FontsCraft runs (pixi-filters 6): Bevel,
//! Glow and Drop Shadow, in that order. Each glyph image reserves room for them ([`margins`]), so
//! running them per glyph gives what one pass over a page would. Shapes match the filters; exact
//! pixels do not (FontsCraft's own output varies with the GPU).

use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, PremultipliedColorU8, Transform};

use crate::color::Rgba;
use crate::image::{Plane, colorize};
use crate::raster::Margins;
use crate::settings::{Bevel, DropShadow, Effects, Glow};

/// Pixels an effect can reach past the outline, per side (FontsCraft's `effectMargins`).
pub fn margins(effects: &Effects) -> Margins {
    let Effects { bevel, glow, shadow } = effects;
    let around = (if glow.enabled { f64::from(glow.distance) } else { 0.0 }) + if bevel.enabled { 1.0 } else { 0.0 };
    let cast = |offset: f64| if shadow.enabled { offset.max(0.0) + shadow.blur * 2.0 + 2.0 } else { 0.0 };
    let side = |value: f64| value.ceil().max(0.0) as u32;
    Margins {
        left: side(around + cast(-shadow.x)),
        right: side(around + cast(shadow.x)),
        top: side(around + cast(-shadow.y)),
        bottom: side(around + cast(shadow.y)),
    }
}

pub fn apply(image: &Pixmap, effects: &Effects) -> Pixmap {
    let mut image = image.clone();
    if effects.bevel.enabled {
        bevel(&mut image, &effects.bevel);
    }
    if effects.glow.enabled {
        glow(&mut image, &effects.glow);
    }
    if effects.shadow.enabled
        && let Some(shadowed) = drop_shadow(&image, &effects.shadow)
    {
        image = shadowed;
    }
    image
}

fn store(pixel: &mut PremultipliedColorU8, rgb: [f32; 3], alpha: f32) {
    let a = alpha.clamp(0.0, 1.0);
    let channel = |value: f32| (value.clamp(0.0, 1.0) * a * 255.0 + 0.5) as u8;
    if let Some(color) = PremultipliedColorU8::from_rgba(channel(rgb[0]), channel(rgb[1]), channel(rgb[2]), (a * 255.0 + 0.5) as u8) {
        *pixel = color;
    }
}

fn straight(pixel: PremultipliedColorU8) -> ([f32; 3], f32) {
    let color = pixel.demultiply();
    let channel = |value: u8| f32::from(value) / 255.0;
    ([channel(color.red()), channel(color.green()), channel(color.blue())], channel(color.alpha()))
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Light on the edges facing `angle`, shade on the far ones: each pixel's alpha against the alpha
/// `thickness` pixels towards and away from the light.
fn bevel(image: &mut Pixmap, bevel: &Bevel) {
    let plane = Plane::alpha_of(image);
    let radians = bevel.angle.to_radians();
    let (tx, ty) = ((bevel.thickness * radians.cos()) as f32, (bevel.thickness * radians.sin()) as f32);
    let light = Rgba::parse(&bevel.light_color).unwrap_or(Rgba::TRANSPARENT);
    let shade = Rgba::parse(&bevel.shadow_color).unwrap_or(Rgba::TRANSPARENT);
    let width = plane.width;
    for (index, pixel) in image.pixels_mut().iter_mut().enumerate() {
        if pixel.alpha() == 0 {
            continue;
        }
        let (x, y) = ((index % width) as f32 + 0.5, (index / width) as f32 + 0.5);
        let (mut rgb, alpha) = straight(*pixel);
        let lit = plane.sample(x - tx, y - ty);
        let shaded = plane.sample(x + tx, y + ty);
        rgb = mix(rgb, [light.r, light.g, light.b], ((alpha - lit) * bevel.light_alpha as f32).clamp(0.0, 1.0));
        rgb = mix(rgb, [shade.r, shade.g, shade.b], ((alpha - shaded) * bevel.shadow_alpha as f32).clamp(0.0, 1.0));
        store(pixel, rgb, alpha);
    }
}

/// An outer glow: alpha gathered along rays out to `distance`, nearer samples weighing more.
fn glow(image: &mut Pixmap, glow: &Glow) {
    const QUALITY: f64 = 0.2;
    let plane = Plane::alpha_of(image);
    let distance = glow.distance.max(1);
    let step = (1.0 / QUALITY / f64::from(distance)).min(std::f64::consts::TAU);
    let directions: Vec<(f32, f32)> = (0..)
        .map(|i| f64::from(i) * step)
        .take_while(|angle| *angle < std::f64::consts::TAU)
        .map(|angle| (angle.cos() as f32, angle.sin() as f32))
        .collect();
    let weights: f32 = (0..distance).map(|d| (distance - d) as f32).sum();
    let max_total = weights * directions.len() as f32;
    let color = Rgba::parse(&glow.color).unwrap_or(Rgba::TRANSPARENT);
    let width = plane.width;
    for (index, pixel) in image.pixels_mut().iter_mut().enumerate() {
        let (x, y) = ((index % width) as f32 + 0.5, (index / width) as f32 + 0.5);
        let own = f32::from(pixel.alpha()) / 255.0;
        if own >= 1.0 {
            continue;
        }
        let mut total = 0.0;
        for &(dx, dy) in &directions {
            for d in 0..distance {
                let reach = (d + 1) as f32;
                total += (distance - d) as f32 * plane.sample(x + dx * reach, y + dy * reach);
            }
        }
        let strength = (total / max_total * glow.strength as f32 * (1.0 - own) * glow.alpha as f32).min(1.0 - own);
        if strength <= 0.0 {
            continue;
        }
        let (rgb, alpha) = straight(*pixel);
        let premultiplied = [0, 1, 2].map(|i| rgb[i] * alpha + [color.r, color.g, color.b][i] * strength);
        let out_alpha = alpha + strength;
        store(pixel, premultiplied.map(|value| value / out_alpha), out_alpha);
    }
}

/// The image's alpha in the shadow colour, moved, softened by Kawase passes the way pixi-filters'
/// `KawaseBlurFilter` (quality 4) does, then the image over it.
fn drop_shadow(image: &Pixmap, shadow: &DropShadow) -> Option<Pixmap> {
    const PASSES: u32 = 4;
    let mut plane = Plane::alpha_of(image);
    let blur = shadow.blur.max(0.0) as f32;
    let kernels: Vec<f32> = if blur > 0.0 { (0..PASSES).map(|i| blur - blur / PASSES as f32 * i as f32).collect() } else { vec![0.0] };
    for kernel in kernels {
        let offset = kernel + 0.5;
        let source = plane.clone();
        for y in 0..plane.height {
            for x in 0..plane.width {
                let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
                let sum = source.sample(cx - offset, cy - offset)
                    + source.sample(cx + offset, cy - offset)
                    + source.sample(cx - offset, cy + offset)
                    + source.sample(cx + offset, cy + offset);
                if let Some(value) = plane.values.get_mut(y * plane.width + x) {
                    *value = sum * 0.25;
                }
            }
        }
    }
    let color = Rgba::parse(&shadow.color)?.with_alpha(shadow.alpha as f32);
    let cast = colorize(&plane, color)?;
    let mut out = Pixmap::new(image.width(), image.height())?;
    let paint = PixmapPaint { quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
    out.draw_pixmap(0, 0, cast.as_ref(), &paint, Transform::from_translate(shadow.x as f32, shadow.y as f32), None);
    out.draw_pixmap(0, 0, image.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    Some(out)
}
