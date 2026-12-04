//! The bitmap font settings, field for field the `.bfcraft` JSON FontsCraft 0.2 writes
//! (`src/bitmap/settings.ts`): absent optional fields stay absent, nullable ones are written as `null`.

use serde::{Deserialize, Serialize};

use crate::color::Rgba;

pub const MAX_LAYERS: usize = 24;
pub const MAX_STOPS: usize = 16;
pub const MAX_OVERRIDES: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BlendMode {
    Normal,
    Add,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
}

impl BlendMode {
    pub const ALL: [Self; 12] = [
        Self::Normal,
        Self::Add,
        Self::Multiply,
        Self::Screen,
        Self::Overlay,
        Self::Darken,
        Self::Lighten,
        Self::ColorDodge,
        Self::ColorBurn,
        Self::HardLight,
        Self::SoftLight,
        Self::Difference,
    ];
}

/// A linear gradient: `angle` in degrees (90 = top to bottom, 0 = left to right), stops as `[offset, "#hex"]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gradient {
    pub angle: f64,
    pub stops: Vec<(f64, String)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Paint {
    Color(String),
    Gradient(Gradient),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StrokeAlign {
    Center,
    Outside,
    Inside,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stroke {
    pub width: f64,
    pub paint: Paint,
    pub align: StrokeAlign,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offset {
    pub x: f64,
    pub y: f64,
}

/// `angle` in degrees, 90 = straight down.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shadow {
    pub color: String,
    pub alpha: f64,
    pub angle: f64,
    pub distance: f64,
    pub blur: f64,
}

/// One layer of the lettering, drawn bottom first. Within a layer the stroke goes under the fill:
/// `center` shows half its width outside the outline, `outside` the whole width outside,
/// `inside` the whole width inside the outline, drawn over the fill.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub visible: bool,
    pub fill: Option<Paint>,
    pub stroke: Option<Stroke>,
    pub offset: Offset,
    pub shadow: Option<Shadow>,
    pub opacity: f64,
    pub blend: BlendMode,
    pub tint: Option<String>,
}

impl Default for Layer {
    fn default() -> Self {
        Self {
            name: None,
            visible: true,
            fill: Some(Paint::Color("#ffffff".into())),
            stroke: None,
            offset: Offset::default(),
            shadow: None,
            opacity: 1.0,
            blend: BlendMode::Normal,
            tint: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct FontStyle {
    pub size: f64,
    pub scale_x: f64,
    pub scale_y: f64,
    pub letter_spacing: f64,
    pub line_spacing: f64,
}

/// Gradients span the font's line box (the same band in every glyph) or each glyph's own box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GradientBox {
    Line,
    Glyph,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Recipe {
    pub font: FontStyle,
    pub layers: Vec<Layer>,
    pub gradient_box: GradientBox,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Preset {
    #[serde(rename = "ascii")]
    Ascii,
    #[serde(rename = "latin-1")]
    Latin1,
    #[serde(rename = "latin-ext-a")]
    LatinExtA,
    #[serde(rename = "turkish")]
    Turkish,
    #[serde(rename = "cyrillic")]
    Cyrillic,
    #[serde(rename = "greek")]
    Greek,
}

impl Preset {
    pub const ALL: [Self; 6] = [Self::Ascii, Self::Latin1, Self::LatinExtA, Self::Turkish, Self::Cyrillic, Self::Greek];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CurrencyMode {
    None,
    All,
    List,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CharsetSettings {
    pub presets: Vec<Preset>,
    pub ranges: String,
    pub chars: String,
    pub digits: bool,
    /// ` .,-+−()/` plus every locale's own digits, group and decimal signs.
    pub separators: bool,
    /// A–Z, so a currency can always fall back to its ISO code.
    pub iso_letters: bool,
    pub currencies: CurrencyMode,
    pub currency_list: String,
    pub locales: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Xml,
    Text,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Xml => "xml",
            Self::Text => "fnt",
        }
    }
}

pub const SUPERSAMPLES: [u32; 3] = [1, 2, 4];
pub const PAGE_SIZES: [u32; 5] = [256, 512, 1024, 2048, 4096];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Bake {
    /// Multiplies size, spacing, offsets, strokes, shadows and effects.
    pub scale: f64,
    pub supersample: u32,
    /// Pixels between packed glyphs, and around the page edge.
    pub padding: u32,
    /// Edge pixels repeated around each glyph, so filtering never samples a neighbour.
    pub extrude: u32,
    pub kerning: bool,
    pub max_size: u32,
    pub pot: bool,
    pub multi_page: bool,
    pub format: Format,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Bevel {
    pub enabled: bool,
    pub thickness: f64,
    pub angle: f64,
    pub light_color: String,
    pub light_alpha: f64,
    pub shadow_color: String,
    pub shadow_alpha: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Glow {
    pub enabled: bool,
    pub distance: u32,
    pub strength: f64,
    pub color: String,
    pub alpha: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DropShadow {
    pub enabled: bool,
    pub x: f64,
    pub y: f64,
    pub blur: f64,
    pub color: String,
    pub alpha: f64,
}

/// Whole-glyph effects, drawn after the layers: bevel, then glow, then the shadow both cast.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Effects {
    pub bevel: Bevel,
    pub glow: Glow,
    pub shadow: DropShadow,
}

impl Effects {
    pub fn any(&self) -> bool {
        self.bevel.enabled || self.glow.enabled || self.shadow.enabled
    }
}

/// A character style: its characters drawn with another typeface, their own layers, or adjusted.
/// When a character is in several, the last one wins. `font` is a font key, `None` for the main
/// typeface; `layers` `None` means the main layers. Size scale, offset and advance apply on top.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Override {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub chars: String,
    pub font: Option<String>,
    pub layers: Option<Vec<Layer>>,
    pub scale: f64,
    pub offset: Offset,
    pub advance: f64,
}

impl Override {
    /// The id is the caller's, so the model stays deterministic.
    pub fn new(id: impl Into<String>, chars: impl Into<String>) -> Self {
        Self { id: id.into(), name: None, chars: chars.into(), font: None, layers: None, scale: 1.0, offset: Offset::default(), advance: 0.0 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BitmapSettings {
    pub name: String,
    pub recipe: Recipe,
    pub overrides: Vec<Override>,
    pub charset: CharsetSettings,
    pub bake: Bake,
    pub effects: Effects,
}

/// The locales whose number and currency formatting the charset covers by default.
pub const STUDIO_LOCALES: [&str; 32] = [
    "bg", "cs", "da", "de", "el", "en", "es", "fi", "fr", "hr", "hu", "id", "it", "ja", "ko", "lt", "lv", "nl", "no", "pl", "pt", "pt-PT", "ro",
    "ru", "sk", "sl", "sv", "th", "tr", "uk", "vi", "zh",
];

impl Default for BitmapSettings {
    fn default() -> Self {
        Self {
            name: "font".into(),
            overrides: Vec::new(),
            recipe: Recipe {
                font: FontStyle { size: 64.0, scale_x: 1.0, scale_y: 1.0, letter_spacing: 0.0, line_spacing: 1.0 },
                layers: vec![Layer {
                    stroke: Some(Stroke { width: 6.0, paint: Paint::Color("#1a1a1a".into()), align: StrokeAlign::Center }),
                    ..Layer::default()
                }],
                gradient_box: GradientBox::Line,
            },
            charset: CharsetSettings {
                presets: vec![Preset::Ascii],
                ranges: String::new(),
                chars: String::new(),
                digits: true,
                separators: true,
                iso_letters: false,
                currencies: CurrencyMode::None,
                currency_list: "EUR, USD, GBP, TRY".into(),
                locales: STUDIO_LOCALES.join(", "),
            },
            bake: Bake {
                scale: 1.0,
                supersample: 2,
                padding: 2,
                extrude: 1,
                kerning: true,
                max_size: 2048,
                pot: true,
                multi_page: false,
                format: Format::Xml,
            },
            effects: Effects {
                bevel: Bevel {
                    enabled: false,
                    thickness: 2.0,
                    angle: 45.0,
                    light_color: "#ffffff".into(),
                    light_alpha: 0.7,
                    shadow_color: "#000000".into(),
                    shadow_alpha: 0.7,
                },
                glow: Glow { enabled: false, distance: 8, strength: 2.0, color: "#ffd166".into(), alpha: 1.0 },
                shadow: DropShadow { enabled: false, x: 0.0, y: 3.0, blur: 2.0, color: "#000000".into(), alpha: 0.5 },
            },
        }
    }
}

/// The first value outside FontsCraft's limits, as a JSON-like path (`recipe.layers[2].opacity`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid value at {0}")]
pub struct InvalidSetting(pub String);

struct Check(Option<String>);

impl Check {
    fn range(&mut self, value: f64, min: f64, max: f64, path: impl FnOnce() -> String) {
        self.ok(value.is_finite() && value >= min && value <= max, path);
    }

    fn color(&mut self, value: &str, path: impl FnOnce() -> String) {
        self.ok(Rgba::parse(value).is_some(), path);
    }

    fn ok(&mut self, ok: bool, path: impl FnOnce() -> String) {
        if !ok && self.0.is_none() {
            self.0 = Some(path());
        }
    }

    fn paint(&mut self, paint: &Paint, at: &str) {
        match paint {
            Paint::Color(color) => self.color(color, || at.into()),
            Paint::Gradient(gradient) => {
                self.range(gradient.angle, -360.0, 360.0, || format!("{at}.angle"));
                self.ok((1..=MAX_STOPS).contains(&gradient.stops.len()), || format!("{at}.stops"));
                for (index, (offset, color)) in gradient.stops.iter().enumerate() {
                    self.range(*offset, 0.0, 1.0, || format!("{at}.stops[{index}][0]"));
                    self.color(color, || format!("{at}.stops[{index}][1]"));
                }
            }
        }
    }

    fn layers(&mut self, layers: &[Layer], at: &str) {
        self.ok((1..=MAX_LAYERS).contains(&layers.len()), || at.into());
        for (index, layer) in layers.iter().enumerate() {
            let at = format!("{at}[{index}]");
            self.ok(layer.name.as_ref().is_none_or(|name| name.encode_utf16().count() <= 60), || format!("{at}.name"));
            if let Some(fill) = &layer.fill {
                self.paint(fill, &format!("{at}.fill"));
            }
            if let Some(stroke) = &layer.stroke {
                self.range(stroke.width, 0.0, 200.0, || format!("{at}.stroke.width"));
                self.paint(&stroke.paint, &format!("{at}.stroke.paint"));
            }
            self.range(layer.offset.x, -500.0, 500.0, || format!("{at}.offset.x"));
            self.range(layer.offset.y, -500.0, 500.0, || format!("{at}.offset.y"));
            if let Some(shadow) = &layer.shadow {
                self.color(&shadow.color, || format!("{at}.shadow.color"));
                self.range(shadow.alpha, 0.0, 1.0, || format!("{at}.shadow.alpha"));
                self.range(shadow.angle, -360.0, 360.0, || format!("{at}.shadow.angle"));
                self.range(shadow.distance, 0.0, 500.0, || format!("{at}.shadow.distance"));
                self.range(shadow.blur, 0.0, 500.0, || format!("{at}.shadow.blur"));
            }
            self.range(layer.opacity, 0.0, 1.0, || format!("{at}.opacity"));
            if let Some(tint) = &layer.tint {
                self.color(tint, || format!("{at}.tint"));
            }
        }
    }
}

impl BitmapSettings {
    /// Checks every limit FontsCraft's schema puts on a document, so a file this writes opens there.
    pub fn validate(&self) -> Result<(), InvalidSetting> {
        let mut check = Check(None);
        let len = self.name.encode_utf16().count();
        check.ok((1..=120).contains(&len), || "name".into());
        let font = &self.recipe.font;
        check.range(font.size, 1.0, 1000.0, || "recipe.font.size".into());
        check.range(font.scale_x, 0.1, 10.0, || "recipe.font.scaleX".into());
        check.range(font.scale_y, 0.1, 10.0, || "recipe.font.scaleY".into());
        check.range(font.letter_spacing, -200.0, 200.0, || "recipe.font.letterSpacing".into());
        check.range(font.line_spacing, 0.5, 3.0, || "recipe.font.lineSpacing".into());
        check.layers(&self.recipe.layers, "recipe.layers");
        check.ok(self.overrides.len() <= MAX_OVERRIDES, || "overrides".into());
        for (index, style) in self.overrides.iter().enumerate() {
            let at = format!("overrides[{index}]");
            check.ok((1..=64).contains(&style.id.encode_utf16().count()), || format!("{at}.id"));
            check.ok(style.name.as_ref().is_none_or(|name| name.encode_utf16().count() <= 60), || format!("{at}.name"));
            check.ok(style.chars.encode_utf16().count() <= 4000, || format!("{at}.chars"));
            check.ok(style.font.as_ref().is_none_or(|font| font.encode_utf16().count() <= 400), || format!("{at}.font"));
            if let Some(layers) = &style.layers {
                check.layers(layers, &format!("{at}.layers"));
            }
            check.range(style.scale, 0.1, 10.0, || format!("{at}.scale"));
            check.range(style.offset.x, -500.0, 500.0, || format!("{at}.offset.x"));
            check.range(style.offset.y, -500.0, 500.0, || format!("{at}.offset.y"));
            check.range(style.advance, -500.0, 500.0, || format!("{at}.advance"));
        }
        let bake = &self.bake;
        check.range(bake.scale, 0.1, 4.0, || "bake.scale".into());
        check.ok(SUPERSAMPLES.contains(&bake.supersample), || "bake.supersample".into());
        check.ok(bake.padding <= 32, || "bake.padding".into());
        check.ok(bake.extrude <= 8, || "bake.extrude".into());
        check.ok(PAGE_SIZES.contains(&bake.max_size), || "bake.maxSize".into());
        let Effects { bevel, glow, shadow } = &self.effects;
        check.range(bevel.thickness, 1.0, 16.0, || "effects.bevel.thickness".into());
        check.range(bevel.angle, 0.0, 360.0, || "effects.bevel.angle".into());
        check.color(&bevel.light_color, || "effects.bevel.lightColor".into());
        check.range(bevel.light_alpha, 0.0, 1.0, || "effects.bevel.lightAlpha".into());
        check.color(&bevel.shadow_color, || "effects.bevel.shadowColor".into());
        check.range(bevel.shadow_alpha, 0.0, 1.0, || "effects.bevel.shadowAlpha".into());
        check.ok((1..=32).contains(&glow.distance), || "effects.glow.distance".into());
        check.range(glow.strength, 0.0, 10.0, || "effects.glow.strength".into());
        check.color(&glow.color, || "effects.glow.color".into());
        check.range(glow.alpha, 0.0, 1.0, || "effects.glow.alpha".into());
        check.range(shadow.x, -64.0, 64.0, || "effects.shadow.x".into());
        check.range(shadow.y, -64.0, 64.0, || "effects.shadow.y".into());
        check.range(shadow.blur, 0.0, 32.0, || "effects.shadow.blur".into());
        check.color(&shadow.color, || "effects.shadow.color".into());
        check.range(shadow.alpha, 0.0, 1.0, || "effects.shadow.alpha".into());
        match check.0 {
            Some(path) => Err(InvalidSetting(path)),
            None => Ok(()),
        }
    }
}

/// The bake scale applied to every length, the way a recipe is baked at another size.
pub fn scale_recipe(recipe: &Recipe, scale: f64) -> Recipe {
    let mut scaled = recipe.clone();
    scaled.font.size *= scale;
    scaled.font.letter_spacing *= scale;
    scaled.layers = scale_layers(&recipe.layers, scale);
    scaled
}

pub fn scale_layers(layers: &[Layer], scale: f64) -> Vec<Layer> {
    layers
        .iter()
        .map(|layer| {
            let mut layer = layer.clone();
            layer.offset = Offset { x: layer.offset.x * scale, y: layer.offset.y * scale };
            if let Some(stroke) = &mut layer.stroke {
                stroke.width *= scale;
            }
            if let Some(shadow) = &mut layer.shadow {
                shadow.distance *= scale;
                shadow.blur *= scale;
            }
            layer
        })
        .collect()
}

pub fn scale_effects(effects: &Effects, scale: f64) -> Effects {
    let mut scaled = effects.clone();
    scaled.bevel.thickness = (effects.bevel.thickness * scale).max(1.0);
    scaled.glow.distance = crate::js_round(f64::from(effects.glow.distance) * scale).max(1.0) as u32;
    scaled.shadow.x *= scale;
    scaled.shadow.y *= scale;
    scaled.shadow.blur *= scale;
    scaled
}

/// The name a layer shows when it has none, the way FontsCraft guesses it: the top layer is the
/// face, a stroke-only layer the rim, a blurred shadow at distance 0 a glow, an offset layer a twin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerRole {
    Face,
    Rim,
    Glow,
    Twin,
    Numbered(usize),
}

pub fn layer_role(layers: &[Layer], index: usize) -> LayerRole {
    let Some(layer) = layers.get(index) else { return LayerRole::Numbered(index + 1) };
    if index + 1 == layers.len() {
        LayerRole::Face
    } else if layer.fill.is_none() && layer.stroke.is_some() {
        LayerRole::Rim
    } else if layer.shadow.as_ref().is_some_and(|shadow| shadow.distance == 0.0 && shadow.blur > 0.0) {
        LayerRole::Glow
    } else if layer.offset.x != 0.0 || layer.offset.y != 0.0 {
        LayerRole::Twin
    } else {
        LayerRole::Numbered(index + 1)
    }
}
