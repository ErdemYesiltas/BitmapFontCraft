//! The side columns: Fonts and Character Styles at the start; Character, Layers, Effects,
//! Character Set and Export at the end. Each column edits a copy of the document's snapshot and
//! hands it back once, so every control is undoable without handling its events.

use super::{State, Words, generated, pick_font};
use crate::doc::Snapshot;
use bitmapfontcraft_core::charset::{hex, parse_ranges};
use bitmapfontcraft_core::font::Embedding;
use bitmapfontcraft_core::kerning::KERNING_LIMIT;
use bitmapfontcraft_core::settings::{
    BitmapSettings, BlendMode, CharsetSettings, CurrencyMode, Effects, Format, Gradient, GradientBox, Layer, LayerRole, MAX_LAYERS, MAX_OVERRIDES,
    MAX_STOPS, Override, PAGE_SIZES, Paint, Preset, Recipe, SUPERSAMPLES, Shadow, Stroke, StrokeAlign, layer_role,
};
use craft::behavior::{IconId, Selection, keyed};
use craft::color_ui::ui::{ColorPopover, PickedColor};
use craft::theme::variant::Tone;
use craft::theme::{Rgba, Srgba};
use craft::ui::buttons::{Button, IconButton};
use craft::ui::choice::{Checkbox, Segmented};
use craft::ui::contract::{
    Bind, Entry, Gap, LabelScheme, LeastWidth, Pad, Props as _, Scroll, SelectMode, Show as _, ShowCollection as _, ShowContainer as _, Sizing,
    WrapWidth,
};
use craft::ui::display::{Shade, Text};
use craft::ui::form::{Field, FieldGroup};
use craft::ui::layout_components::{Row as Line, Stack};
use craft::ui::list::{List, ListRow};
use craft::ui::pickers::Select;
use craft::ui::runtime::env::{Env, Label};
use craft::ui::sections::{HeaderStrength, Section};
use craft::ui::style::TypeRole;
use craft::ui::text::{NumberField, TextField};
use std::ops::RangeInclusive;

type Ui = craft::egui::Ui;

fn number(ui: &mut Ui, label: impl Into<Label>, value: &mut f64, range: RangeInclusive<f64>, step: f64, unit: &str) {
    let label = label.into();
    let mut typed = Some(*value);
    Field::new(label.clone()).show(ui, |ui, _| {
        let field = NumberField::new(label.clone(), Bind::bound(&mut typed)).range(range.clone()).step(step);
        if unit.is_empty() {
            field.show(ui)
        } else {
            field.unit(unit.to_owned()).show(ui)
        };
    });
    if let Some(v) = typed.filter(|v| v.is_finite()) {
        *value = v.clamp(*range.start(), *range.end());
    }
}

/// A share 0–1 shown as a percentage.
fn percent(ui: &mut Ui, label: impl Into<Label>, value: &mut f64) {
    let mut shown = (*value * 100.0).round();
    number(ui, label, &mut shown, 0.0..=100.0, 1.0, "%");
    if (shown - (*value * 100.0).round()).abs() > f64::EPSILON {
        *value = shown / 100.0;
    }
}

fn whole(ui: &mut Ui, label: impl Into<Label>, value: &mut u32, range: RangeInclusive<u32>, unit: &str) {
    let mut shown = f64::from(*value);
    number(ui, label, &mut shown, f64::from(*range.start())..=f64::from(*range.end()), 1.0, unit);
    *value = shown.round() as u32;
}

/// A `#rrggbb[aa]` colour as a well that opens a colour picker, and its hex digits.
fn color(ui: &mut Ui, label: impl Into<Label>, value: &mut String, alpha: bool) {
    let label = label.into();
    let before = Rgba::from_hex(value).unwrap_or(Rgba::rgb(0, 0, 0));
    let mut rgba = before;
    let kept = ui.make_persistent_id(("picked", label.as_str()));
    let mut picked = ui
        .data(|data| data.get_temp::<PickedColor>(kept))
        .filter(|picked| {
            let kept = Rgba::from(picked.color);
            if alpha { kept == before } else { kept.0[..3] == before.0[..3] }
        })
        .unwrap_or_else(|| PickedColor::rgb(Srgba::from(before)));
    let shown = picked.color;
    Field::new(label.clone()).show(ui, |ui, _| {
        Line::new().gap(Gap::Row).show(ui, |ui, _| {
            let _ = ColorPopover::new(label.clone(), Bind::bound(&mut picked)).show(ui);
            TextField::hex(label.clone(), Bind::bound(&mut rgba)).alpha(alpha).show(ui);
        });
    });
    ui.data_mut(|data| data.insert_temp(kept, picked));
    if picked.color != shown {
        rgba = Rgba::from(picked.color);
    }
    let hex = if alpha { rgba.to_hex() } else { Rgba::rgb(rgba.0[0], rgba.0[1], rgba.0[2]).to_hex() };
    if Rgba::from_hex(value) != Rgba::from_hex(&hex) {
        *value = hex;
    }
}

fn check(ui: &mut Ui, label: impl Into<Label>, value: &mut bool) {
    Checkbox::new(Bind::bound(value)).label(label).show(ui);
}

/// Text a capitals role will show: craft upper-cases without the language's rules, so Turkish and
/// Azerbaijani get their dotted capital İ here first.
pub fn dotted_capitals(ui: &Ui, text: &str) -> String {
    let dotted = Env::of(ui).view().host().is_some_and(|host| matches!(host.language_code().split('-').next(), Some("tr" | "az")));
    if dotted { text.replace('i', "İ").to_uppercase() } else { text.to_owned() }
}

pub fn caption(ui: &mut Ui, label: impl Into<Label>) {
    let text = dotted_capitals(ui, label.into().as_str());
    Text::new(text).role(TypeRole::SectionCaption).show(ui);
}

fn hint(ui: &mut Ui, label: impl Into<Label>) {
    Text::new(label).shade(Shade::Muted).sizing(Sizing::FillWidth).show(ui);
}

pub fn fonts_column(ui: &mut Ui, s: &mut State) {
    let w = Env::of(ui).words::<Words>();
    let mut next = s.doc.snapshot().clone();
    let mut picked = None;
    Stack::new()
        .width(LeastWidth::DockColumn)
        .wrap_width(WrapWidth::Column)
        .sizing(Sizing::FillHeight)
        .pad(Pad::Tight)
        .gap(Gap::Stack)
        .scroll(Scroll::vertical())
        .show(ui, |ui, _| {
            Section::new(w.fonts.clone()).show(ui, |ui, _| Stack::new().fill_width().gap(Gap::Stack).show(ui, |ui, _| picked = fonts(ui, s, &w)));
            Section::new(w.char_styles.clone())
                .show(ui, |ui, _| Stack::new().fill_width().gap(Gap::Stack).show(ui, |ui, _| styles(ui, s, &mut next, &w)));
        });
    if next != *s.doc.snapshot() {
        s.change(next);
    }
    if let Some(key) = picked {
        pick_font(s, &key);
    }
}

/// The typefaces added; returns the one picked this pass.
fn fonts(ui: &mut Ui, s: &mut State, w: &Words) -> Option<String> {
    if let Some(style) = s.picked_style() {
        let target = style_label(style, w);
        let mut main = false;
        Line::new().gap(Gap::Row).show(ui, |ui, _| {
            Text::new(w.font_target.fill(&[("style", &target)])).show(ui);
            main = Button::new(w.style_main.clone()).show(ui).clicked();
        });
        if main {
            s.style = None;
        }
    }
    TextField::search(w.search_fonts.clone(), Bind::bound(&mut s.fonts_query)).sizing(Sizing::FillWidth).show(ui);
    caption(ui, w.added_fonts.clone());
    if s.doc.fonts().is_empty() {
        hint(ui, w.fonts_hint.clone());
        return None;
    }
    let needle = s.fonts_query.trim().to_lowercase();
    let rows: Vec<(String, String, String)> = s
        .doc
        .fonts()
        .iter()
        .map(|added| (added.key.clone(), added.font.display_name(), added.font.file_name.clone()))
        .filter(|(_, name, file)| needle.is_empty() || format!("{name} {file}").to_lowercase().contains(&needle))
        .collect();
    let current = match s.picked_style() {
        Some(style) => style.font.clone(),
        None => s.doc.snapshot().main.clone(),
    };
    let mut selection = current.clone().map(Selection::single).unwrap_or_default();
    let items = keyed(&rows, |row: &(String, String, String)| row.0.clone());
    List::<String>::new(w.added_fonts.clone()).natural_height(true).select(SelectMode::Single).selection(Bind::bound(&mut selection)).show_items(
        ui,
        &items,
        &mut |key, _| {
            let row = rows.iter().find(|row| row.0 == *key);
            ListRow::new(row.map(|r| r.1.clone()).unwrap_or_default()).trailing(row.map(|r| r.2.clone()).unwrap_or_default())
        },
    );
    selection.lead.filter(|key| Some(key) != current.as_ref())
}

fn style_label(style: &Override, w: &Words) -> String {
    if let Some(name) = style.name.as_ref().filter(|name| !name.is_empty()) {
        return name.clone();
    }
    let chars: Vec<char> = style.chars.chars().collect();
    match chars.len() {
        0 => w.style_empty.as_str().to_owned(),
        n if n > 14 => format!("{}…", chars[..14].iter().collect::<String>()),
        _ => style.chars.clone(),
    }
}

fn styles(ui: &mut Ui, s: &mut State, next: &mut Snapshot, w: &Words) {
    let overrides = &mut next.settings.overrides;
    let mut add = false;
    let mut delete = false;
    Line::new().gap(Gap::Row).show(ui, |ui, _| {
        add = IconButton::new(IconId::new("plus")).label(w.style_add.clone()).enabled(overrides.len() < MAX_OVERRIDES).show(ui).clicked();
        delete = IconButton::new(IconId::new("trash")).label(w.style_delete.clone()).enabled(s.style.is_some()).show(ui).clicked();
    });
    if add {
        let id = (1..).map(|n| format!("style-{n}")).find(|id| !overrides.iter().any(|style| style.id == *id)).unwrap_or_default();
        overrides.push(Override::new(id.clone(), ""));
        s.style = Some(id);
        s.step = Some("add style");
        s.layer = Some(usize::MAX);
        return;
    }
    if delete {
        overrides.retain(|style| Some(&style.id) != s.style.as_ref());
        s.style = None;
        s.step = Some("delete style");
        return;
    }
    if overrides.is_empty() {
        hint(ui, w.styles_empty.clone());
    }
    let main_name = s.doc.main_font().map(|font| font.display_name()).unwrap_or_else(|| w.main_typeface.as_str().to_owned());
    let font_name = |key: &Option<String>| match key {
        None => main_name.clone(),
        Some(key) => s.doc.font(key).map(|font| font.display_name()).unwrap_or_else(|| w.font_missing.as_str().to_owned()),
    };
    let mut rows: Vec<(String, String, String)> = vec![(String::new(), w.style_main.as_str().to_owned(), font_name(&None))];
    rows.extend(overrides.iter().map(|style| {
        let mut badges = Vec::new();
        if style.font.is_some() {
            badges.push(font_name(&style.font));
        }
        if style.layers.is_some() {
            badges.push(w.style_own_layers.as_str().to_owned());
        }
        if style.scale != 1.0 {
            badges.push(format!("{:.0}%", style.scale * 100.0));
        }
        (style.id.clone(), style_label(style, w), badges.join(" · "))
    }));
    let mut selection = Selection::single(s.style.clone().unwrap_or_default());
    let items = keyed(&rows, |row: &(String, String, String)| row.0.clone());
    List::<String>::new(w.char_styles.clone()).natural_height(true).select(SelectMode::Single).selection(Bind::bound(&mut selection)).show_items(
        ui,
        &items,
        &mut |key, _| {
            let row = rows.iter().find(|row| row.0 == *key);
            ListRow::new(row.map(|r| r.1.clone()).unwrap_or_default()).trailing(row.map(|r| r.2.clone()).unwrap_or_default())
        },
    );
    let picked = selection.lead.filter(|id| !id.is_empty());
    if picked != s.style {
        s.style = picked;
        s.layer = Some(usize::MAX);
    }
    let main_layers = next.settings.recipe.layers.clone();
    let Some(style) = next.settings.overrides.iter_mut().find(|style| Some(&style.id) == s.style.as_ref()) else { return };
    FieldGroup::new(w.char_styles.clone()).labels(LabelScheme::Form).show(ui, |ui, _| {
        Field::new(w.style_chars.clone()).show(ui, |ui, _| {
            TextField::new(w.style_chars.clone(), Bind::bound(&mut style.chars)).placeholder("₺€$ 0123456789").sizing(Sizing::FillWidth).show(ui);
        });
        let mut name = style.name.clone().unwrap_or_default();
        Field::new(w.style_name.clone()).show(ui, |ui, _| {
            TextField::new(w.style_name.clone(), Bind::bound(&mut name)).sizing(Sizing::FillWidth).show(ui);
        });
        style.name = (!name.is_empty()).then_some(name);
        let mut use_main = false;
        Field::new(w.style_font.clone()).show(ui, |ui, _| {
            Line::new().gap(Gap::Row).show(ui, |ui, _| {
                Text::new(font_name(&style.font)).show(ui);
                if style.font.is_some() {
                    use_main = Button::new(w.style_use_main.clone()).show(ui).clicked();
                }
            });
        });
        if use_main {
            style.font = None;
        }
        hint(ui, w.style_font_hint.clone());
        let mut own = style.layers.is_some();
        check(ui, w.style_own_layers.clone(), &mut own);
        if own != style.layers.is_some() {
            style.layers = own.then(|| main_layers.clone());
        }
        hint(ui, w.style_layers_hint.clone());
        let mut scale = (style.scale * 100.0).round();
        number(ui, w.size.clone(), &mut scale, 10.0..=1000.0, 1.0, "%");
        if (scale - (style.scale * 100.0).round()).abs() > f64::EPSILON {
            style.scale = scale / 100.0;
        }
        number(ui, w.shift_x.clone(), &mut style.offset.x, -500.0..=500.0, 1.0, "px");
        number(ui, w.shift_y.clone(), &mut style.offset.y, -500.0..=500.0, 1.0, "px");
        number(ui, w.advance.clone(), &mut style.advance, -500.0..=500.0, 1.0, "px");
    });
}

pub fn properties(ui: &mut Ui, s: &mut State) {
    let w = Env::of(ui).words::<Words>();
    let mut next = s.doc.snapshot().clone();
    Stack::new()
        .width(LeastWidth::DockColumn)
        .wrap_width(WrapWidth::Column)
        .sizing(Sizing::FillHeight)
        .pad(Pad::Tight)
        .gap(Gap::Stack)
        .scroll(Scroll::vertical())
        .show(ui, |ui, _| {
            Section::new(w.character.clone()).show(ui, |ui, _| {
                FieldGroup::new(w.character.clone()).labels(LabelScheme::Form).show(ui, |ui, _| character(ui, &mut next.settings.recipe, &w))
            });
            Section::new(w.layers.clone())
                .show(ui, |ui, _| Stack::new().fill_width().gap(Gap::Stack).show(ui, |ui, _| layers(ui, s, &mut next.settings, &w)));
            Section::new(w.effects.clone()).initially_open(false).show(ui, |ui, _| {
                FieldGroup::new(w.effects.clone()).labels(LabelScheme::Form).show(ui, |ui, _| effects(ui, &mut next.settings.effects, &w))
            });
            Section::new(w.charset.clone()).show(ui, |ui, _| {
                FieldGroup::new(w.charset.clone()).labels(LabelScheme::Form).show(ui, |ui, _| charset(ui, s, &mut next.settings.charset, &w))
            });
            Section::new(w.export.clone()).show(ui, |ui, _| {
                FieldGroup::new(w.export.clone()).labels(LabelScheme::Form).show(ui, |ui, _| export(ui, s, &mut next.settings, &w))
            });
        });
    if next != *s.doc.snapshot() {
        s.change(next);
    }
}

fn character(ui: &mut Ui, recipe: &mut Recipe, w: &Words) {
    let font = &mut recipe.font;
    number(ui, w.size.clone(), &mut font.size, 1.0..=1000.0, 1.0, "px");
    let mut sx = (font.scale_x * 100.0).round();
    number(ui, w.scale_x.clone(), &mut sx, 10.0..=1000.0, 1.0, "%");
    if (sx - (font.scale_x * 100.0).round()).abs() > f64::EPSILON {
        font.scale_x = sx / 100.0;
    }
    let mut sy = (font.scale_y * 100.0).round();
    number(ui, w.scale_y.clone(), &mut sy, 10.0..=1000.0, 1.0, "%");
    if (sy - (font.scale_y * 100.0).round()).abs() > f64::EPSILON {
        font.scale_y = sy / 100.0;
    }
    number(ui, w.tracking.clone(), &mut font.letter_spacing, -200.0..=200.0, 0.5, "px");
    number(ui, w.leading.clone(), &mut font.line_spacing, 0.5..=3.0, 0.05, "×");
    let boxes = [Entry::new(GradientBox::Line, w.box_line.clone()), Entry::new(GradientBox::Glyph, w.box_glyph.clone())];
    Field::new(w.gradient_box.clone()).show(ui, |ui, _| {
        Segmented::new(w.gradient_box.clone(), Bind::bound(&mut recipe.gradient_box), &boxes).show(ui);
    });
}

fn layer_name(layers: &[Layer], index: usize, w: &Words) -> String {
    if let Some(name) = layers.get(index).and_then(|layer| layer.name.clone()).filter(|name| !name.is_empty()) {
        return name;
    }
    match layer_role(layers, index) {
        LayerRole::Face => w.layer_face.as_str().to_owned(),
        LayerRole::Rim => w.layer_rim.as_str().to_owned(),
        LayerRole::Glow => w.layer_glow.as_str().to_owned(),
        LayerRole::Twin => w.layer_twin.as_str().to_owned(),
        LayerRole::Numbered(n) => w.layer_numbered.fill(&[("n", &n.to_string())]),
    }
}

fn blend_name(w: &Words, blend: BlendMode) -> Label {
    match blend {
        BlendMode::Normal => w.blend_normal.clone(),
        BlendMode::Add => w.blend_add.clone(),
        BlendMode::Multiply => w.blend_multiply.clone(),
        BlendMode::Screen => w.blend_screen.clone(),
        BlendMode::Overlay => w.blend_overlay.clone(),
        BlendMode::Darken => w.blend_darken.clone(),
        BlendMode::Lighten => w.blend_lighten.clone(),
        BlendMode::ColorDodge => w.blend_color_dodge.clone(),
        BlendMode::ColorBurn => w.blend_color_burn.clone(),
        BlendMode::HardLight => w.blend_hard_light.clone(),
        BlendMode::SoftLight => w.blend_soft_light.clone(),
        BlendMode::Difference => w.blend_difference.clone(),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum LayerStep {
    Up,
    Down,
    Duplicate,
    Delete,
}

/// The layer stack, top first: each layer is a band that opens its properties under it, one layer at a
/// time. A picked character style with its own layers edits those.
fn layers(ui: &mut Ui, s: &mut State, settings: &mut BitmapSettings, w: &Words) {
    let own = s.style.as_ref().and_then(|id| settings.overrides.iter_mut().find(|style| style.id == *id)).and_then(|style| style.layers.as_mut());
    let layers = match own {
        Some(layers) => layers,
        None => &mut settings.recipe.layers,
    };
    let count = layers.len();
    let mut open = s.layer.map(|index| index.min(count.saturating_sub(1)));
    let add = IconButton::new(IconId::new("plus")).label(w.layer_add.clone()).enabled(count < MAX_LAYERS).show(ui).clicked();
    if add {
        let at = open.map_or(count, |index| index + 1);
        layers.insert(at, Layer::default());
        s.layer = Some(at);
        s.step = Some("add layer");
        return;
    }
    let mut step = None;
    let covers: Vec<Option<String>> = (0..count)
        .map(|index| (index + 1..count).rev().find(|&above| covers_fill(&layers[above], &layers[index])).map(|above| layer_name(layers, above, w)))
        .collect();
    for index in (0..count).rev() {
        let name = layer_name(layers, index, w);
        let covered = covers[index].as_deref();
        let layer = &mut layers[index];
        let mut shown = open == Some(index);
        let mut visible = layer.visible;
        ui.push_id(("layer", index), |ui| {
            Section::new(dotted_capitals(ui, &name))
                .strength(HeaderStrength::Band)
                .open(Bind::bound(&mut shown))
                .controls(|ui, _| {
                    let icon = IconId::new(if visible { "eye" } else { "eye_off" });
                    if IconButton::new(icon).label(w.layer_visible.clone()).show(ui).clicked() {
                        visible = !visible;
                    }
                })
                .show(ui, |ui, _| step = layer_editor(ui, layer, &name, index, count, covered, w));
        });
        layer.visible = visible;
        if shown && open != Some(index) {
            open = Some(index);
        } else if !shown && open == Some(index) {
            open = None;
        }
        if let Some(step) = step.filter(|_| open == Some(index)) {
            s.layer = Some(index);
            let (label, to) = match step {
                LayerStep::Up => ("move layer", index + 1),
                LayerStep::Down => ("move layer", index - 1),
                LayerStep::Duplicate => ("add layer", index + 1),
                LayerStep::Delete => ("delete layer", index.saturating_sub(1)),
            };
            match step {
                LayerStep::Up | LayerStep::Down => layers.swap(index, to),
                LayerStep::Duplicate => {
                    let copy = layers[index].clone();
                    layers.insert(to, copy);
                }
                LayerStep::Delete => _ = layers.remove(index),
            }
            s.layer = Some(to);
            s.step = Some(label);
            return;
        }
    }
    s.layer = open;
}

/// Whether `above` hides all of `below`'s fill: drawn normally, whole, opaque and in the same place.
fn covers_fill(above: &Layer, below: &Layer) -> bool {
    let opaque = |hex: &str| Rgba::from_hex(hex).is_some_and(|rgba| rgba.0[3] == 255);
    let solid = match &above.fill {
        Some(Paint::Color(hex)) => opaque(hex),
        Some(Paint::Gradient(gradient)) => gradient.stops.iter().all(|(_, hex)| opaque(hex)),
        None => false,
    };
    above.visible && solid && above.opacity >= 1.0 && above.blend == BlendMode::Normal && above.offset == below.offset && below.fill.is_some()
}

fn layer_editor(ui: &mut Ui, layer: &mut Layer, name: &str, index: usize, count: usize, covered: Option<&str>, w: &Words) -> Option<LayerStep> {
    let mut step = None;
    Line::new().gap(Gap::Row).show(ui, |ui, _| {
        let room = count < MAX_LAYERS;
        for (icon, label, enabled, picked) in [
            ("arrow_up", &w.layer_up, index + 1 < count, LayerStep::Up),
            ("arrow_down", &w.layer_down, index > 0, LayerStep::Down),
            ("copy", &w.layer_duplicate, room, LayerStep::Duplicate),
            ("trash", &w.layer_delete, count > 1, LayerStep::Delete),
        ] {
            if IconButton::new(IconId::new(icon)).label(label.clone()).enabled(enabled).show(ui).clicked() {
                step = Some(picked);
            }
        }
    });
    FieldGroup::new(w.layers.clone()).labels(LabelScheme::Form).show(ui, |ui, _| {
        let mut typed = layer.name.clone().unwrap_or_default();
        Field::new(w.layer_name.clone()).show(ui, |ui, _| {
            TextField::new(w.layer_name.clone(), Bind::bound(&mut typed)).placeholder(name.to_owned()).sizing(Sizing::FillWidth).show(ui);
        });
        let typed = typed.trim().to_owned();
        if typed != layer.name.clone().unwrap_or_default() {
            layer.name = (!typed.is_empty()).then_some(typed);
        }
        percent(ui, w.opacity.clone(), &mut layer.opacity);
        let blends: Vec<Entry<BlendMode>> = BlendMode::ALL.iter().map(|blend| Entry::new(*blend, blend_name(w, *blend))).collect();
        Field::new(w.blend.clone()).show(ui, |ui, _| {
            Select::new(w.blend.clone(), Bind::bound(&mut layer.blend), &blends).enabled(index > 0).show(ui);
        });
        if index == 0 {
            hint(ui, w.blend_bottom.clone());
        }
        let mut tinted = layer.tint.is_some();
        check(ui, w.tint.clone(), &mut tinted);
        match (tinted, &mut layer.tint) {
            (false, tint) => *tint = None,
            (true, None) => layer.tint = Some("#ffffff".into()),
            (true, Some(tint)) => color(ui, w.color.clone(), tint, false),
        }

        caption(ui, w.fill.clone());
        ui.push_id("fill", |ui| paint(ui, &mut layer.fill, true, w.fill_color.clone(), w));
        if let Some(above) = covered {
            Text::new(w.fill_covered.fill(&[("layer", above)])).tone(Tone::Warn).sizing(Sizing::FillWidth).show(ui);
        }

        let mut stroked = layer.stroke.is_some();
        check(ui, w.stroke.clone(), &mut stroked);
        if stroked != layer.stroke.is_some() {
            layer.stroke = stroked.then(|| Stroke { width: 4.0, paint: Paint::Color("#000000".into()), align: StrokeAlign::Outside });
        }
        if let Some(stroke) = &mut layer.stroke {
            number(ui, w.stroke_width.clone(), &mut stroke.width, 0.0..=200.0, 0.5, "px");
            let aligns = [
                Entry::new(StrokeAlign::Outside, w.align_outside.clone()),
                Entry::new(StrokeAlign::Center, w.align_center.clone()),
                Entry::new(StrokeAlign::Inside, w.align_inside.clone()),
            ];
            Field::new(w.align.clone()).show(ui, |ui, _| {
                Segmented::new(w.align.clone(), Bind::bound(&mut stroke.align), &aligns).show(ui);
            });
            let mut stroke_paint = Some(stroke.paint.clone());
            ui.push_id("stroke", |ui| paint(ui, &mut stroke_paint, false, w.stroke_color.clone(), w));
            if let Some(next) = stroke_paint {
                stroke.paint = next;
            }
        }

        caption(ui, w.offset.clone());
        number(ui, "X", &mut layer.offset.x, -500.0..=500.0, 1.0, "px");
        number(ui, "Y", &mut layer.offset.y, -500.0..=500.0, 1.0, "px");

        let mut shadowed = layer.shadow.is_some();
        check(ui, w.layer_shadow.clone(), &mut shadowed);
        if shadowed != layer.shadow.is_some() {
            layer.shadow = shadowed.then(|| Shadow { color: "#000000".into(), alpha: 0.8, angle: 90.0, distance: 6.0, blur: 4.0 });
        }
        if let Some(shadow) = &mut layer.shadow {
            ui.push_id("shadow", |ui| {
                color(ui, w.color.clone(), &mut shadow.color, false);
                percent(ui, w.opacity.clone(), &mut shadow.alpha);
                number(ui, w.angle.clone(), &mut shadow.angle, -180.0..=180.0, 1.0, "°");
                number(ui, w.distance.clone(), &mut shadow.distance, 0.0..=500.0, 1.0, "px");
                number(ui, w.blur.clone(), &mut shadow.blur, 0.0..=500.0, 1.0, "px");
            });
        }
    });
    step
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
enum PaintKind {
    None,
    Color,
    Gradient,
}

fn first_color(paint: &Paint) -> String {
    match paint {
        Paint::Color(color) => color.clone(),
        Paint::Gradient(gradient) => gradient.stops.first().map_or_else(|| "#ffffff".to_owned(), |stop| stop.1.clone()),
    }
}

/// None, a colour, or a linear gradient with its stops.
fn paint(ui: &mut Ui, value: &mut Option<Paint>, allow_none: bool, label: Label, w: &Words) {
    let kind = match value {
        None => PaintKind::None,
        Some(Paint::Color(_)) => PaintKind::Color,
        Some(Paint::Gradient(_)) => PaintKind::Gradient,
    };
    let mut picked = kind;
    let mut kinds = Vec::new();
    if allow_none {
        kinds.push(Entry::new(PaintKind::None, w.paint_none.clone()));
    }
    kinds.push(Entry::new(PaintKind::Color, w.color.clone()));
    kinds.push(Entry::new(PaintKind::Gradient, w.gradient.clone()));
    Field::new(w.paint_kind.clone()).show(ui, |ui, _| {
        Segmented::new(w.paint_kind.clone(), Bind::bound(&mut picked), &kinds).show(ui);
    });
    if picked != kind {
        let first = value.as_ref().map_or_else(|| "#ffffff".to_owned(), first_color);
        *value = match picked {
            PaintKind::None => None,
            PaintKind::Color => Some(Paint::Color(first)),
            PaintKind::Gradient => Some(Paint::Gradient(Gradient { angle: 90.0, stops: vec![(0.0, first), (1.0, "#808080".into())] })),
        };
        return;
    }
    match value {
        None => {}
        Some(Paint::Color(c)) => color(ui, label, c, true),
        Some(Paint::Gradient(gradient)) => gradient_editor(ui, gradient, w),
    }
}

fn gradient_editor(ui: &mut Ui, gradient: &mut Gradient, w: &Words) {
    number(ui, w.angle.clone(), &mut gradient.angle, -180.0..=180.0, 1.0, "°");
    caption(ui, w.stops.clone());
    let mut remove = None;
    let count = gradient.stops.len();
    for (index, (offset, stop_color)) in gradient.stops.iter_mut().enumerate() {
        ui.push_id(("stop", index), |ui| {
            let mut at = (*offset * 100.0).round();
            number(ui, format!("{} {}", w.stop_at.as_str(), index + 1), &mut at, 0.0..=100.0, 1.0, "%");
            if (at - (*offset * 100.0).round()).abs() > f64::EPSILON {
                *offset = at / 100.0;
            }
            Line::new().gap(Gap::Row).show(ui, |ui, _| {
                color(ui, format!("{} {}", w.color.as_str(), index + 1), stop_color, true);
                let removed = IconButton::new(IconId::new("close")).label(w.stop_remove.clone()).enabled(count > 2).show(ui).clicked();
                if removed {
                    remove = Some(index);
                }
            });
        });
    }
    if let Some(index) = remove {
        gradient.stops.remove(index);
    }
    if Button::new(w.stop_add.clone()).enabled(gradient.stops.len() < MAX_STOPS).show(ui).clicked() {
        let last = gradient.stops.last().map_or_else(|| "#ffffff".to_owned(), |stop| stop.1.clone());
        gradient.stops.push((0.5, last));
    }
}

fn effects(ui: &mut Ui, effects: &mut Effects, w: &Words) {
    let Effects { bevel, glow, shadow } = effects;
    ui.push_id("bevel", |ui| {
        check(ui, w.bevel.clone(), &mut bevel.enabled);
        if bevel.enabled {
            number(ui, w.thickness.clone(), &mut bevel.thickness, 1.0..=16.0, 0.5, "px");
            number(ui, w.angle.clone(), &mut bevel.angle, 0.0..=360.0, 5.0, "°");
            color(ui, w.highlight.clone(), &mut bevel.light_color, false);
            percent(ui, w.highlight_opacity.clone(), &mut bevel.light_alpha);
            color(ui, w.shade.clone(), &mut bevel.shadow_color, false);
            percent(ui, w.shade_opacity.clone(), &mut bevel.shadow_alpha);
        }
    });
    ui.push_id("glow", |ui| {
        check(ui, w.outer_glow.clone(), &mut glow.enabled);
        if glow.enabled {
            whole(ui, w.spread.clone(), &mut glow.distance, 1..=32, "px");
            number(ui, w.strength.clone(), &mut glow.strength, 0.0..=10.0, 0.25, "");
            color(ui, w.color.clone(), &mut glow.color, false);
            percent(ui, w.opacity.clone(), &mut glow.alpha);
        }
    });
    ui.push_id("shadow", |ui| {
        check(ui, w.drop_shadow.clone(), &mut shadow.enabled);
        if shadow.enabled {
            number(ui, "X", &mut shadow.x, -64.0..=64.0, 1.0, "px");
            number(ui, "Y", &mut shadow.y, -64.0..=64.0, 1.0, "px");
            number(ui, w.blur.clone(), &mut shadow.blur, 0.0..=32.0, 0.5, "px");
            color(ui, w.color.clone(), &mut shadow.color, false);
            percent(ui, w.opacity.clone(), &mut shadow.alpha);
        }
    });
    hint(ui, w.effects_note.clone());
}

fn preset_name(w: &Words, preset: Preset) -> Label {
    match preset {
        Preset::Ascii => w.preset_ascii.clone(),
        Preset::Latin1 => w.preset_latin1.clone(),
        Preset::LatinExtA => w.preset_latin_ext_a.clone(),
        Preset::Turkish => w.preset_turkish.clone(),
        Preset::Cyrillic => w.preset_cyrillic.clone(),
        Preset::Greek => w.preset_greek.clone(),
    }
}

fn charset(ui: &mut Ui, s: &State, charset: &mut CharsetSettings, w: &Words) {
    for preset in Preset::ALL {
        let mut on = charset.presets.contains(&preset);
        check(ui, preset_name(w, preset), &mut on);
        if on != charset.presets.contains(&preset) {
            if on {
                charset.presets.push(preset);
            } else {
                charset.presets.retain(|p| *p != preset);
            }
        }
    }
    caption(ui, w.numbers.clone());
    check(ui, w.digits.clone(), &mut charset.digits);
    check(ui, w.separators.clone(), &mut charset.separators);
    check(ui, w.iso_letters.clone(), &mut charset.iso_letters);
    let modes = [
        Entry::new(CurrencyMode::None, w.currencies_none.clone()),
        Entry::new(CurrencyMode::All, w.currencies_all.clone()),
        Entry::new(CurrencyMode::List, w.currencies_list.clone()),
    ];
    Field::new(w.currencies.clone()).show(ui, |ui, _| {
        Segmented::new(w.currencies.clone(), Bind::bound(&mut charset.currencies), &modes).show(ui);
    });
    if charset.currencies == CurrencyMode::List {
        Field::new(w.currency_list.clone()).show(ui, |ui, _| {
            TextField::new(w.currency_list.clone(), Bind::bound(&mut charset.currency_list))
                .placeholder("EUR, USD, TRY")
                .sizing(Sizing::FillWidth)
                .show(ui);
        });
    }
    if charset.separators || charset.currencies != CurrencyMode::None {
        Field::new(w.locales.clone()).show(ui, |ui, _| {
            TextField::new(w.locales.clone(), Bind::bound(&mut charset.locales)).sizing(Sizing::FillWidth).show(ui);
        });
    }
    if let Some(report) = generated(s).and_then(|generated| generated.currencies.as_ref()) {
        let mut text = w.currency_report.fill(&[
            ("symbol", &report.symbol.len().to_string()),
            ("partial", &report.partial.len().to_string()),
            ("iso", &report.iso.len().to_string()),
        ]);
        if !report.iso.is_empty() {
            let shown: Vec<&str> = report.iso.iter().take(12).map(String::as_str).collect();
            text = format!("{text} {}{}", shown.join(" "), if report.iso.len() > 12 { " …" } else { "" });
        }
        hint(ui, text);
    }
    caption(ui, w.more_chars.clone());
    Field::new(w.ranges.clone()).show(ui, |ui, _| {
        TextField::new(w.ranges.clone(), Bind::bound(&mut charset.ranges)).placeholder("U+0020-007E, U+20AC").sizing(Sizing::FillWidth).show(ui);
    });
    if parse_ranges(&charset.ranges).is_none() {
        Text::new(w.ranges_bad.clone()).tone(Tone::Bad).show(ui);
    }
    Field::new(w.extra.clone()).show(ui, |ui, _| {
        TextField::new(w.extra.clone(), Bind::bound(&mut charset.chars)).lines(2).wraps().sizing(Sizing::FillWidth).show(ui);
    });
    if let Some(generated) = generated(s).filter(|generated| !generated.missing.is_empty()) {
        let shown: Vec<String> = generated.missing.iter().take(16).map(|&cp| hex(cp)).collect();
        let more = if generated.missing.len() > 16 { " …" } else { "" };
        let env = Env::of(ui);
        let n = generated.missing.len() as u64;
        Text::new(format!("{}: {}{more}", w.missing.text(n, &env.format().integer(n)), shown.join(" "))).tone(Tone::Warn).show(ui);
    }
}

fn export(ui: &mut Ui, s: &State, settings: &mut BitmapSettings, w: &Words) {
    if let Some(font) = s.doc.main_font() {
        Text::new(font.display_name()).role(TypeRole::Title).show(ui);
        hint(ui, font.file_name.clone());
        match font.embedding {
            Embedding::Restricted => _ = Text::new(w.license_restricted.clone()).tone(Tone::Warn).show(ui),
            Embedding::Preview => _ = Text::new(w.license_preview.clone()).tone(Tone::Warn).show(ui),
            _ => {}
        }
    }
    let mut name = settings.name.clone();
    Field::new(w.file_name.clone()).show(ui, |ui, _| {
        TextField::new(w.file_name.clone(), Bind::bound(&mut name)).sizing(Sizing::FillWidth).show(ui);
    });
    let name: String = name.chars().filter(|c| !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') && !c.is_control()).collect();
    settings.name = if name.is_empty() { "font".into() } else { name };
    let bake = &mut settings.bake;
    let formats = [Entry::new(Format::Xml, "XML"), Entry::new(Format::Text, w.format_text.clone())];
    Field::new(w.format.clone()).show(ui, |ui, _| {
        Segmented::new(w.format.clone(), Bind::bound(&mut bake.format), &formats).show(ui);
    });
    number(ui, w.bake_scale.clone(), &mut bake.scale, 0.1..=4.0, 0.05, "×");
    let supersamples: Vec<Entry<u32>> = SUPERSAMPLES.iter().map(|n| Entry::new(*n, format!("{n}×"))).collect();
    Field::new(w.supersample.clone()).show(ui, |ui, _| {
        Select::new(w.supersample.clone(), Bind::bound(&mut bake.supersample), &supersamples).show(ui);
    });
    whole(ui, w.padding.clone(), &mut bake.padding, 0..=32, "px");
    whole(ui, w.extrude.clone(), &mut bake.extrude, 0..=8, "px");
    let sizes: Vec<Entry<u32>> = PAGE_SIZES.iter().map(|n| Entry::new(*n, n.to_string())).collect();
    Field::new(w.max_size.clone()).show(ui, |ui, _| {
        Select::new(w.max_size.clone(), Bind::bound(&mut bake.max_size), &sizes).show(ui);
    });
    check(ui, w.kerning.clone(), &mut bake.kerning);
    check(ui, w.pot.clone(), &mut bake.pot);
    check(ui, w.multi_page.clone(), &mut bake.multi_page);
    if generated(s).is_some_and(|generated| generated.kerning_skipped) {
        Text::new(w.kerning_skipped.fill(&[("limit", &KERNING_LIMIT.to_string())])).tone(Tone::Warn).show(ui);
    }
}
