//! The files of an export: the BMFont description and its PNG pages, by file name.

use crate::bmfont::{write_text, write_xml};
use crate::generate::Generated;
use crate::settings::Format;

/// `(file name, bytes)` for the description and every page, in that order.
pub fn export_files(name: &str, generated: &Generated, format: Format) -> Result<Vec<(String, Vec<u8>)>, png::EncodingError> {
    let text = match format {
        Format::Xml => write_xml(&generated.data),
        Format::Text => write_text(&generated.data),
    };
    let mut files = vec![(format!("{name}.{}", format.extension()), text.into_bytes())];
    for (page, file) in generated.pages.iter().zip(&generated.data.pages) {
        files.push((file.file.clone(), page.png()?));
    }
    Ok(files)
}
