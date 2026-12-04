use super::{AppCommand, Purpose, State, export_zip, fire, open_file, save_to, shell};
use bitmapfontcraft_core::settings::{Paint, Preset};
use craft::behavior::motion::MotionMode;
use craft::egui::{Key, Modifiers, Vec2};
use craft::theme::Rgba;
use craft::ui::testing::Fixture;
use craft::zip::{Archive, Limits};
use std::cell::RefCell;
use std::rc::Rc;

const ABEL: &[u8] = include_bytes!("../../core/tests/fonts/Abel-Regular.ttf");
const ABEEZEE: &[u8] = include_bytes!("../../core/tests/fonts/ABeeZee-Regular.ttf");

fn fixture(state: &Rc<RefCell<State>>) -> Fixture {
    let shown = Rc::clone(state);
    let mut fixture = Fixture::new(move |ui| shell(ui, &mut shown.borrow_mut()));
    fixture.motion(MotionMode::Off).window(Vec2::new(1440.0, 900.0)).settle();
    fixture
}

fn app() -> (Fixture, Rc<RefCell<State>>) {
    let state = Rc::new(RefCell::new(State::default()));
    open_file(&mut state.borrow_mut(), "Abel-Regular.ttf", ABEL.to_vec(), None);
    (fixture(&state), state)
}

fn texts(fixture: &Fixture) -> Vec<String> {
    fixture.texts().iter().map(|t| t.text.clone()).collect()
}

fn shows(fixture: &Fixture, text: &str) -> bool {
    fixture.texts().iter().any(|t| t.text == text)
}

fn click(fixture: &mut Fixture, label: &str) {
    let target = fixture.by_label(label).unwrap_or_else(|| panic!("no {label:?} in {:?}", texts(fixture)));
    fixture.click(&target).settle();
}

fn type_into(fixture: &mut Fixture, label: &str, text: &str) {
    click(fixture, label);
    fixture.key(Key::A, Modifiers::COMMAND).type_text(text).key(Key::Enter, Modifiers::NONE).settle();
}

#[test]
fn without_a_font_the_empty_state_asks_for_one() {
    let state = Rc::new(RefCell::new(State::default()));
    let f = fixture(&state);
    assert!(shows(&f, "Choose a font"), "{:?}", texts(&f));
    assert!(!texts(&f).iter().any(|t| t.ends_with("glyphs")));
    fire(&mut state.borrow_mut(), AppCommand::Export);
    assert_eq!(state.borrow().ask, None);
    fire(&mut state.borrow_mut(), AppCommand::Open);
    assert_eq!(state.borrow().ask, Some(Purpose::Open));
}

#[test]
fn a_font_is_baked_and_counted() {
    let (f, _) = app();
    for text in ["96 glyphs", "1 page · 1024×256", "285 kerning pairs", "font.png  1024×256"] {
        assert!(shows(&f, text), "{text:?} in {:?}", texts(&f));
    }
}

#[test]
fn a_typed_size_is_one_undoable_step() {
    let (mut f, state) = app();
    type_into(&mut f, "Size", "32");
    assert_eq!(state.borrow().doc.settings().recipe.font.size, 32.0);
    assert!(shows(&f, "font.png  512×256"), "{:?}", texts(&f));
    fire(&mut state.borrow_mut(), AppCommand::Undo);
    f.settle();
    assert_eq!(state.borrow().doc.settings().recipe.font.size, 64.0);
    assert!(shows(&f, "font.png  1024×256"));
}

#[test]
fn an_edit_asks_for_the_frame_that_shows_it() {
    let (mut f, state) = app();
    f.window(Vec2::new(1440.0, 2400.0)).settle();
    let kerning = f.by_label("Kerning").unwrap();
    f.press(&kerning).release(&kerning);
    assert!(!state.borrow().doc.settings().bake.kerning);
    assert_eq!(f.repaint_delay(), Some(std::time::Duration::ZERO));
    f.frame(Vec::new());
    assert!(shows(&f, "0 kerning pairs"), "{:?}", texts(&f));
}

#[test]
fn layers_are_added_moved_and_named_by_role() {
    let (mut f, state) = app();
    assert_eq!(state.borrow().layer, Some(0));
    click(&mut f, "New layer");
    assert_eq!(state.borrow().doc.settings().recipe.layers.len(), 2);
    assert_eq!(state.borrow().layer, Some(1));
    click(&mut f, "Move down");
    assert_eq!(state.borrow().layer, Some(0));
    assert!(shows(&f, "Layer 1"), "{:?}", texts(&f));
    click(&mut f, "Delete layer");
    assert_eq!(state.borrow().doc.settings().recipe.layers.len(), 1);
    fire(&mut state.borrow_mut(), AppCommand::Undo);
    f.settle();
    assert_eq!(state.borrow().doc.settings().recipe.layers.len(), 2);
}

#[test]
fn a_layer_opens_under_its_band_and_hides_from_it() {
    let (mut f, state) = app();
    click(&mut f, "New layer");
    assert_eq!(state.borrow().layer, Some(1));
    click(&mut f, "Layer 1");
    assert_eq!(state.borrow().layer, Some(0));
    let mut band = f.by_label("Layer 1").unwrap();
    band.rect.max.y = band.rect.min.y + 16.0;
    f.click(&band).settle();
    assert_eq!(state.borrow().layer, None);
    assert!(f.by_label("Layer name").is_none(), "{:?}", texts(&f));
    let before = state.borrow().doc.settings().recipe.layers.clone();
    click(&mut f, "Visible");
    assert!(!state.borrow().doc.settings().recipe.layers[1].visible);
    assert!(state.borrow().doc.settings().recipe.layers[0].visible);
    fire(&mut state.borrow_mut(), AppCommand::Undo);
    f.settle();
    assert_eq!(state.borrow().doc.settings().recipe.layers, before);
}

#[test]
fn a_colour_well_opens_a_picker_that_edits_the_fill() {
    let (mut f, state) = app();
    let before = state.borrow().doc.settings().recipe.layers[0].fill.clone();
    click(&mut f, "Fill color");
    assert!(f.by_label("Saturation and brightness").is_some(), "{:?}", texts(&f));
    type_into(&mut f, "Hex color", "FF0000");
    assert_eq!(state.borrow().doc.settings().recipe.layers[0].fill, Some(Paint::Color("#ff0000".into())));
    fire(&mut state.borrow_mut(), AppCommand::Undo);
    f.settle();
    assert_eq!(state.borrow().doc.settings().recipe.layers[0].fill, before);
}

#[test]
fn the_hue_strip_holds_its_hue_for_the_area_on_a_white_fill() {
    let (mut f, state) = app();
    click(&mut f, "Fill color");
    let strip = f.by_label("Hue").unwrap();
    f.click_at(strip.rect.center()).settle();
    let area = f.by_label("Saturation and brightness").unwrap();
    f.click_at(area.rect.center()).settle();
    let fill = state.borrow().doc.settings().recipe.layers[0].fill.clone();
    let Some(Paint::Color(hex)) = fill else { panic!("{fill:?}") };
    let [r, g, b, _] = Rgba::from_hex(&hex).unwrap().0;
    assert!(g > r && b > r, "a cyan from the middle of the strip, not red: {hex}");
}

#[test]
fn a_character_style_takes_characters_and_a_typeface() {
    let (mut f, state) = app();
    open_file(&mut state.borrow_mut(), "ABeeZee-Regular.ttf", ABEEZEE.to_vec(), None);
    f.settle();
    click(&mut f, "New character style");
    assert!(state.borrow().style.is_some());
    assert!(shows(&f, "Picks go to: (no characters)"), "{:?}", texts(&f));
    type_into(&mut f, "Characters", "0123");
    click(&mut f, "ABeeZee Regular");
    let s = state.borrow();
    let style = &s.doc.settings().overrides[0];
    assert_eq!(style.chars, "0123");
    let key = style.font.clone().unwrap();
    assert_eq!(s.doc.font(&key).map(|font| font.postscript_name.as_str()), Some("ABeeZee-Regular"));
    assert_eq!(s.doc.main_font().map(|font| font.postscript_name.as_str()), Some("Abel-Regular"));
}

#[test]
fn a_charset_with_nothing_drawable_says_so() {
    let (mut f, state) = app();
    {
        let mut s = state.borrow_mut();
        let mut next = s.doc.snapshot().clone();
        next.settings.charset.presets.clear();
        next.settings.charset.separators = false;
        next.settings.charset.digits = false;
        s.change(next);
    }
    f.window(Vec2::new(1440.0, 2800.0)).settle();
    assert!(shows(&f, "None of the selected characters are in this font."), "{:?}", texts(&f));
    click(&mut f, "Cyrillic");
    assert_eq!(state.borrow().doc.settings().charset.presets, [Preset::Cyrillic]);
    assert!(shows(&f, "None of the selected characters are in this font."));
}

#[test]
fn export_holds_the_description_and_its_pages() {
    let (_, state) = app();
    let zip = export_zip(&state.borrow()).unwrap();
    let archive = Archive::open(&zip, Limits { max_entries: 16, max_total_bytes: 64 << 20 }).unwrap();
    assert_eq!(archive.names().map(|name| name.into_owned()).collect::<Vec<_>>(), ["font.xml", "font.png"]);
}

#[test]
fn a_saved_document_opens_as_it_was() {
    let (mut f, state) = app();
    type_into(&mut f, "Size", "48");
    let path = std::env::temp_dir().join(format!("bitmapfontcraft-screen-{}.bfcraft", std::process::id()));
    save_to(&mut state.borrow_mut(), path.clone());
    f.settle();
    assert!(shows(&f, &format!("Saved {}", path.file_name().unwrap().to_string_lossy())), "{:?}", texts(&f));
    assert!(!state.borrow().doc.unsaved());

    let mut reopened = State::default();
    open_file(&mut reopened, "x.bfcraft", std::fs::read(&path).unwrap(), Some(path.clone()));
    let _ = std::fs::remove_file(&path);
    assert_eq!(reopened.doc.settings(), state.borrow().doc.settings());
    assert_eq!(reopened.doc.main_font().map(|font| font.postscript_name.as_str()), Some("Abel-Regular"));
    assert_eq!(reopened.doc.path.as_deref(), Some(path.as_path()));
}

#[test]
fn the_preview_zooms_in_and_out_and_fits() {
    let (mut f, state) = app();
    let fitted = state.borrow().fitted;
    let fit_width = f.by_label("font.png").unwrap().rect.width();
    assert!(fit_width > 500.0, "a fitted page takes the body's width: {fit_width}");
    let zoom_by = |f: &mut Fixture, command: AppCommand| {
        fire(&mut state.borrow_mut(), command);
        f.settle();
    };
    zoom_by(&mut f, AppCommand::ZoomIn);
    let zoom = state.borrow().zoom.unwrap();
    assert!(zoom > fitted, "{zoom} after {fitted}");
    assert!(shows(&f, &format!("{:.0}%", zoom * 100.0)), "{:?}", texts(&f));
    zoom_by(&mut f, AppCommand::ZoomIn);
    assert!(f.by_label("font.png").unwrap().rect.width() > fit_width * 1.3);
    zoom_by(&mut f, AppCommand::ZoomActual);
    assert_eq!(state.borrow().zoom, Some(1.0));
    zoom_by(&mut f, AppCommand::ZoomOut);
    assert_eq!(state.borrow().zoom, Some(0.67));
    click(&mut f, "Fit");
    assert_eq!(state.borrow().zoom, None);
    assert!((f.by_label("font.png").unwrap().rect.width() - fit_width).abs() < 1.0);
}

#[test]
fn a_zoomed_page_keeps_crisp_texels_and_averages_when_reduced() {
    use bitmapfontcraft_core::image::Page;
    let page = Page { width: 2, height: 1, rgba: vec![255, 0, 0, 255, 0, 0, 255, 255] };
    let big = super::scaled(&page, 2.0);
    assert_eq!(big.size, [4, 2]);
    assert_eq!(big.pixels[1].r(), 255);
    assert_eq!(big.pixels[2].b(), 255);
    let small = super::scaled(&page, 0.5);
    assert_eq!(small.size, [1, 1]);
    assert_eq!((small.pixels[0].r(), small.pixels[0].b()), (127, 127));
}

#[test]
fn a_layer_says_when_its_blend_or_fill_cannot_show() {
    let (mut f, state) = app();
    f.window(Vec2::new(1440.0, 2400.0)).settle();
    let bottom = "The bottom layer has nothing under it to blend with.";
    let covered = "This fill is hidden under Face, an opaque layer above it in the same place.";
    assert!(shows(&f, bottom), "{:?}", texts(&f));
    click(&mut f, "New layer");
    assert!(!shows(&f, bottom) && !shows(&f, covered), "{:?}", texts(&f));
    click(&mut f, "Layer 1");
    assert_eq!(state.borrow().layer, Some(0));
    assert!(shows(&f, bottom) && shows(&f, covered), "{:?}", texts(&f));
    let mut next = state.borrow().doc.snapshot().clone();
    next.settings.recipe.layers[1].fill = Some(Paint::Color("#ffffff80".into()));
    state.borrow_mut().change(next);
    f.settle();
    assert!(!shows(&f, covered), "{:?}", texts(&f));
}
