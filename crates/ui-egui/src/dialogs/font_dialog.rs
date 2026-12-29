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

use super::chrome::{buttons, color_field};
use super::font::{apply_font, font_box, font_sample_props, sample_paper};
use super::modify_style::pages::{SIZES, UNDERLINES, combo, heading, text_effects};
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
                            let rc = shown(more);
                            text_effects(app, ui, &rc, &mut more.chr);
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
        set_as_default_button(app, ui, &mut scope);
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
    let line = if quoted.is_empty() { String::new() } else { crate::i18n::fmt(tl!("“{text}”"), &[("text", &quoted)]) };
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

fn font_page(app: &mut WordApp, ui: &mut Ui, d: &mut Dialog) {
    let Dialog::Font { font, font_ea, asian, size, bold, italic, underline, color, more, .. } = d else { return };
    let prev = app.previews.font_preview_fn();
    heading(ui, tl!("Font"));
    crate::rtl::horizontal_top(ui, |ui| {
        crate::rtl::vertical(ui, |ui| {
            let fams = theme_and_installed(app);
            let stored = app.previews.font_stored(font);
            let warning = if font == BODY || font == HEADINGS { None } else { app.font_dialog_warning(&stored) };
            if let Some(f) = font_box(ui, ("fontdlg_font", font.as_str()), &fams, &*prev, warning.as_deref()).and_then(|f| picked_family(app, f)) {
                *font = f;
            }
        });
        ui.add_space(8.0);
        crate::rtl::vertical(ui, |ui| {
            for (label, b, i) in [("Regular", false, false), ("Italic", false, true), ("Bold", true, false), ("Bold Italic", true, true)] {
                let mut text = egui::RichText::new(tl!(label));
                if b {
                    text = text.strong();
                }
                if i {
                    text = text.italics();
                }
                if ui.selectable_label(*bold == b && *italic == i, text).clicked() {
                    *bold = b;
                    *italic = i;
                }
            }
        });
    });
    ui.horizontal_wrapped(|ui| {
        let l = ui.label(tl!("Size:"));
        ui.add(egui::TextEdit::singleline(size).desired_width(48.0)).labelled_by(l.id);
        for s in SIZES {
            let label = super::modify_style::trim_points(s);
            let on = size.trim().parse::<f32>().is_ok_and(|v| (v - s).abs() < 0.01);
            if ui.selectable_label(on, label.clone()).clicked() {
                *size = label;
            }
        }
    });
    super::modify_style::pages::grid(ui, "font_scripts", |ui| {
        if *asian {
            ui.label(tl!("Asian text font:"));
            let fams = app.previews.east_asian_families();
            let stored = app.previews.font_stored(font_ea);
            let latin = app.previews.font_stored(font);
            let warning = app.east_asian_font_box_warning(&stored, &latin);
            if let Some(f) = font_box(ui, ("fontdlg_asian", font_ea.as_str()), &fams, &*prev, warning.as_deref()).and_then(|f| picked_family(app, f))
            {
                *font_ea = f;
            }
            ui.end_row();
        }
        ui.label(tl!("Complex script font:"));
        let fams = app.previews.families();
        if let Some(f) = font_box(ui, ("fontdlg_cs", more.font_cs.as_str()), &fams, &*prev, None).and_then(|f| picked_family(app, f)) {
            more.font_cs = f;
        }
        ui.end_row();
    });
    let theme = app.session.doc.settings.theme_colors.clone();
    crate::rtl::horizontal_top(ui, |ui| {
        crate::rtl::vertical(ui, |ui| {
            heading(ui, tl!("Font color"));
            if ui.selectable_label(color.is_empty() || color == "auto", tl!("Automatic")).clicked() {
                *color = "auto".into();
            }
            crate::widgets::set_current_pick(ui.ctx(), Some(color.clone()).filter(|c| !c.is_empty()));
            let picked = crate::widgets::color_grid(ui, &theme);
            crate::widgets::set_current_pick(ui.ctx(), None);
            if let Some(c) = picked {
                *color = c;
            }
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(tl!("Other:")).small());
                color_field(ui, &theme, color, "Automatic", "auto");
            });
        });
        ui.add_space(14.0);
        crate::rtl::vertical(ui, |ui| {
            heading(ui, tl!("Underline"));
            ui.label(tl!("Underline style:"));
            if let Some(u) = combo(ui, "font_underline", 150.0, more.underline(), &UNDERLINES, tl!("Underline style:")) {
                more.chr.underline = Some(u);
                *underline = u != Underline::None;
            }
            ui.label(tl!("Underline color:"));
            let mut hex = more.chr.underline_color.or(more.rc.underline_color).map(Rgb::hex).unwrap_or_default();
            let before = hex.clone();
            ui.add_enabled_ui(more.underline() != Underline::None, |ui| color_field(ui, &theme, &mut hex, "Automatic", ""));
            if hex != before {
                more.chr.underline_color = Rgb::parse(&hex);
            }
        });
    });
}

/// A tile for an on/off effect: its sample drawn as the effect does, its name under it.
fn effect_tile(ui: &mut Ui, label: &str, sample: egui::RichText, on: bool) -> bool {
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(112.0, 52.0), Sense::click());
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
    let shadow = more.chr.shadow.unwrap_or(rc.shadow);
    let emboss = more.chr.emboss.unwrap_or(rc.emboss);
    let engrave = more.chr.engrave.unwrap_or(rc.engrave);
    let tiles: [(&str, egui::RichText, bool); 11] = [
        ("Strikethrough", egui::RichText::new("abc").strikethrough(), *strike),
        ("Double strike", egui::RichText::new("abc").strikethrough(), dstrike),
        ("Superscript", egui::RichText::new("x²"), *sup),
        ("Subscript", egui::RichText::new("H2O").small(), *sub),
        ("Small caps", egui::RichText::new("ABC").small(), *small_caps),
        ("All caps", egui::RichText::new("ABC"), *caps),
        ("Hidden", egui::RichText::new("abc").underline().weak(), *hidden),
        ("Outline", egui::RichText::new("Abc").strong(), outline),
        ("Shadow", egui::RichText::new("Abc").strong(), shadow),
        ("Emboss", egui::RichText::new("Abc").weak(), emboss),
        ("Engrave", egui::RichText::new("Abc").weak(), engrave),
    ];
    let mut clicked = None;
    egui::Grid::new("font_effects").num_columns(3).spacing([8.0, 8.0]).show(ui, |ui| {
        for (i, (label, sample, on)) in tiles.into_iter().enumerate() {
            if effect_tile(ui, tl!(label), sample, on) {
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
            8 => more.chr.shadow = Some(on),
            9 => {
                more.chr.emboss = Some(on);
                if on {
                    more.chr.engrave = Some(false);
                }
            }
            _ => {
                more.chr.engrave = Some(on);
                if on {
                    more.chr.emboss = Some(false);
                }
            }
        }
    }
    ui.label(
        egui::RichText::new(tl!("Superscript and Subscript, Small caps and All caps, and Emboss and Engrave turn each other off, as in Word."))
            .small()
            .weak(),
    );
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
        let l = ui.label(tl!("Scale:"));
        let scale = more.chr.scale.unwrap_or(rc.scale);
        ui.horizontal(|ui| {
            let items: Vec<(i32, String)> = SCALES.iter().map(|s| (*s as i32, format!("{s:.0}%"))).collect();
            let refs: Vec<(i32, &str)> = items.iter().map(|(v, n)| (*v, n.as_str())).collect();
            if let Some(v) = combo(ui, "font_scale", 90.0, scale.round() as i32, &refs, tl!("Scale:")) {
                more.chr.scale = Some(v as f32);
            }
            let mut s = scale;
            if ui.add(egui::DragValue::new(&mut s).range(1.0..=600.0).suffix("%")).labelled_by(l.id).changed() {
                more.chr.scale = Some(s);
            }
        });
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

/// The preview: the selected text (or a sample) as edited, drawn by the document's renderer,
/// and a line on the font: the theme's, or a missing font drawn as another.
fn preview_panel(app: &mut WordApp, ui: &mut Ui, d: &Dialog, size: Vec2, t: &Tokens) {
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter_at(r);
    p.rect_filled(r, 6.0, t.panel);
    p.rect_stroke(r, 6.0, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
    p.text(pos2(r.min.x + 12.0, r.min.y + 10.0), egui::Align2::LEFT_TOP, tl!("Preview").to_uppercase(), semibold(11.0), t.accent_text);
    let page = Rect::from_min_max(pos2(r.min.x + 10.0, r.min.y + 32.0), pos2(r.max.x - 10.0, r.max.y - 10.0));
    let paper = sample_paper(app);
    p.rect(page, 3.0, crate::previews::preview_tint(t, false), Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
    let inner = page.shrink(10.0);
    if inner.width() < 40.0 || inner.height() < 60.0 {
        return;
    }
    let Dialog::Font { font, more, .. } = d else { return };
    // Grey bars: the text around the selection.
    let bar = |y: f32, w: f32| {
        p.rect_filled(Rect::from_min_size(pos2(inner.min.x, y), vec2(inner.width() * w, 5.0)), 2.5, egui::Color32::from_gray(0xD6));
    };
    bar(inner.min.y + 4.0, 1.0);
    bar(inner.min.y + 16.0, 0.72);
    let props = sample_props(app, d);
    let text = if more.sample.is_empty() { tl!("AaBbYyZz").to_string() } else { more.sample.clone() };
    let ppp = ui.ctx().pixels_per_point();
    let dark = app.session.view.dark_mode;
    let (w, h) = (inner.width(), (inner.height() * 0.45).min(130.0));
    let big_pt = (props.size.unwrap_or(12.0) * 2.2).clamp(18.0, 56.0);
    let big = CharProps { size: Some(big_pt), ..props.clone() };
    // One centred line, as tall as the text: it is then centred in the area.
    let line_h = (big_pt * 1.5 + 8.0).min(h);
    let key = format!("fontdlg:{text}:{big:?}:{paper:?}:{dark}:{w}:{line_h}:{ppp}");
    let tex = app.previews.get_or(ui.ctx(), &key, || {
        let mut para = warkah_doc::Paragraph::with_text(&text, big.clone());
        para.props.align = Some(warkah_doc::props::Align::Center);
        para.props.space_before = Some(0.0);
        para.props.space_after = Some(0.0);
        crate::previews::snippet(&warkah_doc::Document::new(), para, w, line_h, ppp, 2.0)
    });
    let area = Rect::from_min_size(pos2(inner.min.x, inner.min.y + 34.0), vec2(w, h));
    p.line_segment([pos2(inner.min.x, area.min.y - 6.0), pos2(inner.max.x, area.min.y - 6.0)], Stroke::new(1.0, t.border));
    match tex {
        Some(tex) => {
            let sz = tex.size_vec2() / ppp;
            let at = pos2(area.center().x - sz.x.min(w) / 2.0, area.center().y - sz.y.min(h) / 2.0);
            let shown = Rect::from_min_size(at, sz.min(area.size()));
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2((shown.width() / sz.x).min(1.0), (shown.height() / sz.y).min(1.0)));
            p.with_clip_rect(area).image(tex.id(), shown, uv, egui::Color32::WHITE);
        }
        None => ui.ctx().request_repaint(),
    }
    // The text in a sentence of grey text, at its own size (up to 16 pt).
    let small = CharProps { size: Some(props.size.unwrap_or(12.0).clamp(8.0, 16.0)), ..props.clone() };
    let ch = 76.0_f32.min(inner.max.y - area.max.y - 110.0).max(0.0);
    if ch > 30.0 {
        let lead = format!("{} ", tl!("Text before the selection,"));
        let tail = format!(" {}", tl!("and the text after it, as on the page."));
        let key = format!("fontdlg-context:{text}:{small:?}:{w}:{ch}:{ppp}");
        let tex = app.previews.get_or(ui.ctx(), &key, || {
            let grey = CharProps { size: Some(11.0), color: Some(warkah_doc::TextColor::Rgb(Rgb(0x80, 0x80, 0x80))), ..Default::default() };
            let mut para = warkah_doc::Paragraph::with_text(&format!("{lead}{text}{tail}"), grey);
            let a = lead.chars().count();
            let b = a + text.chars().count();
            let s = small.clone();
            let _ = para.format(a, b, &|c| *c = s.clone());
            para.props.space_before = Some(0.0);
            para.props.space_after = Some(0.0);
            crate::previews::snippet(&warkah_doc::Document::new(), para, w, ch, ppp, 2.0)
        });
        if let Some(tex) = tex {
            let sz = tex.size_vec2() / ppp;
            let shown = Rect::from_min_size(pos2(inner.min.x, area.max.y + 54.0), sz.min(vec2(w, ch)));
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2((shown.width() / sz.x).min(1.0), (shown.height() / sz.y).min(1.0)));
            p.image(tex.id(), shown, uv, egui::Color32::WHITE);
        }
    }
    // The pangram in the same formatting, at its own size.
    let line = tl!("The quick brown fox jumps over the lazy dog. 0123456789").to_string();
    let lh = 44.0_f32.min(inner.max.y - area.max.y - 60.0).max(0.0);
    if lh > 18.0 {
        let key = format!("fontdlg-line:{line}:{small:?}:{paper:?}:{dark}:{w}:{lh}:{ppp}");
        if let Some(tex) = app.previews.get_or(ui.ctx(), &key, || crate::previews::font_sample(&line, &small, None, (w, lh, ppp), paper, dark)) {
            let sz = tex.size_vec2() / ppp;
            let at = pos2(inner.min.x, area.max.y + 6.0);
            let shown = Rect::from_min_size(at, sz.min(vec2(w, lh)));
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2((shown.width() / sz.x).min(1.0), (shown.height() / sz.y).min(1.0)));
            p.image(tex.id(), shown, uv, egui::Color32::WHITE);
        }
    }
    let note = font_note(app, font);
    let galley = p.layout(note, crate::theme::regular(11.5), t.text_dim, inner.width());
    let gh = galley.size().y;
    let y = inner.max.y - gh;
    p.line_segment([pos2(inner.min.x, y - 8.0), pos2(inner.max.x, y - 8.0)], Stroke::new(1.0, t.border));
    p.galley(pos2(inner.min.x, y), galley, t.text_dim);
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
    let mut parts = vec![crate::i18n::fmt(tl!("Font: {font}"), &[("font", &shown)])];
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
fn set_as_default_button(app: &WordApp, ui: &mut Ui, scope: &mut Option<&'static str>) {
    let why = app.session.why_disabled("format.setDefault");
    let r = ui.add_enabled(why.is_none(), egui::Button::new(tl!("Set As Default")));
    let r = match why {
        Some(w) => r.on_disabled_hover_text(tl!(w)),
        None => r.on_hover_text(tl!("Make this font and size the default for Normal text")),
    };
    egui::Popup::menu(&r).show(|ui| {
        if ui.button(tl!("This document only")).clicked() {
            *scope = Some("document");
        }
        if ui.button(tl!("This document and all new documents")).clicked() {
            *scope = Some("all");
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
