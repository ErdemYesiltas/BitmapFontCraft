//! Font files: TTF, OTF (CFF), TTC/OTC collections, WOFF and WOFF2, read with skrifa.

use std::sync::Arc;

use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::raw::{FileRef, FontRef, TableProvider};
use skrifa::string::StringId;
use skrifa::{GlyphId, MetadataProvider};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FontError {
    #[error("not a font file: {0}")]
    Unreadable(String),
    #[error("{0} has no face {1}")]
    NoFace(String, u32),
}

/// What the OS/2 `fsType` allows: bit 1 restricted, bit 2 preview & print, bit 3 editable, none installable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Embedding {
    Installable,
    Restricted,
    Preview,
    Editable,
    Unknown,
}

/// One face of a font file. `bytes` are the file as it was added (what a document embeds);
/// `sfnt` the same font decompressed when it came as WOFF or WOFF2.
#[derive(Clone)]
pub struct Font {
    pub file_name: String,
    pub bytes: Arc<[u8]>,
    pub face: u32,
    sfnt: Arc<[u8]>,
    pub units_per_em: f64,
    pub ascent: f64,
    pub descent: f64,
    pub line_gap: f64,
    pub family_name: String,
    pub subfamily_name: String,
    pub postscript_name: String,
    pub embedding: Embedding,
}

impl std::fmt::Debug for Font {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Font").field("file_name", &self.file_name).field("face", &self.face).field("postscript_name", &self.postscript_name).finish()
    }
}

pub const FONT_EXTENSIONS: [&str; 6] = ["ttf", "otf", "woff", "woff2", "ttc", "otc"];

fn decompress(file_name: &str, bytes: &[u8]) -> Result<Vec<u8>, FontError> {
    let unreadable = || FontError::Unreadable(file_name.into());
    match bytes.get(..4) {
        Some(b"wOFF") => wuff::decompress_woff1(bytes).map_err(|_| unreadable()),
        Some(b"wOF2") => wuff::decompress_woff2(bytes).map_err(|_| unreadable()),
        _ => Ok(bytes.to_vec()),
    }
}

impl Font {
    /// Every face of a file: one for a plain font, each one of a collection.
    pub fn load_all(file_name: &str, bytes: impl Into<Arc<[u8]>>) -> Result<Vec<Self>, FontError> {
        let bytes: Arc<[u8]> = bytes.into();
        let sfnt: Arc<[u8]> = decompress(file_name, &bytes)?.into();
        let count = match FileRef::new(&sfnt).map_err(|_| FontError::Unreadable(file_name.into()))? {
            FileRef::Font(_) => 1,
            FileRef::Collection(collection) => collection.len(),
        };
        let faces: Vec<Self> = (0..count).filter_map(|face| Self::from_parts(file_name, bytes.clone(), sfnt.clone(), face).ok()).collect();
        if faces.is_empty() { Err(FontError::Unreadable(file_name.into())) } else { Ok(faces) }
    }

    pub fn load(file_name: &str, bytes: impl Into<Arc<[u8]>>, face: u32) -> Result<Self, FontError> {
        let bytes: Arc<[u8]> = bytes.into();
        let sfnt: Arc<[u8]> = decompress(file_name, &bytes)?.into();
        Self::from_parts(file_name, bytes, sfnt, face)
    }

    /// The face of a file with this PostScript name, else its first face.
    pub fn load_named(file_name: &str, bytes: impl Into<Arc<[u8]>>, postscript_name: &str) -> Result<Self, FontError> {
        let mut faces = Self::load_all(file_name, bytes)?;
        let index = faces.iter().position(|font| font.postscript_name == postscript_name).unwrap_or(0);
        Ok(faces.swap_remove(index))
    }

    fn from_parts(file_name: &str, bytes: Arc<[u8]>, sfnt: Arc<[u8]>, face: u32) -> Result<Self, FontError> {
        let font = FontRef::from_index(&sfnt, face).map_err(|_| FontError::NoFace(file_name.into(), face))?;
        let unreadable = || FontError::Unreadable(file_name.into());
        let head = font.head().map_err(|_| unreadable())?;
        let hhea = font.hhea().map_err(|_| unreadable())?;
        let name = |id: StringId| font.localized_strings(id).english_or_first().map(|text| text.to_string()).unwrap_or_default();
        let embedding = match font.os2() {
            Ok(os2) => match os2.fs_type() {
                bits if bits & 0x0002 != 0 => Embedding::Restricted,
                bits if bits & 0x0004 != 0 => Embedding::Preview,
                bits if bits & 0x0008 != 0 => Embedding::Editable,
                _ => Embedding::Installable,
            },
            Err(_) => Embedding::Unknown,
        };
        Ok(Self {
            file_name: file_name.into(),
            units_per_em: f64::from(head.units_per_em()),
            ascent: f64::from(hhea.ascender().to_i16()),
            descent: f64::from(hhea.descender().to_i16()),
            line_gap: f64::from(hhea.line_gap().to_i16()),
            family_name: name(StringId::FAMILY_NAME),
            subfamily_name: name(StringId::SUBFAMILY_NAME),
            postscript_name: name(StringId::POSTSCRIPT_NAME),
            embedding,
            bytes,
            sfnt,
            face,
        })
    }

    pub fn display_name(&self) -> String {
        let name =
            [self.family_name.as_str(), self.subfamily_name.as_str()].iter().filter(|part| !part.is_empty()).copied().collect::<Vec<_>>().join(" ");
        if name.is_empty() { self.file_name.clone() } else { name }
    }

    /// The face for reading tables; it borrows the decompressed bytes.
    pub fn font_ref(&self) -> Option<FontRef<'_>> {
        FontRef::from_index(&self.sfnt, self.face).ok()
    }

    pub fn sfnt(&self) -> &[u8] {
        &self.sfnt
    }

    /// Whether two faces are the same face of the same file contents.
    pub fn same_face(&self, other: &Self) -> bool {
        self.face == other.face && (Arc::ptr_eq(&self.bytes, &other.bytes) || self.bytes == other.bytes)
    }

    /// Reads glyphs: cmap, advances and outlines in font units (y up).
    pub fn glyphs(&self) -> Option<Glyphs<'_>> {
        let font = self.font_ref()?;
        Some(Glyphs {
            charmap: font.charmap(),
            metrics: font.glyph_metrics(Size::unscaled(), LocationRef::default()),
            outlines: font.outline_glyphs(),
        })
    }
}

pub struct Glyphs<'a> {
    charmap: skrifa::charmap::Charmap<'a>,
    metrics: skrifa::metrics::GlyphMetrics<'a>,
    outlines: skrifa::outline::OutlineGlyphCollection<'a>,
}

/// A glyph outline in font units, y up, ready for tiny-skia.
pub struct Outline {
    pub path: tiny_skia::Path,
    /// Tight bounds: x0, y0, x1, y1.
    pub bounds: [f64; 4],
}

impl Glyphs<'_> {
    pub fn glyph_id(&self, code_point: u32) -> Option<GlyphId> {
        self.charmap.map(code_point).filter(|id| id.to_u32() != 0)
    }

    pub fn has(&self, code_point: u32) -> bool {
        self.glyph_id(code_point).is_some()
    }

    /// The advance of the glyph a code point maps to (`.notdef` when unmapped).
    pub fn advance(&self, code_point: u32) -> f64 {
        let id = self.glyph_id(code_point).unwrap_or(GlyphId::NOTDEF);
        f64::from(self.metrics.advance_width(id).unwrap_or(0.0))
    }

    pub fn outline(&self, code_point: u32) -> Option<Outline> {
        let id = self.glyph_id(code_point).unwrap_or(GlyphId::NOTDEF);
        let glyph = self.outlines.get(id)?;
        let mut pen = Pen(tiny_skia::PathBuilder::new());
        glyph.draw(DrawSettings::unhinted(Size::unscaled(), LocationRef::default()), &mut pen).ok()?;
        let path = pen.0.finish()?;
        let bounds = path.compute_tight_bounds()?;
        Some(Outline { bounds: [f64::from(bounds.left()), f64::from(bounds.top()), f64::from(bounds.right()), f64::from(bounds.bottom())], path })
    }
}

struct Pen(tiny_skia::PathBuilder);

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y);
    }

    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.0.quad_to(cx0, cy0, x, y);
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.0.cubic_to(cx0, cy0, cx1, cy1, x, y);
    }

    fn close(&mut self) {
        self.0.close();
    }
}
