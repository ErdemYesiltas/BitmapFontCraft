//! `.bfcraft` documents (format 2, FontsCraft's `document.ts`): the settings plus every typeface
//! they draw with, embedded as base64 with a SHA-256 each. The main typeface has the key `main`;
//! a character style names its typeface by the key stored with it.

use std::collections::HashMap;
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::font::{Font, FontError};
use crate::settings::{BitmapSettings, InvalidSetting};

pub const FORMAT_VERSION: u32 = 2;
pub const MAIN: &str = "main";
pub const EXTENSION: &str = "bfcraft";
/// The launcher hands a tab files of at most 32 MB; past this a document is worth a warning.
pub const WARN_BYTES: usize = 24 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Raw {
    format_version: u32,
    files: Vec<RawFile>,
    fonts: Vec<RawFont>,
    settings: BitmapSettings,
    preview_text: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFile {
    name: String,
    sha256: String,
    data: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFont {
    key: String,
    file: usize,
    face: u32,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum DocumentError {
    #[error("not a BitmapFontCraft document: {0}")]
    Json(String),
    #[error("unsupported document format {0}")]
    Version(u32),
    #[error("{0} is damaged")]
    Checksum(String),
    #[error("the document names a missing font file {0}")]
    MissingFile(usize),
    #[error("the document has no main typeface")]
    NoMain,
    #[error(transparent)]
    Font(#[from] FontError),
    #[error(transparent)]
    Invalid(#[from] InvalidSetting),
}

/// An opened document. `fonts` are the character styles' typefaces by the keys the settings use.
#[derive(Debug, Clone)]
pub struct Opened {
    pub main: Font,
    pub fonts: HashMap<String, Font>,
    pub settings: BitmapSettings,
    pub preview_text: String,
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn read_document(json: &str) -> Result<Opened, DocumentError> {
    let raw: Raw = serde_json::from_str(json).map_err(|error| DocumentError::Json(error.to_string()))?;
    if raw.format_version != FORMAT_VERSION {
        return Err(DocumentError::Version(raw.format_version));
    }
    raw.settings.validate()?;
    let mut files: Vec<(String, Arc<[u8]>)> = Vec::with_capacity(raw.files.len());
    for file in raw.files {
        let bytes = STANDARD.decode(file.data.as_bytes()).map_err(|_| DocumentError::Checksum(file.name.clone()))?;
        if sha256(&bytes) != file.sha256.to_ascii_lowercase() {
            return Err(DocumentError::Checksum(file.name));
        }
        files.push((file.name, bytes.into()));
    }
    let mut main = None;
    let mut fonts = HashMap::new();
    for entry in raw.fonts {
        let (name, bytes) = files.get(entry.file).ok_or(DocumentError::MissingFile(entry.file))?;
        let font = Font::load(name, bytes.clone(), entry.face)?;
        if entry.key == MAIN {
            main = Some(font);
        } else {
            fonts.insert(entry.key, font);
        }
    }
    Ok(Opened { main: main.ok_or(DocumentError::NoMain)?, fonts, settings: raw.settings, preview_text: raw.preview_text })
}

/// Writes a document. Each font file is embedded once; a style whose typeface is not in `fonts`
/// falls back to the main one (`font: null`).
pub fn write_document(main: &Font, fonts: &HashMap<String, Font>, settings: &BitmapSettings, preview_text: &str) -> Result<String, DocumentError> {
    settings.validate()?;
    let mut used: Vec<(String, &Font)> = vec![(MAIN.into(), main)];
    let mut settings = settings.clone();
    for style in &mut settings.overrides {
        match style.font.as_ref().and_then(|key| fonts.get(key).map(|font| (key.clone(), font))) {
            Some((key, font)) => {
                if !used.iter().any(|(known, _)| *known == key) {
                    used.push((key, font));
                }
            }
            None => style.font = None,
        }
    }
    let mut sources: Vec<&Font> = Vec::new();
    let mut entries = Vec::with_capacity(used.len());
    for (key, font) in &used {
        let file = match sources.iter().position(|known| Arc::ptr_eq(&known.bytes, &font.bytes) || known.bytes == font.bytes) {
            Some(index) => index,
            None => {
                sources.push(font);
                sources.len() - 1
            }
        };
        entries.push(RawFont { key: key.clone(), file, face: font.face });
    }
    let raw = Raw {
        format_version: FORMAT_VERSION,
        files: sources
            .iter()
            .map(|font| RawFile { name: font.file_name.clone(), sha256: sha256(&font.bytes), data: STANDARD.encode(&font.bytes) })
            .collect(),
        fonts: entries,
        settings,
        preview_text: preview_text.into(),
    };
    serde_json::to_string(&raw).map_err(|error| DocumentError::Json(error.to_string()))
}
