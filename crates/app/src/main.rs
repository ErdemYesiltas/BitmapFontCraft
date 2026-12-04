mod commands;
mod doc;
mod history;
mod panels;
mod prefs;
mod words;

use bitmapfontcraft_core::document::{EXTENSION, WARN_BYTES, read_document};
use bitmapfontcraft_core::export::export_files;
use bitmapfontcraft_core::font::FONT_EXTENSIONS;
use bitmapfontcraft_core::generate::{GenerateError, Generated, generate};
use bitmapfontcraft_core::image::Page;
use bitmapfontcraft_core::preview::render_text;
use bitmapfontcraft_core::settings::Override;
use commands::AppCommand;
use craft::behavior::IconId;
use craft::behavior::placement::Defaults;
use craft::host::{AppInfo, Host, PickId, PickRequest, Picked, Wake};
use craft::i18n::{I18n, Lang};
use craft::settings::{Location, SettingsStore};
use craft::theme::variant::Tone;
use craft::ui::bars::{Bar, BarKind};
use craft::ui::buttons::{Button, IconButton};
use craft::ui::contract::{Bind, BodyCx, CommandSet as _, Entry, Gap, Pad, Props as _, Scroll, Show as _, ShowContainer as _, Sizing};
use craft::ui::display::{Divider, Picture, PictureSize, Shade, Text};
use craft::ui::layout_components::Stack;
use craft::ui::list::ThumbAspect;
use craft::ui::notices::{Notice, NoticeAction, NoticeIcon, NoticeLayout};
use craft::ui::pickers::Select;
use craft::ui::primitives::Revision;
use craft::ui::runtime::env::{Env, Label, RootEnv, WindowKey};
use craft::ui::runtime::frame::{FrameInput, FrameOutput};
use craft::ui::shell::app::{AppSpec, ShellApp, run};
use craft::ui::shell::embed::CloseDecision;
use craft::ui::shell::{AppShell, Slot, SlotSize};
use craft::ui::style::Variant;
use craft::ui::text::TextField;
use doc::{Doc, Snapshot};
use prefs::Prefs;
use raw_window_handle::{DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use words::Words;

include!(concat!(env!("OUT_DIR"), "/craft_i18n.rs"));

const INFO: AppInfo = AppInfo { id: "bitmapfontcraft", name: "BitmapFontCraft", version: env!("CARGO_PKG_VERSION") };

const SAMPLES: [&str; 6] = ["Hello World 0123456789", "1,234.50 €", "0123456789", "ŞĞİ ÀÉÕ Ñ", "ЖЁЯ ΩΣ", "The quick brown fox"];

/// No parent window: the macOS Open panels stand on their own.
struct NoWindow;

impl HasWindowHandle for NoWindow {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        Err(HandleError::Unavailable)
    }
}

impl HasDisplayHandle for NoWindow {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Err(HandleError::Unavailable)
    }
}

/// The last thing the status bar reports.
enum Message {
    Saved(String),
    Large,
    Exported(String),
    Failed(Failure),
}

enum Failure {
    Open(String, String),
    Save(String),
    Export(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Purpose {
    Open,
    Save,
    Export,
}

/// The bitmap font made from the document at `revision`, and the preview text set with it.
#[derive(Default)]
struct Baked {
    revision: Option<u64>,
    result: Option<Result<Generated, GenerateError>>,
    ms: f64,
    text: Option<(String, Option<Page>)>,
}

pub struct State {
    doc: Doc,
    preview_text: String,
    /// The open layer of the layers being edited (the main ones, or the picked style's own); `None` shows them all closed.
    layer: Option<usize>,
    /// The id of the picked character style; `None` edits the main style.
    style: Option<String>,
    fonts_query: String,
    baked: Baked,
    /// The preview's scale, one texel to `zoom` device pixels; `None` fits the pictures to the body's width.
    zoom: Option<f32>,
    /// The scale the fitted preview shows at, where zooming from a fitted preview starts.
    fitted: f32,
    message: Option<Message>,
    ask: Option<Purpose>,
    pick: Option<(PickId, Purpose)>,
    /// A document just opened or saved, for the recent list.
    touched: Option<PathBuf>,
    /// The next change is a step of its own (adding or deleting a layer), not merged with the last.
    step: Option<&'static str>,
    ui_language: String,
    ui_languages: Vec<(String, String)>,
}

impl Default for State {
    fn default() -> Self {
        State {
            doc: Doc::default(),
            preview_text: SAMPLES[0].into(),
            layer: None,
            style: None,
            fonts_query: String::new(),
            baked: Baked::default(),
            zoom: None,
            fitted: 1.0,
            message: None,
            ask: None,
            pick: None,
            touched: None,
            step: None,
            ui_language: String::new(),
            ui_languages: Vec::new(),
        }
    }
}

impl State {
    /// Writes `next` into the document; an invalid value is left out.
    fn change(&mut self, next: Snapshot) {
        let label = match self.step.take() {
            Some(step) => format!("{step} {}", self.doc.revision()),
            None => change_label(self.doc.snapshot(), &next).to_owned(),
        };
        let _ = self.doc.edit(next, &label);
    }

    fn picked_style(&self) -> Option<&Override> {
        let id = self.style.as_deref()?;
        self.doc.settings().overrides.iter().find(|style| style.id == id)
    }
}

/// Which part of the document changed, so a burst of edits to one part is one undo step.
fn change_label(before: &Snapshot, after: &Snapshot) -> &'static str {
    let (a, b) = (&before.settings, &after.settings);
    if before.main != after.main {
        "typeface"
    } else if a.recipe.font != b.recipe.font || a.recipe.gradient_box != b.recipe.gradient_box {
        "character"
    } else if a.recipe.layers != b.recipe.layers {
        "layers"
    } else if a.overrides != b.overrides {
        "styles"
    } else if a.effects != b.effects {
        "effects"
    } else if a.charset != b.charset {
        "charset"
    } else {
        "export"
    }
}

struct App {
    state: State,
    root: RootEnv,
    host: Arc<Host>,
    i18n: Arc<I18n>,
    prefs: SettingsStore<Prefs>,
    panels: craft::dialogs::service::FilePanels,
}

fn lang_of(i18n: &I18n, code: &str) -> Lang {
    if code.is_empty() { i18n.system_lang() } else { i18n.from_code(code).unwrap_or(Lang::EN) }
}

impl App {
    fn new(ctx: &craft::egui::Context, start: Vec<PathBuf>) -> Self {
        let wake_ctx = ctx.clone();
        let (files, panels) = craft::dialogs::service::FileService::new(Wake::new(move || wake_ctx.request_repaint()));
        let (i18n, problems) = I18n::new(CRAFT_I18N, CRAFT_I18N_OFFERED);
        for p in problems {
            eprintln!("translations: {p}");
        }
        let i18n = Arc::new(i18n);
        let (prefs, _) = SettingsStore::<Prefs>::open(Location::Auto);
        let host = Host::builder(INFO).i18n(Arc::clone(&i18n)).lang(lang_of(&i18n, &prefs.get().language)).files(Arc::new(files)).build();
        host.clone().install(ctx);
        let mut state = State {
            ui_language: prefs.get().language.clone(),
            ui_languages: i18n.languages().into_iter().map(|l| (i18n.code(l).to_owned(), i18n.name(l).to_owned())).collect(),
            ..State::default()
        };
        open_paths(&mut state, start);
        App { state, root: RootEnv::default(), host: Arc::new(host), i18n, prefs, panels }
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

fn open_paths(s: &mut State, paths: Vec<PathBuf>) {
    for path in paths {
        match std::fs::read(&path) {
            Ok(bytes) => open_file(s, &file_name(&path), bytes, Some(path)),
            Err(e) => s.message = Some(Message::Failed(Failure::Open(file_name(&path), e.to_string()))),
        }
    }
}

/// Opens a `.bfcraft` document in place of the open one, or adds a font file's faces; the first
/// typeface added to a document without one becomes its main typeface.
fn open_file(s: &mut State, name: &str, bytes: Vec<u8>, path: Option<PathBuf>) {
    let failed = |s: &mut State, reason: String| s.message = Some(Message::Failed(Failure::Open(name.to_owned(), reason)));
    if name.to_lowercase().ends_with(&format!(".{EXTENSION}")) {
        let opened = String::from_utf8(bytes).map_err(|e| e.to_string()).and_then(|json| read_document(&json).map_err(|e| e.to_string()));
        match opened {
            Ok(opened) => {
                s.preview_text.clone_from(&opened.preview_text);
                s.doc = Doc::opened(opened, path.clone());
                s.layer = Some(usize::MAX);
                s.style = None;
                s.message = None;
                s.touched = path;
            }
            Err(reason) => failed(s, reason),
        }
        return;
    }
    match s.doc.add_file(name, bytes) {
        Ok(keys) => {
            if s.doc.snapshot().main.is_none()
                && let Some(first) = keys.first()
            {
                let next = Snapshot { main: Some(first.clone()), ..s.doc.snapshot().clone() };
                s.change(next);
                s.layer = Some(usize::MAX);
            }
        }
        Err(e) => failed(s, e.to_string()),
    }
}

/// A typeface picked in the Fonts panel: the picked style's, else the main one.
fn pick_font(s: &mut State, key: &str) {
    let mut next = s.doc.snapshot().clone();
    match s.style.clone() {
        Some(id) => {
            if let Some(style) = next.settings.overrides.iter_mut().find(|style| style.id == id) {
                style.font = Some(key.to_owned());
            }
        }
        None => next.main = Some(key.to_owned()),
    }
    s.step = Some("typeface");
    s.change(next);
}

/// Generates again when the document changed since the last time, and sets the preview text.
fn bake(s: &mut State) {
    let revision = s.doc.revision();
    if s.baked.revision != Some(revision) {
        let started = Instant::now();
        s.baked.result = s.doc.main_font().map(|main| generate(main, s.doc.settings(), &s.doc.font_map()));
        s.baked.ms = started.elapsed().as_secs_f64() * 1000.0;
        s.baked.revision = Some(revision);
        s.baked.text = None;
    }
    if s.baked.text.as_ref().is_none_or(|(text, _)| *text != s.preview_text) {
        let page = match &s.baked.result {
            Some(Ok(generated)) => render_text(generated, &s.preview_text),
            _ => None,
        };
        s.baked.text = Some((s.preview_text.clone(), page));
    }
}

fn generated(s: &State) -> Option<&Generated> {
    s.baked.result.as_ref().and_then(|result| result.as_ref().ok())
}

/// The export as a ZIP: the BMFont description and its PNG pages.
fn export_zip(s: &State) -> Result<Vec<u8>, String> {
    let generated = generated(s).ok_or_else(|| "nothing generated".to_owned())?;
    let files = export_files(&s.doc.settings().name, generated, s.doc.settings().bake.format).map_err(|e| e.to_string())?;
    let mut zip = craft::zip::Writer::new();
    for (name, bytes) in &files {
        zip.add(name, bytes, craft::zip::Compression::Deflated).map_err(|e| e.to_string())?;
    }
    zip.finish().map_err(|e| e.to_string())
}

fn export_to(s: &mut State, path: &Path) {
    let written = export_zip(s).and_then(|zip| std::fs::write(path, zip).map_err(|e| e.to_string()));
    s.message = Some(match written {
        Ok(()) => Message::Exported(file_name(path)),
        Err(reason) => Message::Failed(Failure::Export(reason)),
    });
}

fn save_to(s: &mut State, path: PathBuf) {
    let Some(written) = s.doc.write(&s.preview_text) else { return };
    let result = written.map_err(|e| e.to_string()).and_then(|json| std::fs::write(&path, &json).map(|()| json.len()).map_err(|e| e.to_string()));
    s.message = Some(match result {
        Ok(bytes) => {
            let name = file_name(&path);
            s.doc.mark_saved(path.clone());
            s.touched = Some(path);
            if bytes > WARN_BYTES { Message::Large } else { Message::Saved(name) }
        }
        Err(reason) => Message::Failed(Failure::Save(reason)),
    });
}

fn fire(s: &mut State, command: AppCommand) {
    match command {
        AppCommand::Open => s.ask = Some(Purpose::Open),
        AppCommand::Save => match s.doc.path.clone() {
            Some(path) if s.doc.main_font().is_some() => save_to(s, path),
            _ => fire(s, AppCommand::SaveAs),
        },
        AppCommand::SaveAs => {
            if s.doc.main_font().is_some() {
                s.ask = Some(Purpose::Save);
            }
        }
        AppCommand::Export => {
            if generated(s).is_some() {
                s.ask = Some(Purpose::Export);
            }
        }
        AppCommand::Undo => s.doc.undo(),
        AppCommand::Redo => s.doc.redo(),
        AppCommand::ZoomIn => {
            let now = s.zoom.unwrap_or(s.fitted);
            s.zoom = Some(ZOOMS.iter().copied().find(|z| *z > now * 1.01).unwrap_or(MAX_ZOOM));
        }
        AppCommand::ZoomOut => {
            let now = s.zoom.unwrap_or(s.fitted);
            s.zoom = Some(ZOOMS.iter().rev().copied().find(|z| *z < now / 1.01).unwrap_or(MIN_ZOOM));
        }
        AppCommand::ZoomFit => s.zoom = None,
        AppCommand::ZoomActual => s.zoom = Some(1.0),
    }
}

impl ShellApp for App {
    fn frame_input(&mut self) -> FrameInput {
        FrameInput::new(self.root.clone()).host(Arc::clone(&self.host))
    }

    fn output(&mut self, output: FrameOutput) {
        for fired in output.fired {
            if let Some(c) = AppCommand::from_ref(&fired.command) {
                fire(&mut self.state, c);
            }
        }
    }

    fn logic(&mut self, ctx: &craft::egui::Context) {
        let s = &mut self.state;
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        for file in dropped {
            let path = file.path().to_path_buf();
            match file.bytes() {
                Ok(bytes) => open_file(s, &file_name(&path), bytes, Some(path).filter(|p| p.is_absolute())),
                Err(reason) => s.message = Some(Message::Failed(Failure::Open(file_name(&path), reason))),
            }
        }
        if let Some(path) = s.touched.take() {
            self.prefs.update(|p| p.opened(&path));
        }
        if s.ui_language != self.prefs.get().language {
            let code = s.ui_language.clone();
            self.prefs.update(|p| p.language.clone_from(&code));
            let host = self.host.with_lang(lang_of(&self.i18n, &code));
            host.clone().install(ctx);
            self.host = Arc::new(host);
        }
        let _ = self.prefs.tick(Instant::now());
        if s.pick.is_none()
            && let Some(purpose) = s.ask.take()
        {
            let w = self.host.words().set::<Words>();
            let name = s.doc.settings().name.clone();
            let request = match purpose {
                Purpose::Open => {
                    let mut extensions: Vec<&str> = FONT_EXTENSIONS.to_vec();
                    extensions.push(EXTENSION);
                    PickRequest::open_many("open").title(w.open_title.as_str().to_owned()).filter(w.font_files.as_str().to_owned(), &extensions)
                }
                Purpose::Save => PickRequest::save("document")
                    .title(w.save_title.as_str().to_owned())
                    .file_name(format!("{name}.{EXTENSION}"))
                    .filter("BitmapFontCraft", &[EXTENSION]),
                Purpose::Export => {
                    PickRequest::save("export").title(w.export_title.as_str().to_owned()).file_name(format!("{name}.zip")).filter("ZIP", &["zip"])
                }
            };
            s.pick = Some((self.host.files().pick(request), purpose));
        }
        if let Some((id, purpose)) = s.pick
            && let Some(answer) = self.host.files().take_answer(id)
        {
            s.pick = None;
            match (answer, purpose) {
                (Picked::Paths(paths), Purpose::Open) => open_paths(s, paths),
                (Picked::Contents(files), Purpose::Open) => {
                    for (name, bytes) in files {
                        open_file(s, &name, bytes, None);
                    }
                }
                (Picked::Paths(paths), Purpose::Save) => {
                    if let Some(path) = paths.into_iter().next() {
                        save_to(s, path);
                    }
                }
                (Picked::Paths(paths), Purpose::Export) => {
                    if let Some(path) = paths.into_iter().next() {
                        export_to(s, &path);
                    }
                }
                (Picked::Unavailable(why) | Picked::Failed(why), _) => s.message = Some(Message::Failed(Failure::Save(why))),
                _ => {}
            }
        }
    }

    fn close_requested(&mut self) -> CloseDecision {
        if let Err(e) = self.prefs.flush() {
            eprintln!("settings: {e}");
        }
        CloseDecision::Close
    }

    fn ui(&mut self, ui: &mut craft::egui::Ui) {
        shell(ui, &mut self.state);
        self.panels.pump(None::<&NoWindow>);
    }
}

fn shell(ui: &mut craft::egui::Ui, state: &mut State) {
    bake(state);
    AppShell::new(WindowKey::main())
        .window_title("BitmapFontCraft")
        .options_bar(true, |_| None, |ui, _, s: &mut State| toolbar(ui, s))
        .start(Slot::new("fonts").size(SlotSize::Content).label("Fonts"), |_| None, |ui, _, s: &mut State| panels::fonts_column(ui, s))
        .end(Slot::new("properties").size(SlotSize::Content).label("Properties"), |_| None, |ui, _, s: &mut State| panels::properties(ui, s))
        .status(true, |_| None, |ui, _, s: &mut State| status_bar(ui, s))
        .body_label("Preview")
        .body(|ui, cx, s: &mut State| body(ui, cx, s))
        .show(ui, state);
    let stale = state.baked.revision != Some(state.doc.revision()) || state.baked.text.as_ref().is_none_or(|(text, _)| *text != state.preview_text);
    if stale {
        ui.ctx().request_repaint();
    }
}

fn toolbar(ui: &mut craft::egui::Ui, s: &mut State) {
    let w = Env::of(ui).words::<Words>();
    let has_font = s.doc.main_font().is_some();
    let can_export = generated(s).is_some();
    let mut sample = String::new();
    let mut samples = vec![Entry::new(String::new(), w.samples.clone())];
    samples.extend(SAMPLES.iter().map(|text| Entry::new((*text).to_owned(), (*text).to_owned())));
    let mut interface = vec![Entry::new(String::new(), w.system.clone())];
    interface.extend(s.ui_languages.iter().map(|(code, name)| Entry::new(code.clone(), name.clone())));
    let mut export = false;
    let _ = Bar::new("Tools", BarKind::Options)
        .trailing(|ui, _| {
            if has_font {
                TextField::new(w.preview_text.clone(), Bind::bound(&mut s.preview_text)).show(ui);
                Select::new(w.samples.clone(), Bind::bound(&mut sample), &samples).show(ui);
                Divider::vertical().show(ui);
            }
            Select::new(w.interface.clone(), Bind::bound(&mut s.ui_language), &interface).show(ui);
        })
        .show(ui, |ui, _| {
            IconButton::command(IconId::new("folder_open"), AppCommand::Open).show(ui);
            IconButton::command(IconId::new("save"), AppCommand::Save).enabled(has_font).show(ui);
            Divider::vertical().show(ui);
            IconButton::command(IconId::new("undo"), AppCommand::Undo).enabled(s.doc.can_undo()).show(ui);
            IconButton::command(IconId::new("redo"), AppCommand::Redo).enabled(s.doc.can_redo()).show(ui);
            Divider::vertical().show(ui);
            export = Button::new(w.export_zip.clone()).variant(Variant::PRIMARY).enabled(can_export).show(ui).clicked();
        });
    if !sample.is_empty() {
        s.preview_text = sample;
    }
    if export {
        fire(s, AppCommand::Export);
    }
}

fn error_text(w: &Words, error: GenerateError) -> Label {
    match error {
        GenerateError::Empty => w.error_empty.clone(),
        GenerateError::GlyphTooLarge => w.error_glyph_too_large.clone(),
        GenerateError::AtlasFull => w.error_atlas_full.clone(),
        GenerateError::Unreadable => w.error_unreadable.clone(),
    }
}

const ZOOMS: [f32; 13] = [0.25, 0.33, 0.5, 0.67, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0, 16.0];
const MIN_ZOOM: f32 = 0.1;
const MAX_ZOOM: f32 = 16.0;
/// The longest side, in texels, of a zoomed picture.
const MAX_SIDE: usize = 8192;

fn hash_key(value: &impl std::hash::Hash) -> u64 {
    use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
    BuildHasherDefault::<DefaultHasher>::default().hash_one(value)
}

fn color_image(page: &Page) -> craft::egui::ColorImage {
    craft::egui::ColorImage::from_rgba_unmultiplied([page.width as usize, page.height as usize], &page.rgba)
}

fn body(ui: &mut craft::egui::Ui, _cx: &mut BodyCx<'_>, s: &mut State) {
    let w = Env::of(ui).words::<Words>();
    if s.doc.main_font().is_none() {
        let shown = Notice::new(Tone::Neutral, w.empty_body.clone())
            .layout(NoticeLayout::Centred)
            .title(w.empty_title.clone())
            .icon(NoticeIcon::Custom(IconId::new("folder").into()))
            .action(NoticeAction::new(w.open.clone()).default_action())
            .sizing(Sizing::Fill)
            .show(ui);
        if shown.action == Some(0) {
            fire(s, AppCommand::Open);
        }
        return;
    }
    // The pictures show what was baked: a column shown before the body may have changed the document since.
    let revision = s.baked.revision;
    let room = ui.available_width() - 64.0;
    let points = ui.ctx().pixels_per_point();
    if ui.rect_contains_pointer(ui.max_rect()) {
        let pinch = ui.input(|input| input.zoom_delta());
        if pinch != 1.0 {
            s.zoom = Some((s.zoom.unwrap_or(s.fitted) * pinch).clamp(MIN_ZOOM, MAX_ZOOM));
        }
    }
    if let Some(Ok(generated)) = &s.baked.result {
        let widest =
            generated.pages.iter().chain(s.baked.text.as_ref().and_then(|(_, page)| page.as_ref())).map(|page| page.width).max().unwrap_or(1);
        s.fitted = (room * points / widest.max(1) as f32).min(1.0);
    }
    let zoom = s.zoom;
    let extent = |page: &Page| match zoom {
        None if page.width as f32 / points > room => PictureSize::Fill,
        _ => PictureSize::DevicePixels,
    };
    let picture_revision = |page: &Page, what: &str| Revision::new(hash_key(&(revision, what, zoom.map(f32::to_bits), page.width, page.height)));
    let column = || if zoom.is_none() { Stack::new().fill_width().gap(Gap::Row) } else { Stack::new().gap(Gap::Row) };
    let image = |page: &Page| match zoom {
        Some(zoom) => scaled(page, zoom),
        None => color_image(page),
    };
    Stack::new().fill().pad(Pad::Page).gap(Gap::Section).scroll(if zoom.is_some() { Scroll::both() } else { Scroll::vertical() }).show(
        ui,
        |ui, _| match &s.baked.result {
            Some(Err(error)) => {
                Notice::new(Tone::Bad, error_text(&w, *error)).layout(NoticeLayout::Centred).show(ui);
            }
            Some(Ok(generated)) => {
                if let Some((text, Some(page))) = &s.baked.text {
                    column().show(ui, |ui, _| {
                        panels::caption(ui, w.preview.clone());
                        let made = || image(page);
                        Picture::new(w.preview.clone(), hash_key(&"text"), &made)
                            .revision(picture_revision(page, text))
                            .aspect(ThumbAspect::from_ratio(page.width as f32 / page.height.max(1) as f32))
                            .extent(extent(page))
                            .checker(false)
                            .show(ui);
                    });
                }
                for (index, page) in generated.pages.iter().enumerate() {
                    let file = generated.data.pages.get(index).map(|f| f.file.clone()).unwrap_or_default();
                    let (width, height) = (page.width.to_string(), page.height.to_string());
                    column().show(ui, |ui, _| {
                        Text::new(w.page_caption.fill(&[("file", &file), ("width", &width), ("height", &height)])).shade(Shade::Muted).show(ui);
                        let made = || image(page);
                        Picture::new(file.clone(), hash_key(&("page", index)), &made)
                            .revision(picture_revision(page, "page"))
                            .aspect(ThumbAspect::from_ratio(page.width as f32 / page.height.max(1) as f32))
                            .extent(extent(page))
                            .show(ui);
                    });
                }
            }
            None => {}
        },
    );
}

/// `page` at `zoom` device pixels a texel: whole texels as crisp squares when enlarged, each target pixel the average
/// of the texels under it when reduced. The longest side stays within `MAX_SIDE`.
fn scaled(page: &Page, zoom: f32) -> craft::egui::ColorImage {
    let (w, h) = (page.width as usize, page.height as usize);
    let zoom = zoom.min(MAX_SIDE as f32 / w.max(h).max(1) as f32);
    let (tw, th) = (((w as f32 * zoom).round() as usize).max(1), ((h as f32 * zoom).round() as usize).max(1));
    let mut rgba = vec![0u8; tw * th * 4];
    for ty in 0..th {
        let (y0, y1) = (ty * h / th, ((ty + 1) * h).div_ceil(th).max(ty * h / th + 1));
        for tx in 0..tw {
            let (x0, x1) = (tx * w / tw, ((tx + 1) * w).div_ceil(tw).max(tx * w / tw + 1));
            let mut sum = [0u32; 4];
            for y in y0..y1.min(h) {
                for x in x0..x1.min(w) {
                    let at = (y * w + x) * 4;
                    let alpha = u32::from(page.rgba[at + 3]);
                    for c in 0..3 {
                        sum[c] += u32::from(page.rgba[at + c]) * alpha;
                    }
                    sum[3] += alpha;
                }
            }
            let count = ((y1.min(h) - y0) * (x1.min(w) - x0)) as u32;
            let at = (ty * tw + tx) * 4;
            for c in 0..3 {
                rgba[at + c] = sum[c].checked_div(sum[3]).unwrap_or(0) as u8;
            }
            rgba[at + 3] = sum[3].checked_div(count).unwrap_or(0) as u8;
        }
    }
    craft::egui::ColorImage::from_rgba_unmultiplied([tw, th], &rgba)
}

fn status_bar(ui: &mut craft::egui::Ui, s: &mut State) {
    let env = Env::of(ui);
    let w = env.words::<Words>();
    let count = |n: usize| (n as u64, env.format().integer(n as u64));
    let has_preview = matches!(s.baked.result, Some(Ok(_)));
    let shown_zoom = format!("{:.0}%", s.zoom.unwrap_or(s.fitted) * 100.0);
    let fitted = s.zoom.is_none();
    let mut fit = false;
    let _ = Bar::new("Status", BarKind::Status)
        .trailing(|ui, _| {
            if has_preview {
                IconButton::command(IconId::new("zoom_out"), AppCommand::ZoomOut).show(ui);
                Text::new(shown_zoom.clone()).show(ui);
                IconButton::command(IconId::new("zoom_in"), AppCommand::ZoomIn).show(ui);
                fit = Button::new(w.zoom_fit.clone()).enabled(!fitted).show(ui).clicked();
            }
        })
        .show(ui, |ui, _| {
            if let Some(Ok(generated)) = &s.baked.result {
                let (n, shown) = count(generated.data.chars.len());
                Text::new(w.glyphs.text(n, &shown)).show(ui);
                Divider::vertical().show(ui);
                let (n, shown) = count(generated.pages.len());
                let size = format!("{}×{}", generated.data.common.scale_w, generated.data.common.scale_h);
                Text::new(format!("{} · {size}", w.pages.text(n, &shown))).show(ui);
                Divider::vertical().show(ui);
                let (n, shown) = count(generated.data.kernings.len());
                Text::new(w.kerning_pairs.text(n, &shown)).show(ui);
                Divider::vertical().show(ui);
                Text::new(w.fill_share.fill(&[("percent", &format!("{:.0}", generated.fill * 100.0))])).show(ui);
                if !generated.missing.is_empty() {
                    Divider::vertical().show(ui);
                    let (n, shown) = count(generated.missing.len());
                    Text::new(w.missing.text(n, &shown)).tone(Tone::Warn).show(ui);
                }
                Divider::vertical().show(ui);
                Text::new(w.generated_in.fill(&[("ms", &format!("{:.0}", s.baked.ms))])).shade(Shade::Muted).show(ui);
            }
            if s.doc.unsaved() && s.doc.main_font().is_some() {
                Divider::vertical().show(ui);
                Text::new(w.unsaved.clone()).tone(Tone::Warn).show(ui);
            }
            if let Some(message) = &s.message {
                Divider::vertical().show(ui);
                let (text, tone) = match message {
                    Message::Saved(file) => (w.saved.fill(&[("file", file)]), Tone::Neutral),
                    Message::Exported(file) => (w.exported.fill(&[("file", file)]), Tone::Neutral),
                    Message::Large => (w.large_document.as_str().to_owned(), Tone::Warn),
                    Message::Failed(Failure::Open(file, reason)) => (w.error_open.fill(&[("file", file), ("reason", reason)]), Tone::Bad),
                    Message::Failed(Failure::Save(reason)) => (w.error_save.fill(&[("reason", reason)]), Tone::Bad),
                    Message::Failed(Failure::Export(reason)) => (w.error_export.fill(&[("reason", reason)]), Tone::Bad),
                };
                Text::new(text).tone(tone).show(ui);
            }
        });
    if fit {
        fire(s, AppCommand::ZoomFit);
    }
}

fn main() {
    let start: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let spec = AppSpec::new("bitmapfontcraft", "BitmapFontCraft", Defaults::new([1440.0, 900.0], [960.0, 600.0]));
    if let Err(e) = run(spec, move |ctx| App::new(ctx, start)) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod screen;
