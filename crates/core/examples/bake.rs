//! Bakes a font file with the default settings and writes the export into a folder:
//! `cargo run --release --example bake -- <font> <out-dir> [settings.json]`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::HashMap;
use std::time::Instant;

use bitmapfontcraft_core::export::export_files;
use bitmapfontcraft_core::font::Font;
use bitmapfontcraft_core::generate::generate;
use bitmapfontcraft_core::settings::BitmapSettings;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, path, out, rest @ ..] = &args[..] else { panic!("usage: bake <font> <out-dir> [settings.json]") };
    let bytes = std::fs::read(path).unwrap();
    let font = Font::load(path, bytes, 0).unwrap();
    let settings: BitmapSettings = match rest.first() {
        Some(file) => serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap(),
        None => BitmapSettings::default(),
    };
    let started = Instant::now();
    let generated = generate(&font, &settings, &HashMap::new()).unwrap();
    let elapsed = started.elapsed();
    std::fs::create_dir_all(out).unwrap();
    for (name, bytes) in export_files(&settings.name, &generated, settings.bake.format).unwrap() {
        std::fs::write(std::path::Path::new(out).join(name), bytes).unwrap();
    }
    let common = generated.data.common;
    println!(
        "{} glyphs, {} kerning pairs, {}x{} x{} page(s), fill {:.0}%, {} missing, {:.0} ms",
        generated.data.chars.len(),
        generated.data.kernings.len(),
        common.scale_w,
        common.scale_h,
        generated.pages.len(),
        generated.fill * 100.0,
        generated.missing.len(),
        elapsed.as_secs_f64() * 1000.0
    );
}
