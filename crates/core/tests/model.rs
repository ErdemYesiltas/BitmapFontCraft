#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::HashMap;

use bitmapfontcraft_core::bmfont::{self, BitmapFontData};
use bitmapfontcraft_core::document::{DocumentError, read_document, write_document};
use bitmapfontcraft_core::export::export_files;
use bitmapfontcraft_core::font::Font;
use bitmapfontcraft_core::generate::{GenerateError, Generated, generate};
use bitmapfontcraft_core::pack::{PackError, pack};
use bitmapfontcraft_core::settings::{
    BitmapSettings, Format, Gradient, GradientBox, Layer, LayerRole, Override, Paint, Preset, Stroke, StrokeAlign, layer_role,
};

const ABEL: &[u8] = include_bytes!("fonts/Abel-Regular.ttf");
const ABEEZEE: &[u8] = include_bytes!("fonts/ABeeZee-Regular.ttf");

fn abel() -> Font {
    Font::load("Abel-Regular.ttf", ABEL, 0).unwrap()
}

/// ASCII at 32 px, one white layer with a dark centre stroke.
fn small() -> BitmapSettings {
    let mut settings = BitmapSettings { name: "abel".into(), ..BitmapSettings::default() };
    settings.recipe.font.size = 32.0;
    settings.charset.separators = false;
    settings.charset.locales = String::new();
    settings
}

fn run(settings: &BitmapSettings) -> Generated {
    generate(&abel(), settings, &HashMap::new()).unwrap()
}

fn char_of(data: &BitmapFontData, c: char) -> bmfont::BitmapChar {
    *data.chars.iter().find(|ch| ch.id == u32::from(c)).unwrap()
}

#[test]
fn golden_export_reads_back() {
    let settings = small();
    let generated = run(&settings);
    let data = &generated.data;

    // Abel: unitsPerEm 2048, ascent 2006, descent -604, lineGap 0 (fontkit).
    assert_eq!(data.common.base, 31); // round(2006 * 32 / 2048)
    assert_eq!(data.common.line_height, 41); // round(2610 * 32 / 2048)
    assert_eq!(data.info.face, "Abel");
    assert_eq!(data.info.size, 32);
    assert_eq!(data.info.spacing, [2, 2]);
    assert_eq!(data.chars.len(), 95);
    assert_eq!(generated.missing, Vec::<u32>::new());
    // 'A' advances 950 units: round(950 * 32 / 2048) = 15.
    assert_eq!(char_of(data, 'A').xadvance, 15);
    // A–V kerns -41 units (legacy kern table): round(-41 / 64) = -1.
    assert!(data.kernings.iter().any(|k| k.first == 65 && k.second == 86 && k.amount == -1));
    // F, kerns -426 units: round(-6.66) = -7.
    assert!(data.kernings.iter().any(|k| k.first == 70 && k.second == 44 && k.amount == -7));
    assert!(data.kernings.iter().all(|k| k.amount != 0));
    assert!(data.common.scale_w.is_power_of_two() && data.common.scale_h.is_power_of_two());
    assert_eq!(data.pages.len(), 1);
    assert_eq!(data.pages[0].file, "abel.png");
    let space = char_of(data, ' ');
    assert_eq!((space.width, space.height, space.xadvance), (0, 0, 7)); // round(471 / 64)

    let files = export_files(&settings.name, &generated, Format::Xml).unwrap();
    assert_eq!(files.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["abel.xml", "abel.png"]);
    let xml = String::from_utf8(files[0].1.clone()).unwrap();
    assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<font>\n  <info face=\"Abel\" size=\"32\""));
    assert!(xml.contains(r#"<common lineHeight="41" base="31" "#));
    assert!(xml.contains(r#"redChnl="4" greenChnl="4" blueChnl="4"/>"#));
    assert!(xml.contains(r#"<!-- A -->"#) && !xml.contains("<!-- - -->"));
    assert_eq!(bmfont::parse(&xml).unwrap(), *data);

    let text = bmfont::write_text(data);
    assert!(text.starts_with("info face=\"Abel\" size=32 bold=0 italic=0"));
    assert_eq!(bmfont::parse(&text).unwrap(), *data);

    let decoder = png::Decoder::new(std::io::Cursor::new(&files[1].1));
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let frame = reader.next_frame(&mut pixels).unwrap();
    assert_eq!((frame.width, frame.height), (data.common.scale_w, data.common.scale_h));
    assert_eq!(&pixels[..frame.buffer_size()], &generated.pages[0].rgba[..]);
}

fn overlaps(a: (i64, i64, i64, i64), b: (i64, i64, i64, i64)) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

/// Every glyph's box, grown by extrude, is inside its page with `padding` from the edge, and no two
/// grown boxes come closer than `padding`.
fn assert_layout(generated: &Generated, settings: &BitmapSettings) {
    let (e, p) = (i64::from(settings.bake.extrude), i64::from(settings.bake.padding));
    let (w, h) = (i64::from(generated.data.common.scale_w), i64::from(generated.data.common.scale_h));
    let drawn: Vec<_> = generated.data.chars.iter().filter(|c| c.width > 0).collect();
    for c in &drawn {
        let (x, y) = (i64::from(c.x) - e, i64::from(c.y) - e);
        assert!(x >= p && y >= p, "U+{:04X} too close to the edge", c.id);
        assert!(x + i64::from(c.width) + 2 * e + p <= w && y + i64::from(c.height) + 2 * e + p <= h, "U+{:04X} leaves the page", c.id);
    }
    for (i, a) in drawn.iter().enumerate() {
        for b in &drawn[i + 1..] {
            if a.page != b.page {
                continue;
            }
            let grow =
                |c: &bmfont::BitmapChar| (i64::from(c.x) - e, i64::from(c.y) - e, i64::from(c.width) + 2 * e + p, i64::from(c.height) + 2 * e + p);
            assert!(!overlaps(grow(a), grow(b)), "U+{:04X} and U+{:04X} overlap", a.id, b.id);
        }
    }
}

#[test]
fn glyphs_are_packed_apart_and_extruded() {
    let mut settings = small();
    settings.bake.extrude = 2;
    settings.bake.padding = 3;
    let generated = run(&settings);
    assert_layout(&generated, &settings);

    let page = &generated.pages[0];
    let mut inked = 0;
    for c in generated.data.chars.iter().filter(|c| c.width > 0) {
        let (x, y, w, h) = (c.x, c.y, c.width, c.height);
        for column in x..x + w {
            for d in 1..=2 {
                assert_eq!(page.pixel(column, y - d), page.pixel(column, y), "top ring of U+{:04X}", c.id);
                assert_eq!(page.pixel(column, y + h - 1 + d), page.pixel(column, y + h - 1), "bottom ring of U+{:04X}", c.id);
            }
        }
        for row in y - 2..y + h + 2 {
            for d in 1..=2 {
                assert_eq!(page.pixel(x - d, row), page.pixel(x, row), "left ring of U+{:04X}", c.id);
                assert_eq!(page.pixel(x + w - 1 + d, row), page.pixel(x + w - 1, row), "right ring of U+{:04X}", c.id);
            }
        }
        // Cropped to ink: something is drawn on each edge of the ink box (inside the margins, none here).
        let row_inked = |row: u32| (x..x + w).any(|column| page.pixel(column, row)[3] > 1);
        let column_inked = |column: u32| (y..y + h).any(|row| page.pixel(column, row)[3] > 1);
        assert!(row_inked(y) && row_inked(y + h - 1) && column_inked(x) && column_inked(x + w - 1), "U+{:04X} is not cropped to ink", c.id);
        inked += 1;
    }
    assert_eq!(inked, 94);
    assert!(generated.fill > 0.2 && generated.fill <= 1.0, "fill {}", generated.fill);
}

#[test]
fn small_pages_overflow_or_fail() {
    let mut settings = small();
    settings.recipe.font.size = 64.0;
    settings.bake.max_size = 256;
    assert!(matches!(generate(&abel(), &settings, &HashMap::new()), Err(GenerateError::AtlasFull)));

    settings.bake.multi_page = true;
    let generated = run(&settings);
    assert!(generated.data.pages.len() > 1);
    assert_eq!(generated.pages.len(), generated.data.pages.len());
    assert_eq!(generated.data.pages[1].file, "abel_1.png");
    assert!(generated.data.common.scale_w <= 256 && generated.data.common.scale_h <= 256);
    assert_layout(&generated, &settings);
    let text = bmfont::write_text(&generated.data);
    assert_eq!(bmfont::parse(&text).unwrap(), generated.data);

    settings.recipe.font.size = 1000.0;
    assert!(matches!(generate(&abel(), &settings, &HashMap::new()), Err(GenerateError::GlyphTooLarge)));
}

#[test]
fn missing_and_empty_charsets() {
    let mut settings = small();
    settings.charset.presets = vec![];
    settings.charset.digits = false;
    assert!(matches!(generate(&abel(), &settings, &HashMap::new()), Err(GenerateError::Empty)));

    settings.charset.chars = "A一".into();
    let generated = run(&settings);
    assert_eq!(generated.missing, vec![0x4e00]);
    assert_eq!(generated.data.chars.iter().map(|c| c.id).collect::<Vec<_>>(), vec![0x20, 0x41]);
}

#[test]
fn currencies_are_reported() {
    let mut settings = small();
    settings.charset.currencies = bitmapfontcraft_core::settings::CurrencyMode::List;
    settings.charset.currency_list = "EUR, TRY, INR".into();
    settings.charset.locales = "tr, de".into();
    let generated = run(&settings);
    let report = generated.currencies.unwrap();
    // Abel draws €, but neither ₺ nor ₹.
    let glyphs = abel();
    let glyphs = glyphs.glyphs().unwrap();
    assert!(glyphs.has(0x20ac) && !glyphs.has(0x20ba) && !glyphs.has(0x20b9));
    assert_eq!(report.symbol, vec!["EUR".to_string()]);
    assert_eq!(report.iso, vec!["TRY".to_string(), "INR".to_string()]);
    assert!(generated.missing.contains(&0x20ba) && generated.missing.contains(&0x20b9));
}

#[test]
fn bake_scale_and_letter_spacing() {
    let mut settings = small();
    settings.bake.scale = 2.0;
    settings.recipe.font.letter_spacing = 1.5;
    let generated = run(&settings);
    assert_eq!(generated.data.info.size, 64);
    assert_eq!(generated.data.common.base, 63); // round(2006 / 32)
    assert_eq!(char_of(&generated.data, 'A').xadvance, 33); // round(950 / 32 + 3)
}

#[test]
fn character_styles_draw_their_own_way() {
    let mut settings = small();
    let mut style = Override::new("s1", "AZ");
    style.scale = 2.0;
    style.offset.x = 3.0;
    style.offset.y = -4.0;
    style.advance = 5.0;
    style.font = Some("bee".into());
    settings.overrides.push(style);
    let plain = run(&settings);
    let bee = Font::load("ABeeZee-Regular.ttf", ABEEZEE, 0).unwrap();
    let fonts = HashMap::from([("bee".to_string(), bee.clone())]);
    let styled = generate(&abel(), &settings, &fonts).unwrap();

    // Without its typeface the style draws with the main one, still scaled and moved.
    let a = char_of(&plain.data, 'A');
    assert_eq!(a.xadvance, 30 + 5); // round(950 * 64 / 2048) + advance
    // With ABeeZee, 'A' takes ABeeZee's advance at twice the size.
    let glyphs = bee.glyphs().unwrap();
    let expected = (glyphs.advance(0x41) * 64.0 / bee.units_per_em + 0.5).floor() as i32 + 5;
    assert_eq!(char_of(&styled.data, 'A').xadvance, expected);
    // Kerning stays with the main typeface's own characters; a style without its typeface is one.
    assert!(styled.data.kernings.iter().all(|k| k.first != 0x41 && k.second != 0x41));
    assert!(plain.data.kernings.iter().any(|k| k.first == 0x41 || k.second == 0x41));
    // The base line is the main typeface's.
    assert_eq!(styled.data.common.base, 31);

    let plain_b = char_of(&plain.data, 'B');
    let mut unstyled = small();
    unstyled.overrides.clear();
    let reference = char_of(&run(&unstyled).data, 'B');
    let shape = |c: bmfont::BitmapChar| (c.width, c.height, c.xoffset, c.yoffset, c.xadvance);
    assert_eq!(shape(plain_b), shape(reference));
}

fn ink_of(generated: &Generated, c: char) -> Vec<[u8; 4]> {
    let ch = char_of(&generated.data, c);
    let page = &generated.pages[ch.page as usize];
    (ch.y..ch.y + ch.height).flat_map(|y| (ch.x..ch.x + ch.width).map(move |x| page.pixel(x, y))).collect()
}

#[test]
fn layers_fill_stroke_gradient_and_tint() {
    let mut settings = small();
    settings.charset.presets = vec![];
    settings.charset.chars = "I".into();
    settings.charset.digits = false;
    settings.recipe.font.size = 64.0;
    settings.recipe.layers = vec![Layer { fill: Some(Paint::Color("#ff0000".into())), ..Layer::default() }];
    let red = run(&settings);
    let pixels = ink_of(&red, 'I');
    assert!(pixels.contains(&[255, 0, 0, 255]));
    assert!(pixels.iter().all(|p| p[1] == 0 && p[2] == 0));

    // A wider outside stroke makes the glyph wider by twice its width.
    let plain_width = char_of(&red.data, 'I').width;
    settings.recipe.layers[0].stroke = Some(Stroke { width: 4.0, paint: Paint::Color("#0000ff".into()), align: StrokeAlign::Outside });
    let stroked = run(&settings);
    assert_eq!(char_of(&stroked.data, 'I').width, plain_width + 8);
    assert!(ink_of(&stroked, 'I').contains(&[0, 0, 255, 255]));
    // An inside stroke stays inside.
    settings.recipe.layers[0].stroke.as_mut().unwrap().align = StrokeAlign::Inside;
    let inside = run(&settings);
    assert_eq!(char_of(&inside.data, 'I').width, plain_width);

    // A vertical gradient over the glyph's own box: white on top, black at the bottom.
    settings.recipe.layers[0].stroke = None;
    settings.recipe.gradient_box = GradientBox::Glyph;
    settings.recipe.layers[0].fill = Some(Paint::Gradient(Gradient { angle: 90.0, stops: vec![(1.0, "#000000".into()), (0.0, "#ffffff".into())] }));
    let graded = run(&settings);
    let ch = char_of(&graded.data, 'I');
    let column = ch.x + ch.width / 2;
    let top = graded.pages[0].pixel(column, ch.y + 2);
    let bottom = graded.pages[0].pixel(column, ch.y + ch.height - 3);
    assert!(top[0] > 220 && bottom[0] < 35, "top {top:?} bottom {bottom:?}");

    // A tint multiplies the colours and keeps the alpha.
    settings.recipe.layers[0].fill = Some(Paint::Color("#ffffff".into()));
    settings.recipe.layers[0].tint = Some("#00ff00".into());
    let tinted = run(&settings);
    assert!(ink_of(&tinted, 'I').iter().filter(|p| p[3] == 255).all(|p| *p == [0, 255, 0, 255]));

    // Opacity scales the alpha.
    settings.recipe.layers[0].tint = None;
    settings.recipe.layers[0].opacity = 0.5;
    let faint = run(&settings);
    let max_alpha = ink_of(&faint, 'I').iter().map(|p| p[3]).max().unwrap();
    assert!((126..=129).contains(&max_alpha), "{max_alpha}");
}

#[test]
fn layer_shadows_offsets_and_hidden_layers_grow_the_glyph() {
    let mut settings = small();
    settings.charset.presets = vec![];
    settings.charset.chars = "I".into();
    settings.charset.digits = false;
    settings.recipe.layers = vec![Layer::default()];
    let plain = char_of(&run(&settings).data, 'I');

    let mut twin = Layer::default();
    twin.offset.x = 6.0;
    settings.recipe.layers.insert(0, twin);
    let twinned = char_of(&run(&settings).data, 'I');
    assert_eq!(twinned.width, plain.width + 6);
    assert_eq!(twinned.xoffset, plain.xoffset);

    settings.recipe.layers[0].visible = false;
    assert_eq!(char_of(&run(&settings).data, 'I'), plain);

    settings.recipe.layers[0] = Layer {
        fill: None,
        shadow: Some(bitmapfontcraft_core::settings::Shadow { color: "#000000".into(), alpha: 1.0, angle: 90.0, distance: 5.0, blur: 0.0 }),
        ..Layer::default()
    };
    settings.recipe.layers[1].shadow = settings.recipe.layers[0].shadow.clone();
    let shadowed = char_of(&run(&settings).data, 'I');
    assert_eq!(shadowed.height, plain.height + 5);
    assert_eq!(shadowed.yoffset, plain.yoffset);
}

#[test]
fn effects_reserve_their_margins() {
    let mut settings = small();
    settings.charset.presets = vec![];
    settings.charset.chars = "O".into();
    settings.charset.digits = false;
    let plain = run(&settings);
    let o = char_of(&plain.data, 'O');

    settings.effects.glow.enabled = true;
    settings.effects.glow.distance = 4;
    let glowing = run(&settings);
    let g = char_of(&glowing.data, 'O');
    assert_eq!((g.width, g.height), (o.width + 8, o.height + 8));
    assert_eq!((g.xoffset, g.yoffset), (o.xoffset - 4, o.yoffset - 4));
    // The glow colours the margin.
    let page = &glowing.pages[0];
    let near = page.pixel(g.x + 2, g.y + g.height / 2);
    assert!(near[3] > 0 && near[0] > near[2], "{near:?}");

    settings.effects.glow.enabled = false;
    settings.effects.shadow.enabled = true;
    let cast = run(&settings);
    let s = char_of(&cast.data, 'O');
    // y 3, blur 2: below 3 + 4 + 2, above and to the sides 4 + 2.
    assert_eq!(s.height, o.height + 9 + 6);
    assert_eq!(s.width, o.width + 12);
    let below = cast.pages[0].pixel(s.x + s.width / 2, s.y + s.height - 6);
    assert!(below[3] > 0 && below[0] < 40, "{below:?}");

    settings.effects.shadow.enabled = false;
    settings.effects.bevel.enabled = true;
    let bevelled = run(&settings);
    let b = char_of(&bevelled.data, 'O');
    assert_eq!(b.width, o.width + 2);
    assert_ne!(ink_of(&bevelled, 'O').iter().filter(|p| p[3] == 255).count(), 0);
}

#[test]
fn layer_names_follow_fontscraft() {
    let rim = Layer {
        fill: None,
        stroke: Some(Stroke { width: 4.0, paint: Paint::Color("#000000".into()), align: StrokeAlign::Center }),
        ..Layer::default()
    };
    let mut twin = Layer::default();
    twin.offset.y = 3.0;
    let layers = vec![rim, twin, Layer::default(), Layer::default()];
    assert_eq!(layer_role(&layers, 0), LayerRole::Rim);
    assert_eq!(layer_role(&layers, 1), LayerRole::Twin);
    assert_eq!(layer_role(&layers, 2), LayerRole::Numbered(3));
    assert_eq!(layer_role(&layers, 3), LayerRole::Face);
}

#[test]
fn packing_fits_small_and_power_of_two() {
    let sizes = vec![(10, 20); 16];
    let packed = pack(&sizes, 2048, 1, true, false).unwrap();
    assert_eq!(packed.pages, 1);
    assert!(packed.width.is_power_of_two() && packed.height.is_power_of_two());
    assert!(packed.width * packed.height <= 128 * 128, "{}x{}", packed.width, packed.height);
    let exact = pack(&sizes, 2048, 1, false, false).unwrap();
    assert!(exact.width <= packed.width && exact.height <= packed.height);
    assert_eq!(pack(&[(300, 10)], 256, 0, true, false), Err(PackError::TooLarge));
    assert_eq!(pack(&[(250, 10)], 256, 4, true, false), Err(PackError::TooLarge));
    assert_eq!(pack(&[], 256, 4, true, false).unwrap().pages, 1);
}

#[test]
fn bmfont_reader_takes_awkward_characters() {
    let mut data = BitmapFontData::default();
    data.info.face = r#"Q&A "<odd>""#.into();
    data.common.scale_w = 64;
    data.common.scale_h = 64;
    data.pages.push(bmfont::PageFile { id: 0, file: "a b.png".into() });
    for c in ['<', '>', '&', '"', '-', '!', 'é'] {
        data.chars.push(bmfont::BitmapChar { id: u32::from(c), width: 3, height: 4, xoffset: -1, yoffset: 2, xadvance: 5, ..Default::default() });
    }
    data.kernings.push(bmfont::Kerning { first: 60, second: 62, amount: -2 });
    assert_eq!(bmfont::parse(&bmfont::write_xml(&data)).unwrap(), data);
    let text = bmfont::parse(&bmfont::write_text(&data)).unwrap();
    // The text form drops quotes from the face, as FontsCraft's writer does.
    assert_eq!(text.info.face, "Q&A <odd>");
    assert_eq!(text.chars, data.chars);
    assert_eq!(bmfont::parse("hello"), Err(bmfont::ParseError::NotBmFont));
}

#[test]
fn documents_round_trip() {
    let main = abel();
    let bee = Font::load("ABeeZee-Regular.ttf", ABEEZEE, 0).unwrap();
    let mut settings = small();
    settings.charset.presets = vec![Preset::Ascii, Preset::Turkish];
    let mut style = Override::new("s1", "₺");
    style.font = Some("added:bee".into());
    settings.overrides.push(style);
    let mut lost = Override::new("s2", "Z");
    lost.font = Some("added:gone".into());
    settings.overrides.push(lost);
    let fonts = HashMap::from([("added:bee".to_string(), bee)]);
    let json = write_document(&main, &fonts, &settings, "Merhaba 123").unwrap();

    let opened = read_document(&json).unwrap();
    assert_eq!(opened.main.postscript_name, "Abel-Regular");
    assert_eq!(opened.preview_text, "Merhaba 123");
    assert_eq!(opened.fonts["added:bee"].postscript_name, "ABeeZee-Regular");
    assert_eq!(opened.settings.overrides[0].font.as_deref(), Some("added:bee"));
    assert_eq!(opened.settings.overrides[1].font, None);
    assert_eq!(
        opened.settings.overrides[1..],
        settings.overrides[1..]
            .iter()
            .cloned()
            .map(|mut s| {
                s.font = None;
                s
            })
            .collect::<Vec<_>>()[..]
    );

    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["formatVersion"], 2);
    assert_eq!(value["files"].as_array().unwrap().len(), 2);
    assert_eq!(value["fonts"][0]["key"], "main");
    assert_eq!(value["files"][0]["name"], "Abel-Regular.ttf");

    // The same file twice is embedded once.
    let same = HashMap::from([("added:again".to_string(), abel())]);
    let mut again = small();
    let mut style = Override::new("s1", "x");
    style.font = Some("added:again".into());
    again.overrides.push(style);
    let value: serde_json::Value = serde_json::from_str(&write_document(&main, &same, &again, "").unwrap()).unwrap();
    assert_eq!(value["files"].as_array().unwrap().len(), 1);
    assert_eq!(value["fonts"][1]["file"], 0);

    let damaged = json.replacen("\"data\":\"AAEAAA", "\"data\":\"AAEAAB", 1);
    assert_ne!(damaged, json);
    assert!(matches!(read_document(&damaged), Err(DocumentError::Checksum(_))));
    let extra = json.replacen("\"previewText\"", "\"extra\":1,\"previewText\"", 1);
    assert!(matches!(read_document(&extra), Err(DocumentError::Json(_))));

    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("sample.bfcraft");
    std::fs::write(&path, &json).unwrap();
}

/// A WOFF 1.0 file with every table stored uncompressed (allowed when compLength == origLength).
fn woff_of(sfnt: &[u8]) -> Vec<u8> {
    let u16_at = |at: usize| u16::from_be_bytes([sfnt[at], sfnt[at + 1]]);
    let u32_at = |at: usize| u32::from_be_bytes(sfnt[at..at + 4].try_into().unwrap());
    let count = usize::from(u16_at(4));
    let tables: Vec<([u8; 4], u32, usize, usize)> = (0..count)
        .map(|i| {
            let at = 12 + 16 * i;
            (sfnt[at..at + 4].try_into().unwrap(), u32_at(at + 4), u32_at(at + 8) as usize, u32_at(at + 12) as usize)
        })
        .collect();
    let align = |n: usize| (n + 3) & !3;
    let mut data = Vec::new();
    let mut directory = Vec::new();
    let start = 44 + 20 * count;
    for (tag, checksum, offset, length) in &tables {
        directory.extend_from_slice(tag);
        directory.extend_from_slice(&((start + data.len()) as u32).to_be_bytes());
        directory.extend_from_slice(&(*length as u32).to_be_bytes());
        directory.extend_from_slice(&(*length as u32).to_be_bytes());
        directory.extend_from_slice(&checksum.to_be_bytes());
        data.extend_from_slice(&sfnt[*offset..offset + length]);
        data.resize(align(data.len()), 0);
    }
    let sfnt_size = 12 + 16 * count + tables.iter().map(|t| align(t.3)).sum::<usize>();
    let mut woff = Vec::new();
    woff.extend_from_slice(b"wOFF");
    woff.extend_from_slice(&sfnt[0..4]);
    woff.extend_from_slice(&((start + data.len()) as u32).to_be_bytes());
    woff.extend_from_slice(&(count as u16).to_be_bytes());
    woff.extend_from_slice(&[0, 0]);
    woff.extend_from_slice(&(sfnt_size as u32).to_be_bytes());
    woff.extend_from_slice(&[0, 1, 0, 0]);
    woff.extend_from_slice(&[0; 20]);
    woff.extend(directory);
    woff.extend(data);
    woff
}

#[test]
fn woff_files_load_like_their_sfnt() {
    let woff = woff_of(ABEL);
    let font = Font::load("Abel-Regular.woff", woff.clone(), 0).unwrap();
    let reference = abel();
    assert_eq!((font.units_per_em, font.ascent, font.descent), (reference.units_per_em, reference.ascent, reference.descent));
    assert_eq!(font.postscript_name, "Abel-Regular");
    assert_eq!(&font.bytes[..], &woff[..]);
    let (a, b) = (font.glyphs().unwrap(), reference.glyphs().unwrap());
    assert_eq!(a.advance(0x57), b.advance(0x57));
    assert_eq!(a.outline(0x57).unwrap().bounds, b.outline(0x57).unwrap().bounds);
    assert_eq!(Font::load_all("Abel-Regular.woff", woff,).unwrap().len(), 1);
    assert!(Font::load("junk.ttf", b"not a font".to_vec(), 0).is_err());
}

#[test]
fn preview_text_is_set_with_advances_and_kerning() {
    use bitmapfontcraft_core::preview::render_text;
    let mut settings = small();
    settings.recipe.layers = vec![Layer { fill: Some(Paint::Color("#ffffff".into())), ..Layer::default() }];
    let generated = run(&settings);
    let data = &generated.data;
    assert!(render_text(&generated, "").is_none());
    assert!(render_text(&generated, "   ").is_none());

    let one = render_text(&generated, "H").unwrap();
    let h = char_of(data, 'H');
    assert_eq!((one.width, one.height), (h.width, h.height));
    assert_eq!(one.pixel(h.width / 2, h.height / 2), generated.pages[0].pixel(h.x + h.width / 2, h.y + h.height / 2));

    let pair = data.kernings.iter().find(|k| k.first == u32::from('A') && k.second == u32::from('V')).copied().unwrap();
    let av = render_text(&generated, "AV").unwrap();
    let (a, v) = (char_of(data, 'A'), char_of(data, 'V'));
    let left = a.xoffset.min(a.xadvance + pair.amount + v.xoffset);
    let right = (a.xoffset + a.width as i32).max(a.xadvance + pair.amount + v.xoffset + v.width as i32);
    assert_eq!(av.width as i32, right - left);

    let two = render_text(&generated, "H\nH").unwrap();
    assert_eq!(two.height as i32, data.common.line_height + h.height as i32);
}
