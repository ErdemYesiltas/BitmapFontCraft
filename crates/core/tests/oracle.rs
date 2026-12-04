//! The core against FontsCraft's own code and libraries: fontkit's metrics and kerning, its zod
//! defaults and a full sample of the settings, and its `resolveCharset`. `oracle/run.mjs` wrote
//! the expectations in `tests/oracle/`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::HashMap;

use bitmapfontcraft_core::charset::resolve_charset;
use bitmapfontcraft_core::font::{Embedding, Font};
use bitmapfontcraft_core::kerning::kerning_pairs;
use bitmapfontcraft_core::settings::{BitmapSettings, CharsetSettings};
use serde_json::Value;

const FONTS: [(&str, &[u8]); 2] =
    [("Abel-Regular.ttf", include_bytes!("fonts/Abel-Regular.ttf")), ("ABeeZee-Regular.ttf", include_bytes!("fonts/ABeeZee-Regular.ttf"))];

fn oracle(name: &str) -> Value {
    let path = format!("{}/tests/oracle/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn metrics_match_fontkit() {
    for (file, bytes) in FONTS {
        let expected = &oracle("fontkit.json")[file];
        let font = Font::load(file, bytes, 0).unwrap();
        assert_eq!(font.units_per_em, expected["unitsPerEm"].as_f64().unwrap());
        assert_eq!(font.ascent, expected["ascent"].as_f64().unwrap());
        assert_eq!(font.descent, expected["descent"].as_f64().unwrap());
        assert_eq!(font.line_gap, expected["lineGap"].as_f64().unwrap());
        assert_eq!(font.family_name, expected["familyName"].as_str().unwrap());
        assert_eq!(font.postscript_name, expected["postscriptName"].as_str().unwrap());
        assert_eq!(font.embedding, Embedding::Installable);
    }
}

#[test]
fn glyphs_match_fontkit() {
    for (file, bytes) in FONTS {
        let expected = &oracle("fontkit.json")[file];
        let font = Font::load(file, bytes, 0).unwrap();
        let glyphs = font.glyphs().unwrap();
        for glyph in expected["glyphs"].as_array().unwrap() {
            let cp = glyph["cp"].as_u64().unwrap() as u32;
            assert_eq!(glyphs.has(cp), glyph["has"].as_bool().unwrap(), "has U+{cp:04X}");
            assert_eq!(glyphs.advance(cp), glyph["advance"].as_f64().unwrap(), "advance U+{cp:04X}");
            match (glyph["bbox"].as_array(), glyphs.outline(cp)) {
                (None, None) => {}
                (Some(bbox), Some(outline)) => {
                    for (ours, theirs) in outline.bounds.iter().zip(bbox) {
                        assert!((ours - theirs.as_f64().unwrap()).abs() < 1.0, "bbox U+{cp:04X}: {:?} vs {bbox:?}", outline.bounds);
                    }
                }
                (theirs, ours) => panic!("{file} outline U+{cp:04X}: fontkit {theirs:?}, ours {:?}", ours.map(|o| o.bounds)),
            }
        }
    }
}

#[test]
fn kerning_matches_fontkit_layout() {
    for (file, bytes) in FONTS {
        let expected = &oracle("fontkit.json")[file];
        let font = Font::load(file, bytes, 0).unwrap();
        let ascii: Vec<u32> = (0x20..0x7f).collect();
        let ours: Vec<(u32, u32, f64)> = kerning_pairs(&font, &ascii);
        let theirs: Vec<(u32, u32, f64)> = expected["kerning"]
            .as_array()
            .unwrap()
            .iter()
            .map(|pair| (pair[0].as_u64().unwrap() as u32, pair[1].as_u64().unwrap() as u32, pair[2].as_f64().unwrap()))
            .collect();
        assert!(!theirs.is_empty(), "{file}");
        assert_eq!(ours, theirs, "{file}");
    }
}

/// JSON equality that treats `1` and `1.0` alike, as JavaScript does.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(key, value)| y.get(key).is_some_and(|other| same(value, other))),
        _ => a == b,
    }
}

#[test]
fn settings_read_and_write_as_fontscraft() {
    let expected = oracle("settings.json");
    let defaults: BitmapSettings = serde_json::from_value(expected["default"].clone()).unwrap();
    assert_eq!(defaults, BitmapSettings::default());
    for sample in ["default", "full"] {
        let settings: BitmapSettings = serde_json::from_value(expected[sample].clone()).unwrap();
        settings.validate().unwrap();
        let written = serde_json::to_value(&settings).unwrap();
        assert!(same(&written, &expected[sample]), "{sample}:\n{written:#}\nvs\n{:#}", expected[sample]);
    }
}

#[test]
fn settings_refuse_what_fontscraft_refuses() {
    let mut value = oracle("settings.json")["default"].clone();
    value["recipe"]["layers"][0]["glow"] = Value::Bool(true);
    assert!(serde_json::from_value::<BitmapSettings>(value).is_err());

    let mut settings = BitmapSettings::default();
    settings.recipe.layers[0].opacity = 1.5;
    assert_eq!(settings.validate().unwrap_err().0, "recipe.layers[0].opacity");
    let mut settings = BitmapSettings::default();
    settings.recipe.layers.clear();
    assert_eq!(settings.validate().unwrap_err().0, "recipe.layers");
    let mut settings = BitmapSettings::default();
    settings.bake.max_size = 300;
    assert_eq!(settings.validate().unwrap_err().0, "bake.maxSize");
    let mut settings = BitmapSettings::default();
    settings.effects.glow.color = "gold".into();
    assert_eq!(settings.validate().unwrap_err().0, "effects.glow.color");
}

#[test]
fn charsets_match_fontscraft() {
    for case in oracle("charset.json").as_array().unwrap() {
        let input: CharsetSettings = serde_json::from_value(case["input"].clone()).unwrap();
        let resolved = resolve_charset(&input);
        let theirs: Vec<u32> = case["codePoints"].as_array().unwrap().iter().map(|cp| cp.as_u64().unwrap() as u32).collect();
        let missing: Vec<String> = theirs.iter().filter(|cp| !resolved.code_points.contains(cp)).map(|&cp| format!("U+{cp:04X}")).collect();
        let extra: Vec<String> = resolved.code_points.iter().filter(|cp| !theirs.contains(cp)).map(|&cp| format!("U+{cp:04X}")).collect();
        assert!(missing.is_empty() && extra.is_empty(), "{:?}: missing {missing:?}, extra {extra:?}", input.currencies);

        let theirs = case["currencies"].as_object().unwrap();
        let codes: Vec<&String> = resolved.currencies.iter().map(|(code, _)| code).collect();
        assert_eq!(codes, theirs.keys().collect::<Vec<_>>());
        for (code, by_locale) in &resolved.currencies {
            let expected: HashMap<&str, &str> =
                theirs[code].as_object().unwrap().iter().map(|(locale, symbol)| (locale.as_str(), symbol.as_str().unwrap())).collect();
            let ours: HashMap<&str, &str> = by_locale.iter().map(|(locale, symbol)| (locale.as_str(), symbol.as_str())).collect();
            assert_eq!(ours, expected, "{code}");
        }
    }
}
