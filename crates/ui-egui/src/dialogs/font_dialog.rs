//! The Font dialog: the selection's character formatting, a page at a time, as Modify Style is
//! laid out.
//!
//! A side menu down the left picks the page (Font, Effects, Character Spacing, OpenType, Text
//! Effects), the page's fields fill the middle, and a preview on the right draws the selected
//! text as edited, through the document's own layout and renderer. The bottom bar has Set As
//! Default, a summary of the formatting, OK and Cancel.
//!
//! The fields Word's dialog always had are [`Dialog::Font`]'s own (OK sends those that changed,
//! #505); the pages' other fields are [`FontMore`]'s: what the selection's first character
//! resolves to when the dialog opened ([`FontMore::rc`]) and what the user changed
//! ([`FontMore::chr`], sent as it is). Formatting left alone stays as it is, also where the
//! selected text differs.

use egui::{Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};
use serde::Serialize;
use serde_json::{Value, json};
use warkah_doc::props::{EmphasisMark, Highlight, Ligatures, NumForm, NumSpacing, Underline};
use warkah_doc::resolve::ResolvedChar;
use warkah_doc::{CharProps, Rgb};

use super::chrome::buttons;
use super::font::{apply_font, font_box, font_sample_props, sample_paper};
use super::modify_style::pages::{SIZES, UNDERLINES, combo, heading};
use super::{Dialog, Tokens, WordApp, semibold};

/// The Font list's entries for the theme's fonts (Word's names): the body and the headings
/// font, which the text follows when the theme's fonts change.
pub const BODY: &str = "+Body";
pub const HEADINGS: &str = "+Headings";

/// The pages of the Font dialog, in the side menu's order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FontPage {
    #[default]
    Font,
    Effects,
    Spacing,
    OpenType,
    TextEffects,
}

/// Each page: its label and the ribbon icon drawn beside it.
pub const PAGES: [(FontPage, &str, &str); 5] = [
    (FontPage::Font, "Font", "fonts"),
    (FontPage::Effects, "Effects", "strike"),
    (FontPage::Spacing, "Character Spacing", "dimension"),
    (FontPage::OpenType, "OpenType", "case"),
    (FontPage::TextEffects, "Text Effects", "effects"),
];

impl FontPage {
    /// The page's heading and the line under it.
    fn title(self) -> (&'static str, &'static str) {
        match self {
            FontPage::Font => ("Font", "Font, style, size, colour and underline"),
            FontPage::Effects => ("Effects", "Strikethrough, raised and lowered text, caps and hidden text"),
            FontPage::Spacing => ("Character Spacing", "Scale, spacing, position and kerning"),
            FontPage::OpenType => ("OpenType Features", "Ligatures, number spacing and forms, stylistic sets"),
            FontPage::TextEffects => ("Text Effects", "Fill, outline, shadow, glow and reflection"),
        }
    }
}

/// The Font dialog's fields beyond [`Dialog::Font`]'s own.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FontMore {
    /// The selection's first character as it resolved when the dialog opened: what these
    /// fields show until changed.
    #[serde(skip)]
    pub rc: Box<ResolvedChar>,
    /// What the user changed among these fields, sent as it is.
    pub chr: CharProps,
    /// The complex-script font (Arabic, Hebrew…) as the font list names it, and its value when
    /// the dialog opened.
    pub font_cs: String,
    pub font_cs_was: String,
    /// The selected text, for the preview (its first 40 characters).
    pub sample: String,
    /// Set As Default's menu is open.
    pub menu: bool,
    /// The paragraph style of the selection's first paragraph, by its name.
    pub style_name: String,
}

/// The name of the paragraph style at the selection's start, as the interface shows it.
fn style_name(app: &WordApp) -> String {
    let s = &app.session;
    let (a, _) = s.sel.ordered();
    let id = s.doc.para_at(&a).and_then(|p| p.props.style.clone()).unwrap_or_else(|| "Normal".into());
    s.doc.styles.get(&id).map_or(id.clone(), crate::i18n::style_name)
}

impl FontMore {
    /// The fields for the window's selection (`text`, its selected text).
    pub fn read(app: &WordApp, text: &str) -> FontMore {
        let rc = warkah_engine::cmd::format::resolved_first(&app.session)
            .unwrap_or_else(|| app.session.doc.styles.resolve_char(None, &CharProps::default()));
        let font_cs = rc.font_cs.clone();
        let sample: String = text.chars().filter(|c| !c.is_control() && *c != '\u{FFFC}').take(40).collect();
        FontMore {
            rc: Box::new(rc),
            chr: CharProps::default(),
            font_cs_was: font_cs.clone(),
            font_cs,
            sample: sample.trim().to_string(),
            menu: false,
            style_name: style_name(app),
        }
    }

    /// The fields as they are now: what was resolved, with the changes on top.
    fn underline(&self) -> Underline {
        self.chr.underline.unwrap_or(self.rc.underline)
    }
}

/// The OpenType ligature choices, as Word's Font › Advanced lists them.
const LIGATURES: [(u8, &str); 5] =
    [(0, "None"), (1, "Standard only"), (2, "Standard and contextual"), (3, "Historical and discretional"), (4, "All")];

fn ligatures_of(n: u8) -> Ligatures {
    let l = |standard, contextual, historical, discretional| Ligatures { standard, contextual, historical, discretional };
    match n {
        0 => l(false, false, false, false),
        1 => l(true, false, false, false),
        2 => l(true, true, false, false),
        3 => l(false, false, true, true),
        _ => l(true, true, true, true),
    }
}

/// The choice a run's ligatures are (no setting: the shaper's standard and contextual).
fn ligature_choice(l: Option<Ligatures>) -> u8 {
    let Some(l) = l else { return 2 };
    (0..5).find(|n| ligatures_of(*n) == l).unwrap_or(2)
}

const NUM_SPACINGS: [(NumSpacing, &str); 3] =
    [(NumSpacing::Default, "Default"), (NumSpacing::Proportional, "Proportional"), (NumSpacing::Tabular, "Tabular")];
const NUM_FORMS: [(NumForm, &str); 3] = [(NumForm::Default, "Default"), (NumForm::Lining, "Lining"), (NumForm::OldStyle, "Old-style")];

/// Spacing and Position: normal, or more or less by an amount.
#[derive(Clone, Copy, PartialEq)]
enum Shift {
    Normal,
    More,
    Less,
}

const SCALES: [f32; 8] = [200.0, 150.0, 100.0, 90.0, 80.0, 66.0, 50.0, 33.0];

/// The dialog's size: as Modify Style's, smaller in a small window (the page then scrolls).
fn body_size(ctx: &egui::Context) -> Vec2 {
    let screen = ctx.content_rect().size();
    vec2((screen.x - 48.0).clamp(560.0, 880.0), (screen.y - 150.0).clamp(300.0, 540.0))
}

/// The dialog's body. Returns true to close.
pub(super) fn font_dialog(app: &mut WordApp, ui: &mut Ui, d: &mut Dialog) -> bool {
    let t = Tokens::get(ui.ctx());
    let size = body_size(ui.ctx());
    let nav_w = 168.0;
    let preview_w = (size.x * 0.34).clamp(200.0, 300.0);
    let gap = 12.0;
    let page_w = size.x - nav_w - preview_w - 2.0 * gap;
    ui.spacing_mut().item_spacing.y = 5.0;
    crate::rtl::horizontal_top(ui, |ui| {
        ui.spacing_mut().item_spacing.x = gap;
        side_menu(ui, d, vec2(nav_w, size.y), &t);
        ui.allocate_ui_with_layout(vec2(page_w, size.y), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(page_w);
            ui.set_height(size.y);
            let page = match d {
                Dialog::Font { page, .. } => *page,
                _ => FontPage::Font,
            };
            let (title, hint) = page.title();
            ui.label(egui::RichText::new(tl!(title)).font(semibold(15.0)).color(t.text));
            ui.label(egui::RichText::new(tl!(hint)).small().color(t.text_dim));
            ui.add_space(4.0);
            egui::ScrollArea::vertical().id_salt(("font_dialog_page", page)).auto_shrink([false, false]).show(ui, |ui| {
                ui.set_width(page_w - 14.0);
                match page {
                    FontPage::Font => font_page(app, ui, d),
                    FontPage::Effects => effects_page(ui, d),
                    FontPage::Spacing => spacing_page(ui, d),
                    FontPage::OpenType => opentype_page(ui, d),
                    FontPage::TextEffects => {
                        if let Dialog::Font { more, .. } = d {
                            text_effects_page(app, ui, more);
                        }
                    }
                }
            });
        });
        preview_panel(app, ui, d, vec2(preview_w, size.y), &t);
    });
    ui.add_space(4.0);
    ui.separator();
    let summary = summary(app, d);
    let mut scope = None;
    let (ok, cancel) = crate::rtl::horizontal_top(ui, |ui| {
        let what = match d {
            Dialog::Font { font, size, .. } => crate::i18n::fmt(tl!("{font}, {size} pt"), &[("font", font), ("size", size.trim())]),
            _ => String::new(),
        };
        set_as_default_button(app, ui, &what, &mut scope);
        ui.allocate_ui_with_layout(vec2((size.x - 340.0).max(80.0), 34.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.add(egui::Label::new(egui::RichText::new(summary).small().color(t.text_dim)).wrap());
        });
        buttons(ui, tl!("OK"))
    })
    .inner;
    if let Some(scope) = scope {
        set_default_font(app, d, scope);
        return true;
    }
    if ok {
        apply_font(app, d);
    }
    ok || cancel
}

/// The resolved formatting [`FontMore`]'s fields show: what was resolved with the text effects
/// as edited (the Text Effects page reads them from here).
fn shown(more: &FontMore) -> ResolvedChar {
    let mut rc = (*more.rc).clone();
    if more.chr.text_effects.is_some() {
        rc.text_effects.clone_from(&more.chr.text_effects);
    }
    rc
}

fn side_menu(ui: &mut Ui, d: &mut Dialog, size: Vec2, t: &Tokens) {
    let Dialog::Font { page, more, .. } = d else { return };
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter_at(r);
    p.rect_filled(r, 6.0, t.nav);
    let white = egui::Color32::WHITE;
    let title = if more.sample.is_empty() { tl!("At the cursor").to_string() } else { tl!("Selection").to_string() };
    p.text(pos2(r.min.x + 14.0, r.min.y + 14.0), egui::Align2::LEFT_TOP, &title, semibold(14.0), white);
    let quoted: String = more.sample.chars().take(18).collect();
    let line = if quoted.is_empty() {
        more.style_name.clone()
    } else {
        crate::i18n::fmt(tl!("“{text}” · {style}"), &[("text", &quoted), ("style", &more.style_name)])
    };
    p.text(pos2(r.min.x + 14.0, r.min.y + 34.0), egui::Align2::LEFT_TOP, &line, crate::theme::regular(11.5), white.gamma_multiply(0.85));
    let mut y = r.min.y + 60.0;
    for (pg, label, icon) in PAGES {
        let row = Rect::from_min_size(pos2(r.min.x + 6.0, y), vec2(r.width() - 12.0, 32.0));
        let resp = ui.interact(row, ui.scope_id().with(("font_dialog_nav", label)), Sense::click());
        let on = *page == pg;
        if on {
            p.rect_filled(row, 4.0, egui::Color32::from_white_alpha(46));
        } else if resp.hovered() {
            p.rect_filled(row, 4.0, egui::Color32::from_white_alpha(26));
        }
        let icon_r = Rect::from_center_size(pos2(row.min.x + 18.0, row.center().y), vec2(18.0, 18.0));
        crate::icons::paint(&p, icon_r, icon, white, white);
        let font = if on { semibold(13.0) } else { crate::theme::regular(13.0) };
        p.text(pos2(row.min.x + 36.0, row.center().y), egui::Align2::LEFT_CENTER, tl!(label), font, white);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, tl!(label)));
        if resp.clicked() {
            *page = pg;
        }
        y += 34.0;
    }
    let note = tl!("Changes apply to the selected text. Set As Default changes Normal text instead.");
    let galley = p.layout(note.to_string(), crate::theme::regular(11.0), white.gamma_multiply(0.85), r.width() - 28.0);
    let h = galley.size().y;
    if r.max.y - h - 12.0 > y + 8.0 {
        p.galley(pos2(r.min.x + 14.0, r.max.y - h - 12.0), galley, white);
    }
}

/// A font box with the theme's fonts first (+Body, +Headings), then the installed families.
fn theme_and_installed(app: &mut WordApp) -> Vec<String> {
    let mut fams = vec![BODY.to_string(), HEADINGS.to_string()];
    fams.extend(app.previews.families());
    fams
}

/// Runs the font box's extra entries (Add Font…, Load System Fonts) or returns the family picked.
fn picked_family(app: &mut WordApp, f: String) -> Option<String> {
    if f == crate::widgets::ADD_FONT {
        let _ = app.run("font.add", json!({}));
        None
    } else if f == crate::widgets::LOAD_SYSTEM_FONTS {
        let _ = app.run("font.loadSystem", json!({}));
        None
    } else {
        Some(f)
    }
}

/// A list box as Word's Font page has them: rows in a framed box `height` points tall, the
/// selected one filled; each row its label and, on the right, a note (a theme font's family,
/// "not installed"). The row clicked, if any.
fn list_box(ui: &mut Ui, id: &str, width: f32, height: f32, rows: &[(String, String, bool)], styles: &[(bool, bool)]) -> Option<usize> {
    let t = Tokens::get(ui.ctx());
    let mut picked = None;
    egui::Frame::new().fill(t.input).stroke(Stroke::new(1.0, t.input_border)).corner_radius(6.0).inner_margin(3.0).show(ui, |ui| {
        ui.set_width(width - 6.0);
        egui::ScrollArea::vertical().id_salt(("font_list", id)).max_height(height - 6.0).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, (label, note, on)) in rows.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
                if *on {
                    ui.painter().rect_filled(r, 4.0, t.nav);
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                } else if resp.hovered() {
                    ui.painter().rect_filled(r, 4.0, t.hover);
                }
                let (fg, dim) = if *on { (egui::Color32::WHITE, egui::Color32::WHITE.gamma_multiply(0.8)) } else { (t.text, t.text_dim) };
                let (bold, italic) = styles.get(i).copied().unwrap_or_default();
                let font = if bold { semibold(12.5) } else { crate::theme::regular(12.5) };
                let mut text = egui::RichText::new(label).font(font).color(fg);
                if italic {
                    text = text.italics();
                }
                let galley =
                    egui::WidgetText::from(text).into_galley(ui, Some(egui::TextWrapMode::Truncate), r.width() - 12.0, egui::FontSelection::Default);
                let at = pos2(r.min.x + 6.0, r.center().y - galley.size().y / 2.0);
                ui.painter().with_clip_rect(r).galley(at, galley, fg);
                if !note.is_empty() {
                    ui.painter().text(pos2(r.max.x - 6.0, r.center().y), egui::Align2::RIGHT_CENTER, note, crate::theme::regular(11.0), dim);
                }
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, *on, label));
                if *on && ui.ctx().memory(|m| !m.data.get_temp::<bool>(ui.scope_id().with(("scrolled", id))).unwrap_or(false)) {
                    resp.scroll_to_me(Some(egui::Align::Center));
                    ui.ctx().memory_mut(|m| m.data.insert_temp(ui.scope_id().with(("scrolled", id)), true));
                }
                if resp.clicked() {
                    picked = Some(i);
                }
            }
        });
    });
    picked
}

/// A swatch row: each colour a small square, the current one ringed; the colour clicked.
fn swatches(ui: &mut Ui, colors: &[Rgb], current: Option<Rgb>) -> Option<Rgb> {
    let t = Tokens::get(ui.ctx());
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        for c in colors {
            let (r, resp) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::click());
            ui.painter().rect(r, 3.0, crate::theme::c32(*c), Stroke::new(1.0, egui::Color32::from_black_alpha(56)), egui::StrokeKind::Inside);
            if current == Some(*c) {
                ui.painter().rect_stroke(r.expand(2.0), 4.0, Stroke::new(2.0, t.accent), egui::StrokeKind::Inside);
            }
            let hex = c.hex();
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &hex));
            if resp.on_hover_text(&hex).clicked() {
                picked = Some(*c);
            }
        }
    });
    picked
}

/// `c` mixed toward white (`to` 255) or black (0) by `f`.
fn mix(c: Rgb, to: u8, f: f32) -> Rgb {
    let m = |v: u8| (f32::from(v) + (f32::from(to) - f32::from(v)) * f).round().clamp(0.0, 255.0) as u8;
    Rgb(m(c.0), m(c.1), m(c.2))
}

/// The ten theme colours a palette shows (the document theme's dark, light and accents).
fn theme_row(app: &WordApp) -> Vec<Rgb> {
    let mut row: Vec<Rgb> = app.session.doc.settings.theme_colors.iter().copied().take(10).collect();
    while row.len() < 10 {
        row.push(Rgb(0x80, 0x80, 0x80));
    }
    row
}

/// Word's ten standard colours.
const STANDARD: [Rgb; 10] = [
    Rgb(0xC0, 0x00, 0x00),
    Rgb(0xFF, 0x00, 0x00),
    Rgb(0xFF, 0xC0, 0x00),
    Rgb(0xFF, 0xFF, 0x00),
    Rgb(0x92, 0xD0, 0x50),
    Rgb(0x00, 0xB0, 0x50),
    Rgb(0x00, 0xB0, 0xF0),
    Rgb(0x00, 0x70, 0xC0),
    Rgb(0x00, 0x20, 0x60),
    Rgb(0x70, 0x30, 0xA0),
];

/// The compact palette: the theme colours, two tints and a shade of them, and the standard
/// colours. The colour clicked.
fn palette(ui: &mut Ui, app: &WordApp, current: Option<Rgb>) -> Option<Rgb> {
    let theme = theme_row(app);
    let mut picked = None;
    ui.spacing_mut().item_spacing.y = 3.0;
    for row in [
        theme.clone(),
        theme.iter().map(|c| mix(*c, 255, 0.6)).collect(),
        theme.iter().map(|c| mix(*c, 255, 0.35)).collect(),
        theme.iter().map(|c| mix(*c, 0, 0.35)).collect(),
    ] {
        picked = picked.or(swatches(ui, &row, current));
    }
    ui.add_space(2.0);
    picked.or(swatches(ui, &STANDARD, current))
}

fn font_page(app: &mut WordApp, ui: &mut Ui, d: &mut Dialog) {
    let Dialog::Font { font, font_ea, asian, size, bold, italic, underline, color, more, .. } = d else { return };
    let prev = app.previews.font_preview_fn();
    let width = ui.available_width();
    let (style_w, size_w, gap) = (92.0, 58.0, 8.0);
    let font_w = (width - style_w - size_w - 2.0 * gap).max(140.0);
    let field = |ui: &mut Ui, text: &mut String, w: f32, name: &str| {
        let l = ui.label(name);
        ui.add(egui::TextEdit::singleline(text).desired_width(w - 12.0)).labelled_by(l.id);
    };
    crate::rtl::horizontal_top(ui, |ui| {
        ui.spacing_mut().item_spacing.x = gap;
        // Font: type to find, or pick from the list (the theme's fonts first).
        crate::rtl::vertical(ui, |ui| {
            ui.set_width(font_w);
            field(ui, font, font_w, tl!("Font"));
            let mut fams = theme_and_installed(app);
            let missing = !font.trim().is_empty() && !fams.iter().any(|f| f.eq_ignore_ascii_case(font.trim()));
            if missing {
                fams.insert(2, font.trim().to_string());
            }
            let s = &app.session.doc.settings;
            let typed = font.trim().to_lowercase();
            // Typing part of a name narrows the list; a whole name (or nothing) shows all of it.
            let narrow =
                !typed.is_empty() && !fams.iter().any(|f| f.to_lowercase() == typed) && fams.iter().any(|f| f.to_lowercase().starts_with(&typed));
            let rows: Vec<(String, String, bool)> = fams
                .iter()
                .filter(|f| !narrow || f.to_lowercase().starts_with(&typed))
                .map(|f| {
                    let note = match f.as_str() {
                        BODY => s.minor_font.clone(),
                        HEADINGS => s.major_font.clone(),
                        f if missing && f == font.trim() => tl!("not installed").to_string(),
                        _ => String::new(),
                    };
                    (f.clone(), note, f.eq_ignore_ascii_case(font.trim()))
                })
                .collect();
            if let Some(i) = list_box(ui, "font", font_w, 112.0, &rows, &[])
                && let Some((f, ..)) = rows.get(i)
            {
                *font = f.clone();
            }
        });
        crate::rtl::vertical(ui, |ui| {
            ui.set_width(style_w);
            let l = ui.label(tl!("Font style"));
            let mut shown = match (*bold, *italic) {
                (true, true) => tl!("Bold Italic"),
                (true, false) => tl!("Bold"),
                (false, true) => tl!("Italic"),
                _ => tl!("Regular"),
            }
            .to_string();
            ui.add_enabled(false, egui::TextEdit::singleline(&mut shown).desired_width(style_w - 12.0)).labelled_by(l.id);
            let styles = [("Regular", false, false), ("Italic", false, true), ("Bold", true, false), ("Bold Italic", true, true)];
            let rows: Vec<(String, String, bool)> =
                styles.iter().map(|(l, b, i)| (tl!(l).to_string(), String::new(), *bold == *b && *italic == *i)).collect();
            let looks: Vec<(bool, bool)> = styles.iter().map(|(_, b, i)| (*b, *i)).collect();
            if let Some((_, b, i)) = list_box(ui, "style", style_w, 112.0, &rows, &looks).and_then(|i| styles.get(i)) {
                *bold = *b;
                *italic = *i;
            }
        });
        crate::rtl::vertical(ui, |ui| {
            ui.set_width(size_w);
            field(ui, size, size_w, tl!("Size"));
            let now = size.trim().parse::<f32>().ok();
            let rows: Vec<(String, String, bool)> =
                SIZES.iter().map(|s| (super::modify_style::trim_points(*s), String::new(), now.is_some_and(|v| (v - s).abs() < 0.01))).collect();
            if let Some((l, ..)) = list_box(ui, "size", size_w, 112.0, &rows, &[]).and_then(|i| rows.get(i)) {
                *size = l.clone();
            }
        });
    });
    // The font missing here: shown as another, saved as itself.
    if font.as_str() != BODY && font.as_str() != HEADINGS {
        let stored = app.previews.font_stored(font);
        if let Some(shown) = app.font_dialog_warning(&stored) {
            ui.label(
                egui::RichText::new(crate::i18n::fmt(tl!("Not installed — shown as {font}"), &[("font", &shown)]))
                    .small()
                    .color(egui::Color32::from_rgb(0xB5, 0x65, 0x3A)),
            );
        }
    }
    ui.add_space(4.0);
    super::modify_style::pages::grid(ui, "font_scripts", |ui| {
        ui.label(tl!("Asian text font"));
        ui.add_enabled_ui(*asian, |ui| {
            let fams = app.previews.east_asian_families();
            let stored = app.previews.font_stored(font_ea);
            let latin = app.previews.font_stored(font);
            let warning = app.east_asian_font_box_warning(&stored, &latin);
            if let Some(f) = font_box(ui, ("fontdlg_asian", font_ea.as_str()), &fams, &*prev, warning.as_deref()).and_then(|f| picked_family(app, f))
            {
                *font_ea = f;
            }
        });
        ui.end_row();
        ui.label(tl!("Complex script font"));
        let fams = app.previews.families();
        if let Some(f) = font_box(ui, ("fontdlg_cs", more.font_cs.as_str()), &fams, &*prev, None).and_then(|f| picked_family(app, f)) {
            more.font_cs = f;
        }
        ui.end_row();
    });
    crate::rtl::horizontal_top(ui, |ui| {
        crate::rtl::vertical(ui, |ui| {
            heading(ui, tl!("Font color"));
            let auto = color.is_empty() || color == "auto";
            let t = Tokens::get(ui.ctx());
            let r = ui.add(
                egui::Button::new(egui::RichText::new(format!("■ {}", tl!("Automatic"))).color(if auto { t.accent_text } else { t.text }))
                    .selected(auto),
            );
            if r.clicked() {
                *color = "auto".into();
            }
            if let Some(c) = palette(ui, app, Rgb::parse(color)) {
                *color = c.hex();
            }
        });
        ui.add_space(14.0);
        crate::rtl::vertical(ui, |ui| {
            heading(ui, tl!("Underline"));
            ui.label(tl!("Style"));
            if let Some(u) = combo(ui, "font_underline", 160.0, more.underline(), &UNDERLINES, tl!("Underline style:")) {
                more.chr.underline = Some(u);
                *underline = u != Underline::None;
            }
            let l = ui.label(tl!("Colour"));
            let current = more.chr.underline_color.or(more.rc.underline_color);
            let shown = current.map_or_else(|| tl!("Automatic").to_string(), Rgb::hex);
            ui.add_enabled_ui(more.underline() != Underline::None, |ui| {
                let r = craft_ui::ComboBox::from_id_salt("font_underline_color").width(160.0).selected_text(shown).show_ui(ui, |ui| {
                    if ui.selectable_label(current.is_none(), tl!("Automatic")).clicked() {
                        more.chr.underline_color = None;
                    }
                    if let Some(c) = palette(ui, app, current) {
                        more.chr.underline_color = Some(c);
                    }
                });
                let _ = r.response.labelled_by(l.id);
            });
        });
    });
}

/// A tile for an on/off effect: its sample drawn as the effect does, its name under it.
fn effect_tile(ui: &mut Ui, label: &str, sample: egui::RichText, on: bool, width: f32) -> bool {
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(width, 56.0), Sense::click());
    let fill = if on {
        t.checked
    } else if resp.hovered() {
        t.hover
    } else {
        t.input
    };
    ui.painter().rect(r, 6.0, fill, Stroke::new(1.0, if on { t.accent } else { t.input_border }), egui::StrokeKind::Inside);
    let mut job = egui::text::LayoutJob::default();
    sample.color(t.text).append_to(&mut job, ui.style(), egui::FontSelection::FontId(crate::theme::regular(17.0)), egui::Align::Center);
    let g = ui.painter().layout_job(job);
    // Centred in the space above the name.
    let job_pos = pos2(r.center().x - g.size().x / 2.0, r.min.y + (r.height() - 18.0 - g.size().y) / 2.0 + 2.0);
    ui.painter().galley(job_pos, g, t.text);
    ui.painter().text(pos2(r.center().x, r.max.y - 8.0), egui::Align2::CENTER_BOTTOM, label, crate::theme::regular(11.5), t.text_dim);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, label));
    resp.clicked()
}

fn effects_page(ui: &mut Ui, d: &mut Dialog) {
    let Dialog::Font { strike, sup, sub, small_caps, caps, hidden, more, .. } = d else { return };
    let rc = (*more.rc).clone();
    let dstrike = more.chr.double_strike.unwrap_or(rc.double_strike);
    let outline = more.chr.outline.unwrap_or(rc.outline);
    let emboss = more.chr.emboss.unwrap_or(rc.emboss);
    let tiles: [(&str, egui::RichText, bool); 9] = [
        ("Strikethrough", egui::RichText::new("abc").strikethrough(), *strike),
        ("Double strike", egui::RichText::new("abc").strikethrough(), dstrike),
        ("Superscript", egui::RichText::new("x²"), *sup),
        ("Subscript", egui::RichText::new("H2O").small(), *sub),
        ("Small caps", egui::RichText::new("ABC").small(), *small_caps),
        ("All caps", egui::RichText::new("ABC"), *caps),
        ("Hidden", egui::RichText::new("abc").underline().weak(), *hidden),
        ("Outline", egui::RichText::new("Abc").strong(), outline),
        ("Emboss", egui::RichText::new("Abc").weak(), emboss),
    ];
    let width = ((ui.available_width() - 16.0) / 3.0).clamp(90.0, 160.0);
    let mut clicked = None;
    egui::Grid::new("font_effects").num_columns(3).spacing([8.0, 8.0]).show(ui, |ui| {
        for (i, (label, sample, on)) in tiles.into_iter().enumerate() {
            if effect_tile(ui, tl!(label), sample, on, width) {
                clicked = Some((i, !on));
            }
            if i % 3 == 2 {
                ui.end_row();
            }
        }
    });
    // Pairs turn each other off, as in Word.
    if let Some((i, on)) = clicked {
        match i {
            0 => {
                *strike = on;
                if on {
                    more.chr.double_strike = Some(false);
                }
            }
            1 => {
                more.chr.double_strike = Some(on);
                if on {
                    *strike = false;
                }
            }
            2 => {
                *sup = on;
                if on {
                    *sub = false;
                }
            }
            3 => {
                *sub = on;
                if on {
                    *sup = false;
                }
            }
            4 => {
                *small_caps = on;
                if on {
                    *caps = false;
                }
            }
            5 => {
                *caps = on;
                if on {
                    *small_caps = false;
                }
            }
            6 => *hidden = on,
            7 => more.chr.outline = Some(on),
            _ => {
                more.chr.emboss = Some(on);
                if on {
                    more.chr.engrave = Some(false);
                }
            }
        }
    }
    ui.label(egui::RichText::new(tl!("Superscript and Subscript, and Small caps and All caps, turn each other off, as in Word.")).small().weak());
    super::modify_style::pages::grid(ui, "font_marks", |ui| {
        ui.label(tl!("Emphasis mark:"));
        let marks: Vec<(EmphasisMark, &str)> = EmphasisMark::ALL.iter().map(|m| (*m, emphasis_label(*m))).collect();
        if let Some(m) = combo(ui, "font_emphasis", 150.0, more.chr.emphasis.unwrap_or(rc.emphasis), &marks, tl!("Emphasis mark:")) {
            more.chr.emphasis = Some(m);
        }
        ui.end_row();
        ui.label(tl!("Highlight:"));
        let current = more
            .chr
            .highlight
            .or_else(|| rc.highlight.and_then(|c| Highlight::ALL.into_iter().find(|h| h.rgb() == Some(c))))
            .unwrap_or(Highlight::None);
        let names: Vec<(Highlight, String)> = Highlight::ALL.iter().map(|h| (*h, highlight_label(*h))).collect();
        let colors: Vec<(Highlight, &str)> = names.iter().map(|(h, n)| (*h, n.as_str())).collect();
        if let Some(h) = combo(ui, "font_highlight", 150.0, current, &colors, tl!("Highlight:")) {
            more.chr.highlight = Some(h);
        }
        ui.end_row();
    });
}

/// A highlight colour's name: Word's (`darkYellow` → Dark Yellow), No Color for none.
fn highlight_label(h: Highlight) -> String {
    if h == Highlight::None {
        return "No Color".into();
    }
    let mut out = String::new();
    for (i, c) in h.ooxml().chars().enumerate() {
        if i == 0 {
            out.extend(c.to_uppercase());
        } else if c.is_uppercase() {
            out.push(' ');
            out.push(c);
        } else {
            out.push(c);
        }
    }
    out
}

fn emphasis_label(m: EmphasisMark) -> &'static str {
    match m {
        EmphasisMark::None => "(none)",
        EmphasisMark::Dot => "Dot above",
        EmphasisMark::Comma => "Comma",
        EmphasisMark::Circle => "Circle",
        EmphasisMark::UnderDot => "Dot below",
    }
}

/// Normal, More (Expanded, Raised) or Less (Condensed, Lowered) by an amount in points.
fn shift_row(ui: &mut Ui, id: &str, label: &str, names: [&str; 3], value: f32) -> Option<f32> {
    let mut out = None;
    let l = ui.label(tl!(label));
    let shift = if value > 0.0 {
        Shift::More
    } else if value < 0.0 {
        Shift::Less
    } else {
        Shift::Normal
    };
    ui.horizontal(|ui| {
        let items = [(Shift::Normal, names[0]), (Shift::More, names[1]), (Shift::Less, names[2])];
        if let Some(s) = combo(ui, id, 120.0, shift, &items, tl!(label)) {
            let by = if value == 0.0 { 1.0 } else { value.abs() };
            out = Some(match s {
                Shift::Normal => 0.0,
                Shift::More => by,
                Shift::Less => -by,
            });
        }
        let by = ui.label(tl!("By:"));
        let mut amount = value.abs();
        if ui
            .add_enabled(
                shift != Shift::Normal,
                egui::DragValue::new(&mut amount).speed(0.1).range(0.0..=1584.0).max_decimals(2).suffix(format!(" {}", tl!("pt"))),
            )
            .labelled_by(by.id)
            .changed()
        {
            out = Some(if shift == Shift::Less { -amount } else { amount });
        }
    });
    let _ = l;
    ui.end_row();
    out
}

fn spacing_page(ui: &mut Ui, d: &mut Dialog) {
    let Dialog::Font { spacing, kern, kern_at, more, .. } = d else { return };
    let rc = (*more.rc).clone();
    super::modify_style::pages::grid(ui, "font_spacing", |ui| {
        ui.label(tl!("Scale:"));
        let scale = more.chr.scale.unwrap_or(rc.scale).round() as i32;
        // Word's scales, and the text's own when it is another.
        let mut values: Vec<i32> = SCALES.iter().map(|s| *s as i32).collect();
        if !values.contains(&scale) {
            values.push(scale);
            values.sort_unstable_by(|a, b| b.cmp(a));
        }
        let items: Vec<(i32, String)> = values.iter().map(|v| (*v, format!("{v}%"))).collect();
        let refs: Vec<(i32, &str)> = items.iter().map(|(v, n)| (*v, n.as_str())).collect();
        if let Some(v) = combo(ui, "font_scale", 120.0, scale, &refs, tl!("Scale:")) {
            more.chr.scale = Some(v as f32);
        }
        ui.end_row();
        if let Some(v) = shift_row(ui, "font_spacing_kind", "Spacing:", ["Normal", "Expanded", "Condensed"], *spacing) {
            *spacing = v;
        }
        let position = more.chr.position.unwrap_or(rc.position);
        if let Some(v) = shift_row(ui, "font_position_kind", "Position:", ["Normal", "Raised", "Lowered"], position) {
            more.chr.position = Some(v);
        }
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let label = tl!("Kerning for fonts:");
        match kern {
            Some(on) => {
                ui.checkbox(on, label);
            }
            None => {
                // The selected text differs: neither on nor off until clicked.
                let mut on = false;
                if ui.add(egui::Checkbox::new(&mut on, label).indeterminate(true)).changed() {
                    *kern = Some(true);
                }
            }
        }
        let l = ui.label(tl!("Points and above"));
        ui.add_enabled(kern.unwrap_or(false), egui::DragValue::new(kern_at).speed(0.5).range(1.0..=1638.0).max_decimals(1)).labelled_by(l.id);
    });
    ui.add_space(6.0);
    ui.label(egui::RichText::new(tl!("Spacing and Position are in points, as in Word.")).small().weak());
}

fn opentype_page(ui: &mut Ui, d: &mut Dialog) {
    let Dialog::Font { more, .. } = d else { return };
    let rc = (*more.rc).clone();
    super::modify_style::pages::grid(ui, "font_opentype", |ui| {
        ui.label(tl!("Ligatures:"));
        let lig = ligature_choice(more.chr.ligatures.or(rc.ligatures));
        if let Some(n) = combo(ui, "font_ligatures", 210.0, lig, &LIGATURES, tl!("Ligatures:")) {
            more.chr.ligatures = Some(ligatures_of(n));
        }
        ui.end_row();
        ui.label(tl!("Number spacing:"));
        let ns = more.chr.num_spacing.or(rc.num_spacing).unwrap_or_default();
        if let Some(v) = combo(ui, "font_num_spacing", 210.0, ns, &NUM_SPACINGS, tl!("Number spacing:")) {
            more.chr.num_spacing = Some(v);
        }
        ui.end_row();
        ui.label(tl!("Number forms:"));
        let nf = more.chr.num_form.or(rc.num_form).unwrap_or_default();
        if let Some(v) = combo(ui, "font_num_forms", 210.0, nf, &NUM_FORMS, tl!("Number forms:")) {
            more.chr.num_form = Some(v);
        }
        ui.end_row();
        ui.label(tl!("Stylistic sets:"));
        let mask = more.chr.stylistic_sets.unwrap_or(rc.stylistic_sets);
        let current = warkah_doc::props::stylistic_sets(mask).next().unwrap_or(0);
        let names: Vec<(u8, String)> = std::iter::once((0u8, tl!("Default").to_string()))
            .chain((1..=warkah_doc::props::MAX_STYLISTIC_SET).map(|n| (n, n.to_string())))
            .collect();
        let refs: Vec<(u8, &str)> = names.iter().map(|(n, s)| (*n, s.as_str())).collect();
        if let Some(n) = combo(ui, "font_stylistic_sets", 210.0, current, &refs, tl!("Stylistic sets:")) {
            more.chr.stylistic_sets = Some(if n == 0 { 0 } else { 1 << (n - 1) });
        }
        ui.end_row();
    });
    let mut calt = more.chr.contextual_alternates.or(rc.contextual_alternates).unwrap_or(true);
    if ui.checkbox(&mut calt, tl!("Use contextual alternates")).changed() {
        more.chr.contextual_alternates = Some(calt);
    }
    ui.add_space(6.0);
    ui.label(egui::RichText::new(tl!("A font that doesn't have a feature is drawn without it.")).small().weak());
}

/// The Text Effects page's shadows: none, and four of the model's presets, each shown by a tile.
const SHADOWS: [(&str, &str); 5] =
    [("", "None"), ("offsetBottomRight", "Outer"), ("offsetBottom", "Below"), ("offsetLeft", "Left"), ("offsetCenter", "Soft")];

/// The Text Effects page, as designed: the fill's colour, the outline, glow and reflection, and
/// the shadows as tiles. What changes goes into `more.chr.text_effects`.
fn text_effects_page(app: &mut WordApp, ui: &mut Ui, more: &mut FontMore) {
    use warkah_doc::effects::{Glow, Shadow};
    use warkah_doc::wordart::{Reflection, TextEffects, TextFill, TextOutline};
    let before: TextEffects = shown(more).text_effects.as_deref().cloned().unwrap_or_default();
    let mut te = before.clone();
    let t = Tokens::get(ui.ctx());
    crate::rtl::horizontal_top(ui, |ui| {
        crate::rtl::vertical(ui, |ui| {
            heading(ui, tl!("Text fill"));
            let current = te.fill.as_ref().and_then(TextFill::main_color);
            ui.horizontal(|ui| {
                if ui.selectable_label(te.fill.is_none(), tl!("Automatic")).clicked() {
                    te.fill = None;
                }
                if ui.selectable_label(matches!(te.fill, Some(TextFill::None)), tl!("No fill")).clicked() {
                    te.fill = Some(TextFill::None);
                }
            });
            if let Some(c) = swatches(ui, &theme_row(app), current) {
                te.fill = Some(TextFill::Solid { color: c, transparency: 0.0 });
            }
            heading(ui, tl!("Outline"));
            let on = te.outline.is_some();
            let items = [(false, "No outline"), (true, "Solid line")];
            if let Some(v) = combo(ui, "font_te_outline", 160.0, on, &items, tl!("Outline")) {
                te.outline = v.then_some(TextOutline { color: Some(Rgb(0x24, 0x24, 0x24)), width: 0.75, transparency: 0.0 });
            }
        });
        ui.add_space(14.0);
        crate::rtl::vertical(ui, |ui| {
            ui.set_width(180.0);
            heading(ui, tl!("Glow"));
            let mut size = te.glow.map_or(0.0, |g| g.size);
            let l = ui.label(crate::i18n::fmt(tl!("Size · {n} pt"), &[("n", &super::modify_style::trim_points(size))]));
            ui.spacing_mut().slider_width = 170.0;
            // The theme's widget fill is white: the slider's rail in the border colour, so it shows.
            ui.visuals_mut().widgets.inactive.bg_fill = t.input_border;
            ui.visuals_mut().selection.bg_fill = t.accent;
            if ui.add(egui::Slider::new(&mut size, 0.0..=18.0).show_value(false).trailing_fill(true)).labelled_by(l.id).changed() {
                te.glow = (size > 0.0).then(|| Glow { size, ..te.glow.unwrap_or_default() });
            }
            ui.label(tl!("Reflection"));
            let cur = match te.reflection {
                None => 0u8,
                Some(r) if r.size <= 30.0 => 1,
                Some(_) => 2,
            };
            let items = [(0u8, "None"), (1, "Tight"), (2, "Half")];
            if let Some(v) = combo(ui, "font_te_reflection", 160.0, cur, &items, tl!("Reflection")) {
                te.reflection = match v {
                    0 => None,
                    1 => Some(Reflection { size: 25.0, ..Reflection::default() }),
                    _ => Some(Reflection { size: 50.0, ..Reflection::default() }),
                };
            }
        });
    });
    heading(ui, tl!("Shadow"));
    let current = SHADOWS.iter().find(|(id, _)| if id.is_empty() { te.shadow.is_none() } else { te.shadow == Shadow::preset(id) }).map(|(id, _)| *id);
    ui.horizontal(|ui| {
        for (id, label) in SHADOWS {
            let on = current == Some(id);
            let (r, resp) = ui.allocate_exact_size(vec2(62.0, 54.0), Sense::click());
            let fill = if on {
                t.checked
            } else if resp.hovered() {
                t.hover
            } else {
                t.input
            };
            ui.painter().rect(r, 8.0, fill, Stroke::new(1.0, if on { t.accent } else { t.input_border }), egui::StrokeKind::Inside);
            let at = pos2(r.center().x, r.min.y + 20.0);
            let blue = egui::Color32::from_rgb(0x0F, 0x47, 0x61);
            if let Some(s) = Shadow::preset(id) {
                // The shadow's direction at 2.5 px; one with no distance spreads round the letters.
                let (dx, dy) = s.offset();
                let len = (dx * dx + dy * dy).sqrt();
                let off = if len > 0.01 { (dx / len * 2.5, dy / len * 2.5) } else { (0.0, 0.0) };
                let soft = len <= 0.01;
                let shade = egui::Color32::from_black_alpha(if soft { 60 } else { 90 });
                let spreads: &[(f32, f32)] = if soft { &[(-1.5, 0.0), (1.5, 0.0), (0.0, -1.5), (0.0, 1.5)] } else { &[(0.0, 0.0)] };
                for spread in spreads {
                    ui.painter().text(
                        pos2(at.x + off.0 + spread.0, at.y + off.1 + spread.1),
                        egui::Align2::CENTER_CENTER,
                        "Aa",
                        semibold(18.0),
                        shade,
                    );
                }
            }
            ui.painter().text(at, egui::Align2::CENTER_CENTER, "Aa", semibold(18.0), blue);
            ui.painter().text(pos2(r.center().x, r.max.y - 7.0), egui::Align2::CENTER_BOTTOM, tl!(label), crate::theme::regular(11.0), t.text_dim);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, tl!(label)));
            if resp.clicked() {
                te.shadow = Shadow::preset(id);
            }
        }
    });
    if te != before {
        let empty = te.fill.is_none() && te.outline.is_none() && te.shadow.is_none() && te.glow.is_none() && te.reflection.is_none();
        more.chr.text_effects = (!empty).then(|| Box::new(te));
    }
}

/// The sample's formatting: the dialog's own fields, with the pages' other changes on top.
fn sample_props(app: &mut WordApp, d: &Dialog) -> CharProps {
    let Dialog::Font { font, size, color, bold, italic, underline, strike, small_caps, caps, hidden, spacing, sup, sub, more, .. } = d else {
        return CharProps::default();
    };
    let shown_font = if font == BODY || font == HEADINGS {
        let s = &app.session.doc.settings;
        if font == BODY { s.minor_font.clone() } else { s.major_font.clone() }
    } else {
        font.clone()
    };
    let mut p = font_sample_props(
        app,
        sample_paper(app),
        &shown_font,
        size,
        color,
        (*bold, *italic, *underline, *strike),
        (*small_caps, *caps, *hidden),
        *spacing,
    );
    let mut extra = more.chr.clone();
    // The sample is never hidden or shifted off its box.
    extra.position = None;
    p.overlay(&extra);
    if !more.font_cs.is_empty() {
        p.font_cs = Some(app.previews.font_stored(&more.font_cs));
    }
    p.vert_align = Some(if *sup {
        warkah_doc::props::VertAlign::Superscript
    } else if *sub {
        warkah_doc::props::VertAlign::Subscript
    } else {
        warkah_doc::props::VertAlign::Baseline
    });
    p
}

/// One line or paragraph of the preview drawn by the document's renderer: `para` laid out
/// `w`×`h` points, cached under `key`; with `baseline`, also the row (points from the top) its
/// ink stands on, for a baseline drawn under it.
fn preview_image(
    app: &mut WordApp,
    ui: &Ui,
    key: &str,
    para: warkah_doc::Paragraph,
    (w, h): (f32, f32),
) -> Option<(egui::TextureHandle, Option<f32>)> {
    let ppp = ui.ctx().pixels_per_point();
    let ctx = ui.ctx().clone();
    let bid = egui::Id::unique(("font_preview_baseline", key));
    let tex = app.previews.get_or(ui.ctx(), key, || {
        let img = crate::previews::snippet(&warkah_doc::Document::new(), para, w, h, ppp, 2.0)?;
        let [iw, ih] = img.size;
        let inked =
            |y: usize| img.pixels.get(y * iw..(y + 1) * iw).is_some_and(|row| row.iter().any(|p| p.a() > 0 && p.r().min(p.g()).min(p.b()) < 160));
        if let Some(bottom) = (0..ih).rev().find(|y| inked(*y)) {
            ctx.data_mut(|d| d.insert_temp(bid, (bottom + 1) as f32 / ppp));
        }
        Some(img)
    })?;
    let base = ui.ctx().data(|d| d.get_temp::<f32>(bid));
    Some((tex, base))
}

/// Draws a preview image at `at` (its top left, or its top centre when `centred`), clipped to
/// `clip`; returns the rectangle drawn.
fn draw_image(p: &egui::Painter, tex: &egui::TextureHandle, ppp: f32, at: egui::Pos2, centred: bool, clip: Rect) -> Rect {
    let sz = tex.size_vec2() / ppp;
    let min = if centred { pos2(at.x - sz.x / 2.0, at.y) } else { at };
    let r = Rect::from_min_size(min, sz);
    p.with_clip_rect(clip).image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
    r
}

/// The preview, as designed: the selected text in its sentence between grey lines, then what
/// the page changes (the text large; letters and their baseline for Character Spacing; figures
/// and letter pairs for OpenType), and a line on the font.
fn preview_panel(app: &mut WordApp, ui: &mut Ui, d: &Dialog, size: Vec2, t: &Tokens) {
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter_at(r);
    p.rect_filled(r, 6.0, t.panel);
    p.rect_stroke(r, 6.0, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
    p.text(pos2(r.min.x + 12.0, r.min.y + 10.0), egui::Align2::LEFT_TOP, tl!("Preview").to_uppercase(), semibold(11.0), t.accent_text);
    p.text(pos2(r.max.x - 12.0, r.min.y + 10.0), egui::Align2::RIGHT_TOP, tl!("Your selected text"), crate::theme::regular(11.0), t.text_dim);
    let page_r = Rect::from_min_max(pos2(r.min.x + 10.0, r.min.y + 32.0), pos2(r.max.x - 10.0, r.max.y - 10.0));
    p.rect(page_r, 3.0, crate::previews::preview_tint(t, false), Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
    let inner = page_r.shrink(12.0);
    if inner.width() < 40.0 || inner.height() < 80.0 {
        return;
    }
    let Dialog::Font { font, more, page, .. } = d else { return };
    let ppp = ui.ctx().pixels_per_point();
    let w = inner.width();
    let props = sample_props(app, d);
    let text = if more.sample.is_empty() { tl!("AaBbYyZz").to_string() } else { more.sample.clone() };
    let bar = |y: f32, f: f32| {
        p.rect_filled(Rect::from_min_size(pos2(inner.min.x, y), vec2(w * f, 5.0)), 2.5, egui::Color32::from_gray(0xD6));
    };
    let mut y = inner.min.y;
    bar(y, 1.0);
    y += 12.0;
    // The selected text in its sentence, at its own size (up to 16 pt).
    let small = CharProps { size: Some(props.size.unwrap_or(12.0).clamp(10.0, 16.0)), ..props.clone() };
    let lead = format!("{} ", tl!("This report covers"));
    let tail = format!(" {}", tl!("of the periodic supervision."));
    let key = format!("fontdlg-context:{text}:{small:?}:{w}:{ppp}");
    let grey = CharProps { size: Some(12.0), color: Some(warkah_doc::TextColor::Rgb(Rgb(0x26, 0x26, 0x26))), ..Default::default() };
    let mut para = warkah_doc::Paragraph::with_text(&format!("{lead}{text}{tail}"), grey);
    let a = lead.chars().count();
    let b = a + text.chars().count();
    let s = small.clone();
    let _ = para.format(a, b, &|c| *c = s.clone());
    para.props.space_before = Some(0.0);
    para.props.space_after = Some(0.0);
    if let Some((tex, _)) = preview_image(app, ui, &key, para, (w, 52.0)) {
        y = draw_image(&p, &tex, ppp, pos2(inner.min.x, y), false, inner).max.y.min(y + 52.0) + 2.0;
    }
    bar(y, 0.82);
    y += 14.0;
    p.line_segment([pos2(inner.min.x, y), pos2(inner.max.x, y)], Stroke::new(1.0, t.border));
    y += 8.0;
    // The font's line at the foot.
    let note = font_note(app, font);
    let galley = p.layout(note, crate::theme::regular(11.5), t.text_dim, w);
    let foot = inner.max.y - galley.size().y;
    p.line_segment([pos2(inner.min.x, foot - 8.0), pos2(inner.max.x, foot - 8.0)], Stroke::new(1.0, t.border));
    p.galley(pos2(inner.min.x, foot), galley, t.text_dim);
    let area = Rect::from_min_max(pos2(inner.min.x, y), pos2(inner.max.x, foot - 14.0));
    if area.height() < 30.0 {
        return;
    }
    let line = |app: &mut WordApp, key: &str, text: &str, props: &CharProps, h: f32, centre: bool| {
        let mut para = warkah_doc::Paragraph::with_text(text, props.clone());
        if centre {
            para.props.align = Some(warkah_doc::props::Align::Center);
        }
        para.props.space_before = Some(0.0);
        para.props.space_after = Some(0.0);
        preview_image(app, ui, key, para, (w, h))
    };
    match page {
        FontPage::Spacing => {
            // Letters whose spacing shows, on their baseline.
            let pt = 30.0;
            let big = CharProps { size: Some(pt), ..props.clone() };
            let key = format!("fontdlg-ava:{big:?}:{w}:{ppp}");
            if let Some((tex, base)) = line(app, &key, "AVA To", &big, pt * 1.6, false) {
                let drawn = draw_image(&p, &tex, ppp, area.min, false, area);
                if let Some(b) = base {
                    let by = drawn.min.y + b;
                    let mut x = area.min.x;
                    while x < area.max.x {
                        p.line_segment(
                            [pos2(x, by), pos2((x + 4.0).min(area.max.x), by)],
                            Stroke::new(1.0, egui::Color32::from_rgb(0xB5, 0x65, 0x3A)),
                        );
                        x += 7.0;
                    }
                }
                let cap = p.layout(tl!("Dashed line: the baseline the text sits on").to_string(), crate::theme::regular(11.0), t.text_dim, w);
                p.galley(pos2(area.min.x, drawn.max.y + 4.0), cap, t.text_dim);
            }
        }
        FontPage::OpenType => {
            let figures = CharProps { size: Some(15.0), ..props.clone() };
            let key = format!("fontdlg-figures:{figures:?}:{w}:{ppp}");
            let mut y = area.min.y;
            for (i, text) in ["Rp 1.110.000", "Rp 8.865.250"].into_iter().enumerate() {
                if let Some((tex, _)) = line(app, &format!("{key}:{i}"), text, &figures, 24.0, false) {
                    y = draw_image(&p, &tex, ppp, pos2(area.min.x, y), false, area).max.y;
                }
            }
            let pairs = CharProps { size: Some(17.0), ..props.clone() };
            let key = format!("fontdlg-pairs:{pairs:?}:{w}:{ppp}");
            if let Some((tex, _)) = line(app, &key, "office · fluff · Th", &pairs, 28.0, false) {
                y = draw_image(&p, &tex, ppp, pos2(area.min.x, y + 4.0), false, area).max.y;
            }
            let on = more.chr.ligatures.or(more.rc.ligatures).is_none_or(|l| l.standard || l.contextual);
            let cap = if on { tl!("Ligatures on: “ff”, “ffi” and “Th” join.") } else { tl!("Ligatures off: every letter stands alone.") };
            let cap = p.layout(cap.to_string(), crate::theme::regular(11.0), t.text_dim, w);
            p.galley(pos2(area.min.x, y + 4.0), cap, t.text_dim);
        }
        _ => {
            // The text large, and a sample sentence, in the middle of what is left.
            let pt = (props.size.unwrap_or(12.0) * 2.0).clamp(18.0, 40.0);
            let big = CharProps { size: Some(pt), ..props.clone() };
            let key = format!("fontdlg-big:{text}:{big:?}:{w}:{ppp}");
            let sample = CharProps { size: Some(11.0), ..props.clone() };
            let key2 = format!("fontdlg-sample:{sample:?}:{w}:{ppp}");
            let big_h = pt * 1.5;
            let total = big_h + 24.0;
            let top = area.center().y - total / 2.0;
            if let Some((tex, _)) = line(app, &key, &text, &big, big_h, true) {
                draw_image(&p, &tex, ppp, pos2(area.center().x, top), true, area);
            }
            if let Some((tex, _)) = line(app, &key2, tl!("A sample sentence 0123456789"), &sample, 20.0, true) {
                draw_image(&p, &tex, ppp, pos2(area.center().x, top + big_h + 2.0), true, area);
            }
        }
    }
}

/// The preview's line on the font: the theme's font it is, or the face a missing font is shown
/// in, or its name.
fn font_note(app: &mut WordApp, font: &str) -> String {
    let s = &app.session.doc.settings;
    if font == BODY {
        return crate::i18n::fmt(
            tl!("+Body is the theme's font for body text. The document's theme decides which font is used: now {font}."),
            &[("font", &s.minor_font)],
        );
    }
    if font == HEADINGS {
        return crate::i18n::fmt(
            tl!("+Headings is the theme's font for headings. The document's theme decides which font is used: now {font}."),
            &[("font", &s.major_font)],
        );
    }
    let stored = app.previews.font_stored(font);
    match app.font_dialog_warning(&stored) {
        Some(shown) => crate::i18n::fmt(tl!("{font} is not installed: shown as {shown}, saved as {font}."), &[("font", font), ("shown", &shown)]),
        None => font.to_string(),
    }
}

/// The bottom bar's summary of the formatting as edited.
fn summary(app: &mut WordApp, d: &Dialog) -> String {
    let Dialog::Font { font, size, bold, italic, color, strike, sup, sub, small_caps, caps, hidden, more, .. } = d else { return String::new() };
    let s = &app.session.doc.settings;
    let shown = match font.as_str() {
        BODY => crate::i18n::fmt(tl!("{theme} ({font})"), &[("theme", BODY), ("font", &s.minor_font)]),
        HEADINGS => crate::i18n::fmt(tl!("{theme} ({font})"), &[("theme", HEADINGS), ("font", &s.major_font)]),
        f => f.to_string(),
    };
    let mut parts = vec![shown];
    if !size.trim().is_empty() {
        parts.push(crate::i18n::fmt(tl!("{size} pt"), &[("size", size.trim())]));
    }
    let style = match (*bold, *italic) {
        (true, true) => Some("Bold Italic"),
        (true, false) => Some("Bold"),
        (false, true) => Some("Italic"),
        _ => None,
    };
    parts.extend(style.map(|s| tl!(s).to_string()));
    if !color.is_empty() && color != "auto" {
        parts.push(format!("{} {color}", tl!("Font color:")));
    }
    if more.underline() != Underline::None {
        parts.push(tl!("Underline").to_string());
    }
    for (on, label) in [
        (*strike, "Strikethrough"),
        (*sup, "Superscript"),
        (*sub, "Subscript"),
        (*small_caps, "Small caps"),
        (*caps, "All caps"),
        (*hidden, "Hidden"),
    ] {
        if on {
            parts.push(tl!(label).to_string());
        }
    }
    parts.join(" · ")
}

/// The Font dialog's Set As Default: a menu of where the font and size become the default, as
/// Word asks. `scope` is what was picked (`document` or `all`). Greyed out, the reason on hover,
/// while the document can't change its default (Restrict Editing).
fn set_as_default_button(app: &WordApp, ui: &mut Ui, what: &str, scope: &mut Option<&'static str>) {
    let why = app.session.why_disabled("format.setDefault");
    let r = ui.add_enabled(why.is_none(), egui::Button::new(tl!("Set As Default")));
    let r = match why {
        Some(w) => r.on_disabled_hover_text(tl!(w)),
        None => r.on_hover_text(tl!("Make this font and size the default for Normal text")),
    };
    egui::Popup::menu(&r).show(|ui| {
        let t = Tokens::get(ui.ctx());
        ui.set_width(330.0);
        let head = crate::i18n::fmt(tl!("Make {what} the default for Normal text in:"), &[("what", what)]);
        ui.label(egui::RichText::new(head).small().color(t.text_dim));
        ui.add_space(2.0);
        for (id, title, hint) in [
            ("document", "This document only", "Headings and text with its own font stay as they are."),
            ("all", "This document and all new documents", "Remembered: every new blank document starts with it."),
        ] {
            let text = egui::RichText::new(format!("{}\n", tl!(title))).strong();
            let mut job = egui::text::LayoutJob::default();
            text.append_to(&mut job, ui.style(), egui::FontSelection::Default, egui::Align::LEFT);
            egui::RichText::new(tl!(hint)).small().color(t.text_dim).append_to(&mut job, ui.style(), egui::FontSelection::Default, egui::Align::LEFT);
            let r = ui.add(egui::Button::new(job).frame(false).min_size(vec2(320.0, 0.0)));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tl!(title)));
            if r.clicked() {
                *scope = Some(id);
            }
        }
    });
}

/// Set As Default: the dialog's font (+Body and +Headings as such, others by their stored
/// name) and size, for `scope`.
fn set_default_font(app: &mut WordApp, d: &Dialog, scope: &str) {
    let props = super::font::font_props(d);
    let mut v = serde_json::Map::new();
    if let Some(f) = props.get("font").and_then(Value::as_str).filter(|f| !f.trim().is_empty()) {
        let f = if f == BODY || f == HEADINGS { f.to_string() } else { app.previews.font_stored(f) };
        v.insert("font".into(), json!(f));
    }
    if let Some(sz) = props.get("size").filter(|s| s.is_number()) {
        v.insert("size".into(), sz.clone());
    }
    v.insert("scope".into(), json!(scope));
    if let Err(e) = app.run("format.setDefault", Value::Object(v)) {
        app.status(e);
    }
}
