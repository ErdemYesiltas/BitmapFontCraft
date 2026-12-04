//! The open document: the typefaces added to it and an undoable history of its settings and main
//! typeface. Typefaces are added for good (undo does not take one away); the snapshot names them by key.

use crate::history::History;
use bitmapfontcraft_core::document::{DocumentError, Opened, write_document};
use bitmapfontcraft_core::font::{Font, FontError};
use bitmapfontcraft_core::settings::{BitmapSettings, InvalidSetting};
use std::collections::HashMap;
use std::path::PathBuf;

/// What undo and redo step through.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Snapshot {
    pub settings: BitmapSettings,
    /// The main typeface's key in [`Doc::fonts`].
    pub main: Option<String>,
}

pub struct Added {
    pub key: String,
    pub font: Font,
}

pub struct Doc {
    fonts: Vec<Added>,
    history: History<Snapshot>,
    revision: u64,
    saved: Snapshot,
    pub path: Option<PathBuf>,
}

impl Default for Doc {
    fn default() -> Self {
        Self { fonts: Vec::new(), history: History::new(Snapshot::default(), "new"), revision: 0, saved: Snapshot::default(), path: None }
    }
}

impl Doc {
    /// A document opened from a `.bfcraft`: its typefaces get this document's keys.
    pub fn opened(opened: Opened, path: Option<PathBuf>) -> Self {
        let mut doc = Doc::default();
        let main = doc.register(opened.main);
        let keys: HashMap<String, String> = opened.fonts.into_iter().map(|(key, font)| (key, doc.register(font))).collect();
        let mut settings = opened.settings;
        for style in &mut settings.overrides {
            style.font = style.font.as_ref().and_then(|key| keys.get(key).cloned());
        }
        let snapshot = Snapshot { settings, main: Some(main) };
        doc.history = History::new(snapshot.clone(), "open");
        doc.saved = snapshot;
        doc.path = path;
        doc
    }

    fn register(&mut self, font: Font) -> String {
        if let Some(known) = self.fonts.iter().find(|added| added.font.same_face(&font)) {
            return known.key.clone();
        }
        let key = format!("added:{}", self.fonts.len() + 1);
        self.fonts.push(Added { key: key.clone(), font });
        self.revision += 1;
        key
    }

    /// Adds every face of a font file; returns their keys, a face added before keeping its key.
    pub fn add_file(&mut self, file_name: &str, bytes: Vec<u8>) -> Result<Vec<String>, FontError> {
        Ok(Font::load_all(file_name, bytes)?.into_iter().map(|font| self.register(font)).collect())
    }

    pub fn fonts(&self) -> &[Added] {
        &self.fonts
    }

    pub fn font(&self, key: &str) -> Option<&Font> {
        self.fonts.iter().find(|added| added.key == key).map(|added| &added.font)
    }

    pub fn main_font(&self) -> Option<&Font> {
        self.snapshot().main.as_deref().and_then(|key| self.font(key))
    }

    /// Every added typeface by key, for generating.
    pub fn font_map(&self) -> HashMap<String, Font> {
        self.fonts.iter().map(|added| (added.key.clone(), added.font.clone())).collect()
    }

    pub fn snapshot(&self) -> &Snapshot {
        self.history.value()
    }

    pub fn settings(&self) -> &BitmapSettings {
        &self.snapshot().settings
    }

    /// Changes the document when `next` differs and its settings are valid. Steps of the same
    /// label in quick succession merge into one.
    pub fn edit(&mut self, next: Snapshot, label: &str) -> Result<(), InvalidSetting> {
        if next == *self.snapshot() {
            return Ok(());
        }
        next.settings.validate()?;
        self.history.set(next, label);
        self.revision += 1;
        Ok(())
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    pub fn undo(&mut self) {
        if self.can_undo() {
            self.history.undo();
            self.revision += 1;
        }
    }

    pub fn redo(&mut self) {
        if self.can_redo() {
            self.history.redo();
            self.revision += 1;
        }
    }

    /// Goes up whenever what the document draws may have changed.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn unsaved(&self) -> bool {
        *self.snapshot() != self.saved
    }

    /// The document as `.bfcraft` JSON, or `None` without a main typeface.
    pub fn write(&self, preview_text: &str) -> Option<Result<String, DocumentError>> {
        let main = self.main_font()?;
        Some(write_document(main, &self.font_map(), self.settings(), preview_text))
    }

    pub fn mark_saved(&mut self, path: PathBuf) {
        self.saved = self.snapshot().clone();
        self.path = Some(path);
    }
}

#[cfg(test)]
mod tests {
    use super::{Doc, Snapshot};
    use bitmapfontcraft_core::document::read_document;
    use bitmapfontcraft_core::settings::Override;

    const ABEL: &[u8] = include_bytes!("../../core/tests/fonts/Abel-Regular.ttf");
    const ABEEZEE: &[u8] = include_bytes!("../../core/tests/fonts/ABeeZee-Regular.ttf");

    #[test]
    fn a_face_is_added_once_and_a_document_keeps_style_typefaces() {
        let mut doc = Doc::default();
        let abel = doc.add_file("Abel-Regular.ttf", ABEL.to_vec()).unwrap();
        assert_eq!(doc.add_file("copy.ttf", ABEL.to_vec()).unwrap(), abel);
        let bee = doc.add_file("ABeeZee-Regular.ttf", ABEEZEE.to_vec()).unwrap();
        assert_eq!(doc.fonts().len(), 2);

        let mut next = Snapshot { main: Some(abel[0].clone()), ..doc.snapshot().clone() };
        let mut style = Override::new("s1", "0123");
        style.font = Some(bee[0].clone());
        next.settings.overrides.push(style);
        doc.edit(next, "style").unwrap();
        assert!(doc.unsaved());

        let json = doc.write("Hi").unwrap().unwrap();
        let reopened = Doc::opened(read_document(&json).unwrap(), None);
        assert!(!reopened.unsaved());
        assert_eq!(reopened.main_font().map(|f| f.postscript_name.as_str()), Some("Abel-Regular"));
        let key = reopened.settings().overrides[0].font.clone().unwrap();
        assert_eq!(reopened.font(&key).map(|f| f.postscript_name.as_str()), Some("ABeeZee-Regular"));
    }

    #[test]
    fn invalid_settings_are_refused_and_undo_steps_back() {
        let mut doc = Doc::default();
        let mut next = doc.snapshot().clone();
        next.settings.recipe.layers.clear();
        assert!(doc.edit(next, "layers").is_err());
        assert!(!doc.can_undo());

        let mut next = doc.snapshot().clone();
        next.settings.recipe.font.size = 80.0;
        doc.edit(next, "size").unwrap();
        doc.undo();
        assert_eq!(doc.settings().recipe.font.size, 64.0);
        doc.redo();
        assert_eq!(doc.settings().recipe.font.size, 80.0);
    }
}
