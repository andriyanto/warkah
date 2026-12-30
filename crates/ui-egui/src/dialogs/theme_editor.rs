//! The Theme Editor (themes roadmap, stage 4), as its approved design: a side menu of six
//! groups of colours, the group's colours in the middle, and a small window drawn in the
//! theme being made on the right, over a bar with My themes, Import…, Export…, Reset, Save and
//! Cancel. Laid out as the Font dialog.
//!
//! The dialog edits a [`Draft`]: only what was picked is kept, the rest follows the accent or
//! the base theme. Save runs `ui.themeSave`, which keeps the theme as a theme file and
//! switches to it.
//!
//! While the dialog is open every window is drawn in the draft's colours
//! ([`WordApp::preview_theme`], stage 5); Cancel, or closing the dialog any other way, brings
//! the theme in use back, and nothing is kept until Save. A draft can be hard to read, so the
//! dialog's own bar (Save, Cancel, Reset) and its readability check are drawn in the base
//! theme's colours, never the draft's: there is always a way out that can be read.

use egui::{Color32, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};
use serde::Serialize;
use serde_json::json;

use super::Dialog;
use super::font_dialog::{Look, bottom_bar, chevron, combo, form_style, nav_hover, section, soft_shadow};
use crate::WordApp;
use crate::theme::{Appearance, Tokens, regular, semibold};
use crate::theme_edit::{Check, Draft, GROUPS, PRESETS, Source, entry, follows, free_name, preset_accent};
use crate::theme_file::{self, CustomTheme};

/// The Theme Editor's state.
#[derive(Clone, Debug)]
pub struct ThemeForm {
    pub draft: Draft,
    /// The group of colours shown ([`GROUPS`]).
    pub page: usize,
    /// The kept theme this draft was read from: Save replaces it. `None` for a new theme.
    pub original: Option<String>,
    /// The starting colour picked ([`PRESETS`]), while the accent is still it.
    pub preset: Option<usize>,
    /// Why Save didn't keep the theme.
    pub error: String,
    /// The colour box being typed in, and its text so far.
    editing: Option<(&'static str, String)>,
    /// The app's count of theme changes the form has seen: a theme imported from here is read
    /// into the form.
    seen: u64,
}

impl Serialize for ThemeForm {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        json!({
            "name": self.draft.name,
            "base": if self.draft.dark { "dark" } else { "light" },
            "page": GROUPS.get(self.page).map(|g| g.title),
            "original": self.original,
            "colors": self.draft.picked(),
            "error": self.error,
        })
        .serialize(s)
    }
}

impl ThemeForm {
    /// The editor for the look in use: the user's theme when one is, else a new theme that
    /// starts as the built-in one shown.
    pub fn read(app: &mut WordApp) -> ThemeForm {
        let themes = app.custom_themes().to_vec();
        if app.ui.theme == Appearance::Custom
            && let Some(t) = themes.iter().find(|t| t.name == app.ui.custom_theme)
        {
            return ThemeForm::of(app, t);
        }
        let palette = if app.ui_is_dark() { Tokens::dark() } else { app.ui.theme.light_palette() };
        ThemeForm::new_from(app, palette)
    }

    fn of(app: &WordApp, theme: &CustomTheme) -> ThemeForm {
        ThemeForm {
            draft: Draft::of(theme),
            page: 0,
            original: Some(theme.name.clone()),
            preset: None,
            error: String::new(),
            editing: None,
            seen: app.theme_rev,
        }
    }

    /// A new theme with `palette`'s colours, under a name no theme has.
    fn new_from(app: &mut WordApp, palette: Tokens) -> ThemeForm {
        let taken: Vec<String> = app.custom_themes().iter().map(|t| t.name.clone()).collect();
        let name = free_name(tl!("My theme"), &taken);
        let draft = Draft::of(&CustomTheme { name, palette });
        ThemeForm { draft, page: 0, original: None, preset: None, error: String::new(), editing: None, seen: app.theme_rev }
    }

    /// The parameters of `ui.themeSave` for the draft.
    pub fn params(&self) -> serde_json::Value {
        json!({
            "name": self.draft.name,
            "base": if self.draft.dark { "dark" } else { "light" },
            "colors": self.draft.colors(),
            "replaces": self.original,
        })
    }
}

/// The dialog's body: the Font dialog's 900 by 584 points, smaller in a small window.
fn body_size(ctx: &egui::Context) -> Vec2 {
    let screen = ctx.content_rect().size();
    vec2((screen.x - 48.0).clamp(640.0, 900.0), (screen.y - 100.0).clamp(380.0, 584.0))
}

fn base_name(dark: bool) -> &'static str {
    if dark { "Dark" } else { "Light" }
}

/// The dialog's body. Returns true to close.
pub(super) fn theme_editor_dialog(app: &mut WordApp, ui: &mut Ui, d: &mut Dialog) -> bool {
    let Dialog::ThemeEditor { form } = d else {
        return false;
    };
    // A theme imported from here (Import…) is the one to edit.
    if form.seen != app.theme_rev {
        form.seen = app.theme_rev;
        let themes = app.custom_themes().to_vec();
        if app.ui.theme == Appearance::Custom
            && form.original.as_deref() != Some(app.ui.custom_theme.as_str())
            && let Some(t) = themes.iter().find(|t| t.name == app.ui.custom_theme)
        {
            **form = ThemeForm::of(app, t);
        }
    }
    // Every window shows the draft while the editor is open.
    app.preview_theme(Some(form.draft.palette()));
    // The base theme's look, for what must stay readable whatever the draft is.
    let fixed = Look::from_tokens(&form.draft.base());
    // Asked before the menus are drawn: one that Escape closes this frame is closed by the
    // time the bar is drawn, and the same key must not cancel the dialog too.
    let menu_open = egui::Popup::is_any_open(ui.ctx());
    let k = Look::of(ui);
    let size = body_size(ui.ctx());
    let bar_h = 56.0;
    let content_h = size.y - bar_h;
    let nav_w = 180.0;
    let preview_w = ((size.x - nav_w) * 0.36).clamp(200.0, 250.0);
    let page_w = size.x - nav_w - preview_w;
    form.page = form.page.min(GROUPS.len() - 1);
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    crate::rtl::horizontal_top(ui, |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        side_menu(ui, form, vec2(nav_w, content_h), &k);
        ui.allocate_ui_with_layout(vec2(page_w, content_h), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(page_w);
            ui.set_height(content_h);
            let inner_w = page_w - 36.0;
            egui::Frame::new().inner_margin(egui::Margin { left: 18, right: 18, top: 12, bottom: 12 }).show(ui, |ui| {
                ui.set_width(inner_w);
                page(app, ui, form, inner_w, &k, &fixed);
            });
        });
        preview_panel(ui, &form.draft.palette(), vec2(preview_w, content_h), &k);
    });
    let bar = bottom_bar(ui, vec2(size.x, bar_h), &fixed);
    let mut close = false;
    ui.scope_builder(egui::UiBuilder::new().max_rect(bar).layout(crate::rtl::row_layout(ui, egui::Align::Center)), |ui| {
        close = bar_row(app, ui, form, menu_open, &fixed);
    });
    if close {
        // Saved, the theme is the one in use; cancelled, the one in use is back.
        app.preview_theme(None);
    }
    close
}

/// The side menu: the theme's name and base, a row per group with its number of colours, and
/// the note about the page at its foot.
fn side_menu(ui: &mut Ui, form: &mut ThemeForm, size: Vec2, k: &Look) {
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter_at(r);
    p.rect_filled(r, 0.0, k.nav);
    let white = Color32::WHITE;
    let name = crate::theme::fit_text(&p, &form.draft.name, &semibold(15.0), 0.0, white, r.width() - 32.0);
    p.text(pos2(r.min.x + 16.0, r.min.y + 12.0), egui::Align2::LEFT_TOP, name, semibold(15.0), white);
    let based = crate::i18n::fmt(tl!("Custom · based on {base}"), &[("base", tl!(base_name(form.draft.dark)))]);
    p.text(pos2(r.min.x + 16.0, r.min.y + 33.0), egui::Align2::LEFT_TOP, &based, regular(12.0), k.nav_sub);
    let header = Rect::from_min_size(r.min, vec2(r.width(), 52.0));
    let title = format!("{}, {based}", form.draft.name);
    ui.interact(header, ui.scope_id().with("theme_editor_name"), Sense::hover())
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &title));
    let mut y = r.min.y + 60.0;
    for (i, group) in GROUPS.iter().enumerate() {
        let row = Rect::from_min_size(pos2(r.min.x + 8.0, y), vec2(r.width() - 16.0, 34.0));
        let on = form.page == i;
        let resp = ui.interact(row, ui.scope_id().with(("theme_editor_nav", i)), Sense::click());
        if on {
            p.rect_filled(row, 6.0, k.nav_on);
        } else if resp.hovered() {
            p.rect_filled(row, 6.0, nav_hover());
        }
        let font = if on { semibold(13.0) } else { regular(13.0) };
        p.text(pos2(row.min.x + 10.0, row.center().y), egui::Align2::LEFT_CENTER, tl!(group.title), font, white);
        p.text(pos2(row.max.x - 10.0, row.center().y), egui::Align2::RIGHT_CENTER, group.entries.len().to_string(), regular(13.0), k.nav_sub);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, tl!(group.title)));
        if resp.clicked() {
            form.page = i;
            form.editing = None;
        }
        y += 36.0;
    }
    let note = tl!("The page of a document stays white, and each reviewer keeps their own colour.");
    let galley = p.layout(note.to_string(), regular(11.0), k.nav_sub, r.width() - 32.0);
    let h = galley.size().y;
    if r.max.y - h - 12.0 > y + 8.0 {
        p.galley(pos2(r.min.x + 16.0, r.max.y - h - 12.0), galley, k.nav_sub);
    }
}

/// A group's page: its title, the theme's name and base, the starting colours (on the first
/// page) and a row per colour.
fn page(app: &mut WordApp, ui: &mut Ui, form: &mut ThemeForm, inner_w: f32, k: &Look, fixed: &Look) {
    let Some(group) = GROUPS.get(form.page) else { return };
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.label(egui::RichText::new(tl!(group.title)).font(semibold(16.0)).color(k.text));
    ui.label(egui::RichText::new(tl!(group.hint)).font(regular(12.0)).color(k.dim));
    ui.add_space(8.0);
    form_style(ui, k);
    name_and_base(ui, form, inner_w);
    if !form.error.is_empty() {
        let t = Tokens::get(ui.ctx());
        ui.add(egui::Label::new(egui::RichText::new(&form.error).font(regular(12.0)).color(t.red)).wrap());
    }
    ui.add_space(8.0);
    if form.page == 0 {
        presets(ui, form, k);
        ui.add_space(8.0);
    }
    let theme: Vec<warkah_doc::Rgb> = app.session.doc.settings.theme_colors.iter().copied().take(10).collect();
    // The readability check keeps its place at the page's foot; the colours scroll above it.
    let found = shown_checks(form);
    let check_h = 14.0 + 20.0 + CHECK_ROW * found.len().clamp(1, CHECK_ROWS) as f32;
    let rows_h = (ui.available_height() - check_h - 8.0).max(60.0);
    egui::ScrollArea::vertical().id_salt(("theme_editor_page", form.page)).auto_shrink([false, false]).max_height(rows_h).show(ui, |ui| {
        let w = inner_w - 14.0;
        ui.set_width(w);
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for entry in group.entries {
            color_row(ui, form, entry, &theme, w, k);
        }
    });
    ui.add_space(8.0);
    readability(ui, form, &found, inner_w, fixed);
}

/// The height of a row of the readability check, and how many show without scrolling.
const CHECK_ROW: f32 = 24.0;
const CHECK_ROWS: usize = 3;

/// The checks the page shows: every pair that is too faint, whatever its group, then the pairs
/// of this page's colours that are fine.
fn shown_checks(form: &ThemeForm) -> Vec<(Check, f32)> {
    let here = |c: &Check| c.fg.and_then(entry).is_some_and(|(g, _)| g == form.page) || entry(c.bg).is_some_and(|(g, _)| g == form.page);
    form.draft.readability().into_iter().filter(|(c, r)| *r < c.min || here(c)).collect()
}

/// A check's name: what is drawn on what, by the colours' labels.
fn check_name(c: &Check) -> String {
    let label = |n: &str| entry(n).map_or(n, |(_, e)| tl!(e.label)).to_string();
    let fg = c.fg.map_or_else(|| tl!("White text").to_string(), label);
    crate::i18n::fmt(tl!("{text} on {under}"), &[("text", &fg), ("under", &label(c.bg))])
}

/// READABILITY CHECK: each pair with its contrast, good or too faint, and Fix for a faint one.
/// Drawn in the base theme's colours (`k`), so it can be read whatever the draft is.
fn readability(ui: &mut Ui, form: &mut ThemeForm, found: &[(Check, f32)], inner_w: f32, k: &Look) {
    let base = form.draft.base();
    let faint = found.iter().filter(|(c, r)| *r < c.min).count();
    let mut fix = None;
    egui::Frame::new().fill(k.field).stroke(Stroke::new(1.0, k.rule)).corner_radius(6.0).inner_margin(egui::Margin::symmetric(10, 6)).show(
        ui,
        |ui| {
            ui.set_width(inner_w - 20.0);
            ui.spacing_mut().item_spacing = vec2(8.0, 2.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(tl!("Readability check").to_uppercase()).font(semibold(11.0)).color(k.head));
                let (summary, color) = match faint {
                    0 => (tl!("Everything can be read").to_string(), base.resolved_text),
                    n => (crate::i18n::fmt(tl!("{n} too faint · the theme can still be saved"), &[("n", &n.to_string())]), base.red),
                };
                ui.with_layout(crate::rtl::far_side(ui, egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(summary).font(regular(11.0)).color(color));
                });
            });
            let rows = found.len().clamp(1, CHECK_ROWS) as f32;
            egui::ScrollArea::vertical().id_salt("theme_editor_checks").auto_shrink([false, false]).max_height(CHECK_ROW * rows).show(ui, |ui| {
                ui.set_width(inner_w - 20.0 - 14.0);
                for (c, ratio) in found {
                    let ok = *ratio >= c.min;
                    let name = check_name(c);
                    ui.horizontal(|ui| {
                        ui.set_height(CHECK_ROW - 2.0);
                        ui.add(egui::Label::new(egui::RichText::new(&name).font(regular(12.0)).color(k.text)).truncate());
                        // A pair of another page's colours says where they are.
                        let group = c.fg.and_then(entry).or_else(|| entry(c.bg)).map(|(g, _)| g);
                        if let Some(g) = group.filter(|g| *g != form.page).and_then(|g| GROUPS.get(g)) {
                            ui.add(egui::Label::new(egui::RichText::new(format!("({})", tl!(g.title))).font(regular(12.0)).color(k.dim)).truncate());
                        }
                        ui.with_layout(crate::rtl::far_side(ui, egui::Align::Center), |ui| {
                            if !ok {
                                let button = egui::Button::new(egui::RichText::new(tl!("Fix")).font(regular(12.0)).color(k.text))
                                    .fill(k.field)
                                    .stroke(Stroke::new(1.0, k.field_border))
                                    .corner_radius(6.0)
                                    .min_size(vec2(40.0, 20.0));
                                let resp = ui.add(button);
                                let named = crate::i18n::fmt(tl!("Fix {name}"), &[("name", &name)]);
                                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &named));
                                if resp.on_hover_text(tl!("Pick the nearest colour that can be read")).clicked() {
                                    fix = Some(*c);
                                }
                            }
                            let verdict = if ok { tl!("good") } else { tl!("too faint") };
                            let text = format!("{ratio:.1} : 1 · {verdict}");
                            ui.label(egui::RichText::new(text).font(semibold(12.0)).color(if ok { base.resolved_text } else { base.red }));
                        });
                    });
                }
            });
        },
    );
    if let Some(c) = fix {
        form.draft.fix(&c);
        form.editing = None;
    }
}

/// The theme's name, and the built-in theme it is based on.
fn name_and_base(ui: &mut Ui, form: &mut ThemeForm, inner_w: f32) {
    let base_w = 120.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = vec2(10.0, 3.0);
        ui.vertical(|ui| {
            let label = super::font_dialog::label(ui, tl!("Theme name"));
            let r = ui
                .add(egui::TextEdit::singleline(&mut form.draft.name).desired_width(inner_w - base_w - 10.0 - 16.0).char_limit(theme_file::MAX_NAME));
            if r.changed() {
                form.error.clear();
            }
            r.labelled_by(label.id);
        });
        ui.vertical(|ui| {
            super::font_dialog::label(ui, tl!("Based on"));
            if let Some(dark) = combo(ui, "theme_editor_base", base_w - 16.0, form.draft.dark, &[(false, "Light"), (true, "Dark")], "Based on") {
                form.draft.dark = dark;
                // A starting colour is the base's own shade of it.
                if let Some(c) = form.preset.and_then(|i| preset_accent(i, dark)) {
                    form.draft.start_from(c);
                }
            }
        });
    });
}

/// START FROM A COLOUR: five accents; picking one sets the accent, and what follows it.
fn presets(ui: &mut Ui, form: &mut ThemeForm, k: &Look) {
    section(ui, tl!("Start from a colour"));
    ui.add_space(4.0);
    // The preset stays marked only while the accent is still its colour.
    let accent = form.draft.palette().accent;
    if form.preset.and_then(|i| preset_accent(i, form.draft.dark)) != Some(accent) {
        form.preset = None;
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (i, (name, _)) in PRESETS.iter().enumerate() {
            let Some(c) = preset_accent(i, form.draft.dark) else { continue };
            let (r, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
            ui.painter().rect_filled(r, 6.0, c);
            if form.preset == Some(i) {
                ui.painter().rect_stroke(r, 6.0, Stroke::new(2.0, k.field), egui::StrokeKind::Outside);
                ui.painter().rect_stroke(r.expand(2.0), 8.0, Stroke::new(2.0, k.text), egui::StrokeKind::Outside);
            }
            let on = form.preset == Some(i);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, tl!(name)));
            if resp.on_hover_text(tl!(name)).clicked() {
                form.preset = Some(i);
                form.draft.start_from(c);
                form.editing = None;
            }
        }
        ui.add_space(6.0);
        let note = match form.preset.and_then(|i| PRESETS.get(i)) {
            Some((name, _)) => crate::i18n::fmt(tl!("{name} · the colours below follow it"), &[("name", tl!(name))]),
            None => tl!("Pick one, or set the Accent below").to_string(),
        };
        ui.add(egui::Label::new(egui::RichText::new(note).font(regular(12.0)).color(k.dim)).truncate());
    });
}

/// `rgb` (hex, as the colour menus give it) with the opacity `old` has.
fn with_alpha_of(rgb: &str, old: Color32) -> Option<Color32> {
    let c = warkah_doc::Rgb::parse(rgb)?;
    let a = old.to_srgba_unmultiplied()[3];
    Some(Color32::from_rgba_unmultiplied(c.0, c.1, c.2, a))
}

/// One colour: its label, its swatch (a colour menu), its value to type, where it is seen, and
/// where it comes from (Auto, the base, or picked, with Reset).
fn color_row(ui: &mut Ui, form: &mut ThemeForm, entry: &crate::theme_edit::Entry, theme: &[warkah_doc::Rgb], w: f32, k: &Look) {
    let Some(color) = form.draft.color(entry.name) else { return };
    let (label_w, swatch_w, hex_w) = (100.0, 26.0, 92.0);
    let state_w = state_width(ui, form.draft.dark);
    let hint_w = (w - label_w - swatch_w - hex_w - state_w - 4.0 * 6.0).max(0.0);
    let label = tl!(entry.label);
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(vec2(label_w, 26.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(label_w);
            ui.add(egui::Label::new(egui::RichText::new(label).font(regular(13.0)).color(k.text)).truncate());
        });
        // The swatch: the colour menu, and More Colors….
        let id = ui.scope_id().with(("theme_editor_color", entry.name));
        let [red, green, blue, _] = color.to_srgba_unmultiplied();
        let mut hex = warkah_doc::Rgb(red, green, blue).hex();
        let before = hex.clone();
        crate::colors::take_field(ui.ctx(), id, &mut hex);
        let (r, resp) = ui.allocate_exact_size(vec2(swatch_w, 26.0), Sense::click());
        ui.painter().rect_filled(r, 6.0, k.field);
        ui.painter().rect_filled(r, 6.0, color);
        ui.painter().rect_stroke(r, 6.0, Stroke::new(1.0, k.tile_border), egui::StrokeKind::Inside);
        let named = crate::i18n::fmt(tl!("{name} colour"), &[("name", label)]);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &named));
        egui::Popup::menu(&resp).show(|ui| crate::colors::field_menu(ui, theme, id, &mut hex));
        if hex != before
            && let Some(c) = with_alpha_of(&hex, color)
        {
            form.draft.pick(entry.name, c);
            form.editing = None;
        }
        // The value: #RRGGBB, or #RRGGBBAA for a colour that lets what is under it show.
        let mut text = match &form.editing {
            Some((name, text)) if *name == entry.name => text.clone(),
            _ => theme_file::color_text(color),
        };
        let edit = ui.add(egui::TextEdit::singleline(&mut text).desired_width(hex_w - 16.0).font(egui::FontId::monospace(11.5)).char_limit(9));
        let value_of = crate::i18n::fmt(tl!("{name} value"), &[("name", label)]);
        edit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, &value_of));
        if edit.changed() {
            let typed = text.trim();
            let typed = if typed.starts_with('#') { typed.to_string() } else { format!("#{typed}") };
            if let Some(c) = theme_file::parse_color(&typed) {
                form.draft.pick(entry.name, c);
            }
            form.editing = Some((entry.name, text));
        } else if edit.lost_focus() && form.editing.as_ref().is_some_and(|(n, _)| *n == entry.name) {
            form.editing = None;
        }
        ui.allocate_ui_with_layout(vec2(hint_w, 26.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(hint_w);
            ui.add(egui::Label::new(egui::RichText::new(tl!(entry.hint)).font(regular(12.0)).color(k.dim)).truncate()).on_hover_text(tl!(entry.hint));
        });
        ui.allocate_ui_with_layout(vec2(state_w, 26.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(state_w);
            source_cell(ui, form, entry, label, k);
        });
    });
}

fn text_width(ui: &Ui, text: &str, font: egui::FontId) -> f32 {
    ui.painter().layout_no_wrap(text.to_string(), font, Color32::PLACEHOLDER).size().x
}

/// The Auto pill's width: 44 points, or what its word needs in a language where it is longer.
fn auto_width(ui: &Ui) -> f32 {
    (text_width(ui, tl!("Auto"), semibold(11.0)) + 16.0).max(44.0)
}

/// The width of the column that says where a colour comes from: 60 points as designed, or
/// what the longest of its three wordings needs in a language where they are longer.
fn state_width(ui: &Ui, dark: bool) -> f32 {
    let from = crate::i18n::fmt(tl!("From {base}"), &[("base", tl!(base_name(dark)))]);
    let reset = text_width(ui, tl!("Reset"), regular(11.0)) + 26.0;
    auto_width(ui).max(text_width(ui, &from, regular(12.0))).max(reset).clamp(60.0, 96.0)
}

/// Where a colour comes from: the Auto pill, "From Light", or Reset for a picked one (which
/// gives it back to the accent or the base).
fn source_cell(ui: &mut Ui, form: &mut ThemeForm, entry: &crate::theme_edit::Entry, label: &str, k: &Look) {
    match form.draft.source(entry.name) {
        Source::Auto => {
            let (r, resp) = ui.allocate_exact_size(vec2(auto_width(ui), 22.0), Sense::hover());
            ui.painter().rect_filled(r, 11.0, k.tile_on);
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, tl!("Auto"), semibold(11.0), k.head);
            let named = crate::i18n::fmt(tl!("{name} follows the Accent"), &[("name", label)]);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &named));
            resp.on_hover_text(tl!("Follows the Accent"));
        }
        Source::Base => {
            let from = crate::i18n::fmt(tl!("From {base}"), &[("base", tl!(base_name(form.draft.dark)))]);
            ui.add(egui::Label::new(egui::RichText::new(from).font(regular(12.0)).color(k.dim)).truncate());
        }
        Source::Picked => {
            let back = if entry.name != "accent" && follows(entry.name, form.draft.dark) && form.draft.source("accent") == Source::Picked {
                tl!("Follow the Accent again").to_string()
            } else {
                crate::i18n::fmt(tl!("Back to {base}'s colour"), &[("base", tl!(base_name(form.draft.dark)))])
            };
            let button = egui::Button::new(egui::RichText::new(tl!("Reset")).font(regular(11.0)).color(k.text))
                .fill(k.field)
                .stroke(Stroke::new(1.0, k.field_border))
                .corner_radius(11.0)
                .min_size(vec2(48.0, 22.0));
            let resp = ui.add(button);
            let named = crate::i18n::fmt(tl!("Reset {name}"), &[("name", label)]);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &named));
            if resp.on_hover_text(back).clicked() {
                form.draft.unpick(entry.name);
                form.editing = None;
            }
        }
    }
}

/// The preview column: a small Warkah window, and OK and Cancel, drawn in the draft's colours.
fn preview_panel(ui: &mut Ui, t: &Tokens, size: Vec2, k: &Look) {
    let (r, resp) = ui.allocate_exact_size(size, Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, tl!("Preview of the theme")));
    let p = ui.painter_at(r);
    p.rect_filled(r, 0.0, k.preview_bg);
    p.line_segment([r.left_top(), r.left_bottom()], Stroke::new(1.0, k.rule));
    p.text(pos2(r.min.x + 14.0, r.min.y + 12.0), egui::Align2::LEFT_TOP, tl!("Preview").to_uppercase(), semibold(11.0), k.head);
    p.text(pos2(r.max.x - 14.0, r.min.y + 12.0), egui::Align2::RIGHT_TOP, tl!("Updates as you edit"), regular(11.0), k.dim);
    let win = Rect::from_min_max(pos2(r.min.x + 14.0, r.min.y + 34.0), pos2(r.max.x - 14.0, r.max.y - 46.0));
    p.add(soft_shadow(win));
    paint_window(&p.with_clip_rect(win), win, t);
    // OK and Cancel as the theme draws them.
    let ok = Rect::from_min_size(pos2(r.max.x - 14.0 - 52.0 - 6.0 - 52.0, r.max.y - 34.0), vec2(52.0, 22.0));
    let cancel = ok.translate(vec2(58.0, 0.0));
    p.rect_filled(ok, 5.0, t.accent);
    p.text(ok.center(), egui::Align2::CENTER_CENTER, tl!("OK"), semibold(11.0), t.on_accent);
    p.rect(cancel, 5.0, t.input, Stroke::new(1.0, t.field_border), egui::StrokeKind::Inside);
    p.text(cancel.center(), egui::Align2::CENTER_CENTER, tl!("Cancel"), regular(11.0), t.text);
}

/// A Warkah window in small, in `t`'s colours: the header, the tabs with File and the active
/// tab, a ribbon with a button on and two style tiles, the workspace with a white page, and
/// the status bar with the zoom slider.
fn paint_window(p: &egui::Painter, win: Rect, t: &Tokens) {
    let ink = t.on_header();
    let f = regular(10.0);
    let fb = semibold(10.0);
    p.rect_filled(win, 4.0, t.canvas);
    let mut y = win.min.y;
    let row = |y: f32, h: f32| Rect::from_min_size(pos2(win.min.x, y), vec2(win.width(), h));
    // The header.
    let header = row(y, 18.0);
    p.rect_filled(header, egui::CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 }, t.header);
    p.text(header.center(), egui::Align2::CENTER_CENTER, tl!("Document – Warkah"), f.clone(), if t.dark { t.text } else { ink.text });
    y += 18.0;
    // The tabs.
    let tabs = row(y, 18.0);
    p.rect_filled(tabs, 0.0, t.tab_strip);
    let mut x = win.min.x + 4.0;
    for (i, name) in ["File", "Home", "Insert", "Layout"].into_iter().enumerate() {
        let font = if i < 2 { fb.clone() } else { f.clone() };
        let color = match i {
            0 => t.on_accent,
            1 => t.accent_text,
            _ => t.icon,
        };
        let galley = p.layout_no_wrap(tl!(name).to_string(), font, color);
        let cell = Rect::from_min_size(pos2(x, tabs.min.y), vec2(galley.size().x + 14.0, 18.0));
        match i {
            0 => {
                p.rect_filled(cell, egui::CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, t.accent);
            }
            1 => {
                p.rect_filled(cell, 0.0, t.ribbon);
                p.rect_filled(Rect::from_min_max(pos2(cell.min.x, cell.max.y - 2.0), cell.max), 0.0, t.accent);
            }
            _ => {}
        }
        p.galley(pos2(cell.center().x - galley.size().x / 2.0, cell.center().y - galley.size().y / 2.0), galley, color);
        x = cell.max.x + 2.0;
    }
    y += 18.0;
    // The ribbon.
    let ribbon = row(y, 38.0);
    p.rect_filled(ribbon, 0.0, t.ribbon);
    p.line_segment([ribbon.left_bottom(), ribbon.right_bottom()], Stroke::new(1.0, t.border));
    let mut x = ribbon.min.x + 6.0;
    for (i, letter) in ["B", "I", "U"].into_iter().enumerate() {
        let cell = Rect::from_min_size(pos2(x, ribbon.min.y + 5.0), vec2(20.0, 18.0));
        if i == 0 {
            p.rect(cell, 3.0, t.checked, Stroke::new(1.0, t.accent), egui::StrokeKind::Inside);
        }
        let (font, color) = if i == 0 { (fb.clone(), t.accent_text) } else { (f.clone(), t.text) };
        p.text(cell.center(), egui::Align2::CENTER_CENTER, letter, font, color);
        x += 24.0;
    }
    x += 2.0;
    for (i, name) in ["Normal", "Heading"].into_iter().enumerate() {
        let cell = Rect::from_min_size(pos2(x, ribbon.min.y + 5.0), vec2(52.0, 22.0));
        if cell.max.x > ribbon.max.x - 4.0 {
            break;
        }
        let stroke = if i == 0 { Stroke::new(2.0, t.accent) } else { Stroke::new(1.0, t.border) };
        p.rect(cell, 3.0, t.input, stroke, egui::StrokeKind::Inside);
        p.text(cell.center(), egui::Align2::CENTER_CENTER, tl!(name), f.clone(), if i == 0 { t.text } else { t.accent_text });
        x += 56.0;
    }
    p.text(pos2(ribbon.min.x + 6.0, ribbon.max.y - 3.0), egui::Align2::LEFT_BOTTOM, tl!("Font"), regular(8.0), t.group_label);
    y += 38.0;
    // The status bar, at the foot.
    let status = Rect::from_min_max(pos2(win.min.x, win.max.y - 16.0), win.max);
    // The workspace and its page: white whatever the theme.
    let page = Rect::from_min_max(pos2(win.min.x + 16.0, y + 10.0), pos2(win.max.x - 16.0, status.min.y));
    p.add(egui::Shadow { offset: [0, 1], blur: 3, spread: 0, color: t.page_shadow }.as_shape(page, 0.0));
    p.rect_filled(page, 0.0, Color32::WHITE);
    let left = page.min.x + 12.0;
    p.text(pos2(left, page.min.y + 12.0), egui::Align2::LEFT_TOP, tl!("Periodic Report"), semibold(12.0), Color32::BLACK);
    let line = |n: f32| page.min.y + 34.0 + n * 14.0;
    let body = regular(10.0);
    p.text(pos2(left, line(0.0)), egui::Align2::LEFT_TOP, tl!("This report holds the"), body.clone(), Color32::BLACK);
    let picked = p.layout_no_wrap(tl!("selected words").to_string(), body.clone(), Color32::BLACK);
    let sel = Rect::from_min_size(pos2(left, line(1.0)), picked.size());
    p.rect_filled(sel.expand2(vec2(1.0, 0.0)), 0.0, t.selection);
    p.galley(sel.min, picked, Color32::BLACK);
    p.text(pos2(left, line(2.0)), egui::Align2::LEFT_TOP, tl!("of a field visit."), body, Color32::BLACK);
    p.rect_filled(status, egui::CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 }, t.status_bar);
    p.line_segment([status.left_top(), status.right_top()], Stroke::new(1.0, t.border));
    p.text(pos2(status.min.x + 6.0, status.center().y), egui::Align2::LEFT_CENTER, tl!("Page 1 of 3"), regular(9.0), t.text_dim);
    let slider = Rect::from_min_size(pos2(status.max.x - 52.0, status.center().y - 1.5), vec2(46.0, 3.0));
    p.rect_filled(slider, 2.0, t.accent);
}

/// A button of the bottom bar as designed: 30 points tall, white with a light border.
fn bar_button(ui: &mut Ui, text: &str, k: &Look) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(text).font(regular(13.0)).color(k.text))
            .fill(k.field)
            .stroke(Stroke::new(1.0, k.field_border))
            .corner_radius(6.0)
            .min_size(vec2(0.0, 30.0)),
    )
}

/// The bottom bar: My themes, Import…, Export…, Reset to the base, then Save and Cancel.
/// `menu_open`: a menu was open when the frame began. Returns true to close.
fn bar_row(app: &mut WordApp, ui: &mut Ui, form: &mut ThemeForm, menu_open: bool, k: &Look) -> bool {
    ui.spacing_mut().item_spacing.x = 10.0;
    ui.spacing_mut().interact_size.y = 30.0;
    ui.spacing_mut().button_padding = vec2(12.0, 4.0);
    my_themes(app, ui, form, k);
    if bar_button(ui, tl!("Import…"), k).on_hover_text(tl!("Add a theme file to your themes")).clicked() {
        let _ = app.run("ui.themeImport", json!({}));
    }
    if bar_button(ui, tl!("Export…"), k).on_hover_text(tl!("Write this theme as a file to share")).clicked() {
        export(app, form);
    }
    let reset = crate::i18n::fmt(tl!("Reset to {base}"), &[("base", tl!(base_name(form.draft.dark)))]);
    let reset_button = egui::Button::new(egui::RichText::new(reset).font(regular(13.0)).color(k.label)).frame(false).min_size(vec2(0.0, 30.0));
    if ui.add(reset_button).clicked() {
        form.draft.reset();
        form.preset = None;
        form.editing = None;
    }
    let mut close = false;
    ui.with_layout(crate::rtl::far_side(ui, egui::Align::Center), |ui| {
        let save_button = |ui: &mut Ui| {
            ui.add(
                egui::Button::new(egui::RichText::new(tl!("Save")).font(semibold(13.0)).color(form.draft.base().on_accent))
                    .fill(k.accent)
                    .stroke(Stroke::NONE)
                    .corner_radius(6.0)
                    .min_size(vec2(80.0, 30.0)),
            )
        };
        let cancel_button = |ui: &mut Ui| {
            ui.add(
                egui::Button::new(egui::RichText::new(tl!("Cancel")).font(regular(13.0)).color(k.text))
                    .fill(k.field)
                    .stroke(Stroke::new(1.0, k.field_border))
                    .corner_radius(6.0)
                    .min_size(vec2(80.0, 30.0)),
            )
        };
        // Laid out from the far side: the platform's order, as every dialog's.
        let (save, cancel) = if cfg!(target_os = "macos") {
            let s = save_button(ui);
            (s, cancel_button(ui))
        } else {
            let c = cancel_button(ui);
            (save_button(ui), c)
        };
        // Escape cancels, but not while it closes a menu or the Colors dialog above. Enter is
        // left to the boxes: a value typed and entered must not save and close.
        let quiet = !crate::colors::is_open(ui.ctx()) && !menu_open && !egui::Popup::is_any_open(ui.ctx());
        if cancel.clicked() || (quiet && super::chrome::cancel_key_pressed(ui)) {
            close = true;
        } else if save.clicked() {
            match app.run("ui.themeSave", form.params()) {
                Ok(_) => close = true,
                Err(e) => form.error = e,
            }
        }
    });
    close
}

/// My themes: the user's themes (one click edits it), a new theme, and deleting the one being
/// edited.
fn my_themes(app: &mut WordApp, ui: &mut Ui, form: &mut ThemeForm, k: &Look) {
    let resp = ui.add(
        egui::Button::new(egui::RichText::new(format!("{}    ", tl!("My themes"))).font(regular(13.0)).color(k.text))
            .fill(k.field)
            .stroke(Stroke::new(1.0, k.field_border))
            .corner_radius(6.0)
            .min_size(vec2(0.0, 30.0)),
    );
    let arrow = Rect::from_center_size(pos2(resp.rect.max.x - 14.0, resp.rect.center().y), vec2(10.0, 10.0));
    chevron(ui, arrow, ui.style().interact(&resp), false);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tl!("My themes")));
    let themes = app.custom_themes().to_vec();
    egui::Popup::menu(&resp).align(egui::RectAlign::TOP_START).show(|ui| {
        ui.set_min_width(200.0);
        for t in &themes {
            let on = form.original.as_deref() == Some(t.name.as_str());
            if ui.add(egui::Button::selectable(on, t.name.as_str())).clicked() {
                *form = ThemeForm { page: form.page, ..ThemeForm::of(app, t) };
                ui.close();
            }
        }
        if !themes.is_empty() {
            ui.separator();
        }
        if ui.button(tl!("New theme")).clicked() {
            let palette = if form.draft.dark { Tokens::dark() } else { Tokens::light() };
            *form = ThemeForm { page: form.page, ..ThemeForm::new_from(app, palette) };
            ui.close();
        }
        if let Some(name) = form.original.clone() {
            let delete = crate::i18n::fmt(tl!("Delete {name}"), &[("name", &name)]);
            if ui.button(delete).clicked() {
                match app.run("ui.themeDelete", json!({"name": name})) {
                    Ok(_) => {
                        // The colours stay in the editor, as a theme not kept yet.
                        form.original = None;
                        form.seen = app.theme_rev;
                        form.error.clear();
                    }
                    Err(e) => form.error = e,
                }
                ui.close();
            }
        }
    });
}

/// Export…: the theme as it is in the editor, kept or not, to a file the user picks.
fn export(app: &mut WordApp, form: &mut ThemeForm) {
    let name = match theme_file::valid_name(&form.draft.name) {
        Ok(name) => name,
        Err(e) => {
            form.error = e;
            return;
        }
    };
    let text = theme_file::to_text(&CustomTheme { name: name.clone(), palette: form.draft.palette() });
    let req = crate::FileDialogRequest::Save { name: format!("{name}.{}", theme_file::EXTENSION), dir: None };
    let _ = app.ask_file(req, crate::file_dialogs::AfterPick::ThemeExport { name, draft: Some(text) });
}
