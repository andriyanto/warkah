//! Modify Style's pages. Each shows the style as it resolves (with what it inherits) and writes
//! what is changed into the style's own formatting ([`StyleForm::chr`], [`StyleForm::para`]).

use egui::{Rect, Sense, Stroke, Ui, pos2, vec2};
use serde_json::json;
use warkah_doc::effects::{Glow, SHADOW_PRESETS, Shadow};
use warkah_doc::numbering::{Level, LevelSuffix, ListKind, levels_for};
use warkah_doc::props::{Align, LineSpacing, TAB_POS_EPS, TabAlign, TabLeader, TabStop, TextFrame, ThemeFont, Underline, VertAlign};
use warkah_doc::section::NumFormat;
use warkah_doc::wordart::{GradStop, Reflection, TextEffects, TextFill, TextOutline};
use warkah_doc::{Rgb, StyleKind, TextColor};

use super::{StyleForm, StylePage, WordApp};
use crate::options::MeasureExt;
use crate::theme::{Tokens, semibold};

/// The fields of the page shown.
pub(super) fn page(app: &mut WordApp, ui: &mut Ui, form: &mut StyleForm) {
    match form.page {
        StylePage::Styles => styles(app, ui, form),
        StylePage::Fonts => fonts(app, ui, form),
        StylePage::Paragraph => paragraph(app, ui, form),
        StylePage::Tabs => tabs(app, ui, form),
        StylePage::Border => border(app, ui, form),
        StylePage::Frame => frame(app, ui, form),
        StylePage::Numbering => numbering(app, ui, form),
        StylePage::Effects => effects(app, ui, form),
    }
}

/// A group's heading.
pub(crate) fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(6.0);
    let t = Tokens::get(ui.ctx());
    ui.label(egui::RichText::new(text.to_uppercase()).font(semibold(11.0)).color(t.accent_text));
}

/// A two-column grid of label and field.
pub(crate) fn grid(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui)) {
    egui::Grid::new(("modify_style_grid", id)).num_columns(2).spacing([12.0, 5.0]).min_col_width(120.0).show(ui, add);
}

/// A toggle drawn as a ribbon icon (alignment, bold…); `true` when clicked.
fn icon_toggle(ui: &mut Ui, icon: &str, on: bool, tip: &str) -> bool {
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(26.0, 24.0), Sense::click());
    let fill = if on {
        t.checked
    } else if resp.hovered() {
        t.hover
    } else {
        t.input
    };
    ui.painter().rect(r, 4.0, fill, Stroke::new(1.0, if on { t.accent } else { t.input_border }), egui::StrokeKind::Inside);
    crate::icons::paint(ui.painter(), r.shrink(4.0), icon, t.icon, t.accent);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, tip));
    resp.on_hover_text(tip).clicked()
}

/// A points box (`pt`).
pub(crate) fn points(ui: &mut Ui, value: f32, range: std::ops::RangeInclusive<f32>, label: &egui::Response) -> Option<f32> {
    let mut v = value;
    let r = ui.add(egui::DragValue::new(&mut v).speed(0.5).range(range).max_decimals(2).suffix(format!(" {}", tl!("pt")))).labelled_by(label.id);
    (r.changed() && v.is_finite()).then_some(v)
}

/// A length box in the interface's unit; `value` and the result are points.
fn length(ui: &mut Ui, value: f32, label: &egui::Response) -> Option<f32> {
    let unit = crate::options::unit();
    let k = unit.pt_per_unit();
    let mut v = value / k;
    let r = ui.add(egui::DragValue::new(&mut v).speed(3.6 / k).range(-1584.0 / k..=1584.0 / k).max_decimals(2).measure(unit)).labelled_by(label.id);
    (r.changed() && v.is_finite()).then_some((v * k).clamp(-1584.0, 1584.0))
}

/// A drop-down over `items`, named `name` for screen readers; the item picked, if another.
pub(crate) fn combo<T: PartialEq + Copy>(ui: &mut Ui, id: &str, width: f32, value: T, items: &[(T, &str)], name: &str) -> Option<T> {
    let mut picked = None;
    let shown = items.iter().find(|(v, _)| *v == value).map(|(_, n)| tl!(n)).unwrap_or("");
    let r = craft_ui::ComboBox::from_id_salt(("modify_style", id)).selected_text(shown).width(width).show_ui(ui, |ui| {
        for (v, n) in items {
            if ui.selectable_label(*v == value, tl!(n)).clicked() {
                picked = Some(*v);
            }
        }
    });
    named(&r.response, name);
    picked.filter(|p| *p != value)
}

/// Names a drop-down for screen readers.
fn named(r: &egui::Response, name: &str) {
    let name = name.trim_end_matches(':').to_string();
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &name));
}

/// The font box (the ribbon's, so typing part of a name finds the family).
fn font_box(app: &mut WordApp, ui: &mut Ui, id: &str, width: f32, form: &mut StyleForm, current: &str) {
    let shown = app.previews.font_shown(current);
    let fams = app.previews.families();
    let prev = app.previews.font_preview_fn();
    if let Some(f) = crate::widgets::font_combo(ui, id, width, &shown, &fams, Some(&*prev)) {
        if f == crate::widgets::ADD_FONT {
            let _ = app.run("font.add", json!({}));
        } else {
            form.chr.font = Some(app.previews.font_stored(&f));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Styles

fn styles(app: &mut WordApp, ui: &mut Ui, form: &mut StyleForm) {
    let (rp, rc) = form.resolve(&app.session.doc);
    let sheet = &app.session.doc.styles;
    // A style can't be based on itself or on a style based on it.
    let mut bases: Vec<(String, String)> = sheet
        .styles
        .iter()
        .filter(|s| s.kind == form.kind && s.id != form.id && !sheet.chain(&s.id).iter().any(|x| x.id == form.id))
        .map(|s| (s.id.clone(), s.name.clone()))
        .collect();
    bases.sort_by_key(|a| a.1.to_lowercase());
    let mut paras: Vec<(String, String)> =
        sheet.styles.iter().filter(|s| s.kind == StyleKind::Paragraph).map(|s| (s.id.clone(), s.name.clone())).collect();
    paras.sort_by_key(|a| a.1.to_lowercase());
    let name_of = |id: &Option<String>, list: &[(String, String)]| {
        id.as_ref().and_then(|i| list.iter().find(|(x, _)| x == i).map(|(_, n)| n.clone())).unwrap_or_else(|| tl!("(no style)").to_string())
    };
    heading(ui, tl!("Properties"));
    grid(ui, "styles", |ui| {
        let l = ui.label(tl!("Name:"));
        ui.add(egui::TextEdit::singleline(&mut form.name).desired_width(220.0)).labelled_by(l.id);
        ui.end_row();
        ui.label(tl!("Style type:"));
        ui.label(egui::RichText::new(match form.kind {
            StyleKind::Character => tl!("Character"),
            StyleKind::Table => tl!("Table"),
            StyleKind::Numbering => tl!("List"),
            StyleKind::Paragraph => tl!("Paragraph"),
        }));
        ui.end_row();
        ui.label(tl!("Style based on:"));
        let base = craft_ui::ComboBox::from_id_salt("modify_style_base")
            .selected_text(name_of(&form.based_on, &bases))
            .width(220.0)
            .show_ui(ui, |ui| {
                if ui.selectable_label(form.based_on.is_none(), tl!("(no style)")).clicked() {
                    form.based_on = None;
                }
                for (id, name) in &bases {
                    if ui.selectable_label(form.based_on.as_deref() == Some(id.as_str()), name).clicked() {
                        form.based_on = Some(id.clone());
                    }
                }
            })
            .response;
        named(&base, tl!("Style based on"));
        ui.end_row();
        if form.kind == StyleKind::Paragraph {
            ui.label(tl!("Next paragraph style:"));
            let next = Some(form.next.clone().unwrap_or_else(|| form.id.clone()));
            let r = craft_ui::ComboBox::from_id_salt("modify_style_next").selected_text(name_of(&next, &paras)).width(220.0).show_ui(ui, |ui| {
                for (id, name) in &paras {
                    if ui.selectable_label(next.as_deref() == Some(id.as_str()), name).clicked() {
                        form.next = Some(id.clone());
                    }
                }
            });
            named(&r.response, tl!("Next paragraph style"));
            ui.end_row();
        }
    });
    heading(ui, tl!("Quick formatting"));
    ui.horizontal(|ui| {
        font_box(app, ui, "modify_style_font", 170.0, form, &rc.font);
        let mut size = rc.size;
        if ui.add(egui::DragValue::new(&mut size).range(1.0..=1638.0).speed(0.5).max_decimals(1)).on_hover_text(tl!("Font Size")).changed() {
            form.chr.size = Some(size);
        }
        if icon_toggle(ui, "bold", rc.bold, tl!("Bold")) {
            form.chr.bold = Some(!rc.bold);
        }
        if icon_toggle(ui, "italic", rc.italic, tl!("Italic")) {
            form.chr.italic = Some(!rc.italic);
        }
        let underlined = rc.underline != Underline::None;
        if icon_toggle(ui, "underline", underlined, tl!("Underline")) {
            form.chr.underline = Some(if underlined { Underline::None } else { Underline::Single });
        }
        if color_button(ui, rc.color, tl!("Font Color")) {
            form.page = StylePage::Fonts;
        }
    });
    if form.kind == StyleKind::Paragraph {
        ui.horizontal(|ui| {
            for (a, icon, tip) in ALIGNS {
                if icon_toggle(ui, icon, rp.align == a, tl!(tip)) {
                    form.para.align = Some(a);
                }
            }
            ui.add_space(8.0);
            let l = ui.label(tl!("Before:"));
            if let Some(v) = points(ui, rp.space_before, 0.0..=1584.0, &l) {
                form.para.space_before = Some(v);
            }
            let l = ui.label(tl!("After:"));
            if let Some(v) = points(ui, rp.space_after, 0.0..=1584.0, &l) {
                form.para.space_after = Some(v);
            }
        });
    }
    heading(ui, tl!("Options"));
    ui.checkbox(&mut form.quick, tl!("Add to the Styles gallery"));
    // Only a paragraph style updates automatically; Normal doesn't (every style is based on it).
    let can = form.kind == StyleKind::Paragraph && form.id != "Normal";
    ui.add_enabled(can, egui::Checkbox::new(&mut form.auto_update, tl!("Automatically update")))
        .on_hover_text(tl!("Formatting a paragraph in this style changes the style, and every paragraph in it"));
}

const ALIGNS: [(Align, &str, &str); 4] = [
    (Align::Left, "alignLeft", "Align Left"),
    (Align::Center, "alignCenter", "Center"),
    (Align::Right, "alignRight", "Align Right"),
    (Align::Justify, "justify", "Justify"),
];

/// A colour swatch button with a drop arrow; `true` when clicked.
fn color_button(ui: &mut Ui, color: TextColor, tip: &str) -> bool {
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(40.0, 24.0), Sense::click());
    ui.painter().rect(r, 4.0, if resp.hovered() { t.hover } else { t.input }, Stroke::new(1.0, t.input_border), egui::StrokeKind::Inside);
    let sw = Rect::from_min_size(pos2(r.min.x + 6.0, r.min.y + 6.0), vec2(18.0, 12.0));
    let fill = match color {
        TextColor::Rgb(c) => crate::theme::c32(c),
        TextColor::Auto => t.text,
    };
    ui.painter().rect_filled(sw, 2.0, fill);
    let a = pos2(r.max.x - 10.0, r.center().y);
    ui.painter().add(egui::Shape::convex_polygon(vec![a + vec2(-3.0, -2.0), a + vec2(3.0, -2.0), a + vec2(0.0, 2.0)], t.text_dim, Stroke::NONE));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    resp.on_hover_text(tip).clicked()
}

// ---------------------------------------------------------------------------------------------
// Fonts

pub(crate) const SIZES: [f32; 14] = [8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0, 28.0, 36.0, 48.0, 72.0];

pub(crate) const UNDERLINES: [(Underline, &str); 11] = [
    (Underline::None, "(none)"),
    (Underline::Single, "Single"),
    (Underline::Words, "Words only"),
    (Underline::Double, "Double"),
    (Underline::Thick, "Thick"),
    (Underline::Dotted, "Dotted"),
    (Underline::Dash, "Dashed"),
    (Underline::DotDash, "Dot dash"),
    (Underline::DotDotDash, "Dot dot dash"),
    (Underline::Wave, "Wave"),
    (Underline::DoubleWave, "Double wave"),
];

/// The Fonts page, as the Font dialog's Font page (§143): the font, style and size lists side
/// by side, the Asian and complex-script fonts, the colour and the underline; then the Font
/// dialog's effect tiles and its character spacing.
fn fonts(app: &mut WordApp, ui: &mut Ui, form: &mut StyleForm) {
    use super::super::font_dialog as fd;
    let (_, rc) = form.resolve(&app.session.doc);
    let k = fd::Look::of(ui);
    fd::form_style(ui, &k);
    let prev = app.previews.font_preview_fn();
    let width = ui.available_width();
    let (style_w, size_w, gap) = (92.0, 58.0, 8.0);
    let font_w = (width - style_w - size_w - 2.0 * gap).max(140.0);
    // The font as the boxes show it: the theme's (+Body, +Headings) or the family's name.
    let shown_font = match rc.font_theme {
        Some(ThemeFont::Minor) => fd::BODY.to_string(),
        Some(ThemeFont::Major) => fd::HEADINGS.to_string(),
        None => app.previews.font_shown(&rc.font),
    };
    let shown_size = super::trim_points(rc.size);
    // What is typed in the font and size boxes: kept while it is typed, the style's own
    // otherwise (egui's store, under this window's dialog: §141).
    let typed = |ui: &Ui, name: &str, shown: &str| -> String {
        let id = ui.scope_id().with(("modify_style_typed", name));
        match ui.ctx().data(|d| d.get_temp::<(String, String)>(id)) {
            Some((was, text)) if was == shown => text,
            _ => shown.to_string(),
        }
    };
    let keep = |ui: &Ui, name: &str, shown: &str, text: &str| {
        let id = ui.scope_id().with(("modify_style_typed", name));
        ui.ctx().data_mut(|d| d.insert_temp(id, (shown.to_string(), text.to_string())));
    };
    let field = |ui: &mut Ui, text: &mut String, name: &str| {
        let l = fd::label(ui, name);
        ui.add(egui::TextEdit::singleline(text).desired_width(f32::INFINITY).margin(vec2(8.0, 4.0))).labelled_by(l.id).changed()
    };
    let lists = crate::rtl::horizontal_top(ui, |ui| {
        ui.spacing_mut().item_spacing.x = gap;
        crate::rtl::vertical(ui, |ui| {
            ui.set_width(font_w);
            let mut text = typed(ui, "font", &shown_font);
            if field(ui, &mut text, tl!("Font")) {
                keep(ui, "font", &shown_font, &text);
            }
            let fams = fd::theme_and_installed(app);
            let low = text.trim().to_lowercase();
            // A whole family typed is the style's font; part of one narrows the list.
            if let Some(f) = fams.iter().find(|f| f.to_lowercase() == low && !f.eq_ignore_ascii_case(&shown_font)) {
                set_font(app, form, f);
            }
            let narrow = !low.is_empty() && !fams.iter().any(|f| f.to_lowercase() == low) && fams.iter().any(|f| f.to_lowercase().starts_with(&low));
            let s = &app.session.doc.settings;
            let rows: Vec<(String, String, bool)> = fams
                .iter()
                .filter(|f| !narrow || f.to_lowercase().starts_with(&low))
                .map(|f| {
                    let note = match f.as_str() {
                        fd::BODY => s.minor_font.clone(),
                        fd::HEADINGS => s.major_font.clone(),
                        _ => String::new(),
                    };
                    (f.clone(), note, f.eq_ignore_ascii_case(&shown_font))
                })
                .collect();
            if let Some((f, ..)) = fd::list_box(ui, "ms_font", font_w, 112.0, &rows, &[]).and_then(|i| rows.get(i)) {
                set_font(app, form, f);
                keep(ui, "font", f, f);
            }
        });
        crate::rtl::vertical(ui, |ui| {
            ui.set_width(style_w);
            let l = fd::label(ui, tl!("Font style"));
            let mut shown = match (rc.bold, rc.italic) {
                (true, true) => tl!("Bold Italic"),
                (true, false) => tl!("Bold"),
                (false, true) => tl!("Italic"),
                _ => tl!("Regular"),
            }
            .to_string();
            ui.add(egui::TextEdit::singleline(&mut shown).interactive(false).desired_width(f32::INFINITY).margin(vec2(8.0, 4.0))).labelled_by(l.id);
            let styles = [("Regular", false, false), ("Italic", false, true), ("Bold", true, false), ("Bold Italic", true, true)];
            let rows: Vec<(String, String, bool)> =
                styles.iter().map(|(l, b, i)| (tl!(l).to_string(), String::new(), rc.bold == *b && rc.italic == *i)).collect();
            let looks: Vec<(bool, bool)> = styles.iter().map(|(_, b, i)| (*b, *i)).collect();
            if let Some((_, b, i)) = fd::list_box(ui, "ms_style", style_w, 112.0, &rows, &looks).and_then(|i| styles.get(i)) {
                form.chr.bold = Some(*b);
                form.chr.italic = Some(*i);
            }
        });
        crate::rtl::vertical(ui, |ui| {
            ui.set_width(size_w);
            let mut text = typed(ui, "size", &shown_size);
            if field(ui, &mut text, tl!("Size")) {
                keep(ui, "size", &shown_size, &text);
                if let Some(v) = text.trim().parse::<f32>().ok().filter(|v| v.is_finite() && (1.0..=1638.0).contains(v)) {
                    form.chr.size = Some(v);
                }
            }
            let rows: Vec<(String, String, bool)> =
                SIZES.iter().map(|s| (super::trim_points(*s), String::new(), (rc.size - s).abs() < 0.01)).collect();
            if let Some((i, (l, ..))) = fd::list_box(ui, "ms_size", size_w, 112.0, &rows, &[]).and_then(|i| rows.get(i).map(|r| (i, r))) {
                form.chr.size = SIZES.get(i).copied();
                keep(ui, "size", l, l);
            }
        });
    });
    let (left, lists_right) = (lists.response.rect.left(), lists.response.rect.right());
    ui.add_space(5.0);
    let box_w = (lists_right - left - fd::FIELD_INSET).max(160.0);
    let lang = crate::i18n::current().code();
    let asian = ["zh", "ja", "ko"].iter().any(|l| lang.starts_with(l)) || rc.font_ea.as_deref().is_some_and(|f| !f.is_empty());
    fd::form_grid(ui, "ms_scripts", |ui| {
        fd::label(ui, tl!("Asian text font"));
        ui.add_enabled_ui(asian, |ui| {
            let fams = app.previews.east_asian_families();
            let ea = rc.font_ea.clone().unwrap_or_default();
            let shown = if ea.trim().is_empty() { tl!("(Use Latin font)").to_string() } else { app.previews.font_shown(&ea) };
            if let Some(f) =
                super::super::font::font_box_sized(ui, ("ms_asian", &shown), &fams, &*prev, None, box_w).and_then(|f| fd::picked_family(app, f))
            {
                form.chr.font_ea = Some(app.previews.font_stored(&f));
            }
        });
        ui.end_row();
        fd::label(ui, tl!("Complex script font"));
        let fams = app.previews.families();
        let cs = app.previews.font_shown(&rc.font_cs);
        if let Some(f) = super::super::font::font_box_sized(ui, ("ms_cs", &cs), &fams, &*prev, None, box_w).and_then(|f| fd::picked_family(app, f)) {
            form.chr.font_cs = Some(app.previews.font_stored(&f));
        }
        ui.end_row();
    });
    ui.add_space(5.0);
    crate::rtl::horizontal_top(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        crate::rtl::vertical(ui, |ui| {
            fd::section(ui, tl!("Font color"));
            let auto = rc.color == TextColor::Auto;
            let (r, resp) = ui.allocate_exact_size(vec2(170.0, 24.0), Sense::click());
            let ring = if auto { Stroke::new(1.5, k.nav_on) } else { Stroke::new(1.0, k.field_border) };
            ui.painter().rect(r, 6.0, if resp.hovered() { k.menu_on } else { k.field }, ring, egui::StrokeKind::Inside);
            let sq = Rect::from_min_size(pos2(r.min.x + 8.0, r.center().y - 6.0), vec2(12.0, 12.0));
            ui.painter().rect_filled(sq, 2.0, k.text);
            ui.painter().text(pos2(sq.max.x + 8.0, r.center().y), egui::Align2::LEFT_CENTER, tl!("Automatic"), crate::theme::regular(12.0), k.text);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, auto, tl!("Automatic")));
            if resp.clicked() {
                form.chr.color = Some(TextColor::Auto);
            }
            let current = match rc.color {
                TextColor::Rgb(c) => Some(c),
                TextColor::Auto => None,
            };
            if let Some(c) = fd::palette(ui, app, current) {
                form.chr.color = Some(TextColor::Rgb(c));
            }
        });
        crate::rtl::vertical(ui, |ui| {
            fd::section(ui, tl!("Underline"));
            fd::label(ui, tl!("Style"));
            let under_w = (lists_right - ui.cursor().min.x).max(160.0);
            if let Some(u) = fd::combo(ui, "ms_underline", under_w, rc.underline, &UNDERLINES, tl!("Underline style:")) {
                form.chr.underline = Some(u);
            }
            let on = rc.underline != Underline::None;
            let l = ui.label(egui::RichText::new(tl!("Colour")).font(crate::theme::regular(12.0)).color(if on { k.label } else { k.faint }));
            let current = rc.underline_color;
            let shown = current.map_or_else(|| tl!("Automatic").to_string(), Rgb::hex);
            ui.add_enabled_ui(on, |ui| {
                let r =
                    craft_ui::ComboBox::from_id_salt("ms_underline_color").width(under_w).icon(fd::chevron).selected_text(shown).show_ui(ui, |ui| {
                        if ui.selectable_label(current.is_none(), tl!("Automatic")).clicked() {
                            form.chr.underline_color = None;
                        }
                        if let Some(c) = fd::palette(ui, app, current) {
                            form.chr.underline_color = Some(c);
                        }
                    });
                let _ = r.response.labelled_by(l.id);
            });
        });
    });
    ui.add_space(10.0);
    fd::section(ui, tl!("Effects"));
    effect_tiles(ui, form, &rc);
    ui.add_space(10.0);
    fd::section(ui, tl!("Character spacing"));
    spacing(ui, form, &rc);
}

/// The style's font: a theme's (+Body, +Headings) as a reference to it, else the family named.
fn set_font(app: &mut WordApp, form: &mut StyleForm, f: &str) {
    use super::super::font_dialog as fd;
    let s = &app.session.doc.settings;
    let (font, theme) = match f {
        fd::BODY => (s.minor_font.clone(), Some(ThemeFont::Minor)),
        fd::HEADINGS => (s.major_font.clone(), Some(ThemeFont::Major)),
        _ => (app.previews.font_stored(f), None),
    };
    form.chr.font = Some(font);
    form.chr.font_theme = theme;
}

/// The Font dialog's effect tiles, three to a row; pairs turn each other off, as in Word.
fn effect_tiles(ui: &mut Ui, form: &mut StyleForm, rc: &warkah_doc::resolve::ResolvedChar) {
    use super::super::font_dialog as fd;
    let sup = rc.vert_align == VertAlign::Superscript;
    let sub = rc.vert_align == VertAlign::Subscript;
    let tiles: [(&str, egui::RichText, bool); 9] = [
        ("Strikethrough", egui::RichText::new("abc").strikethrough(), rc.strike),
        ("Double strike", egui::RichText::new("abc").strikethrough(), rc.double_strike),
        ("Superscript", egui::RichText::new("x²"), sup),
        ("Subscript", egui::RichText::new("H2O").small(), sub),
        ("Small caps", egui::RichText::new("ABC").small(), rc.small_caps),
        ("All caps", egui::RichText::new("ABC"), rc.caps),
        ("Hidden", egui::RichText::new("abc").underline().weak(), rc.hidden),
        ("Outline", egui::RichText::new("Abc").strong(), rc.outline),
        ("Emboss", egui::RichText::new("Abc").weak(), rc.emboss),
    ];
    let width = ((ui.available_width() - 16.0) / 3.0).max(80.0);
    let mut clicked = None;
    egui::Grid::new("ms_effects").num_columns(3).spacing([8.0, 8.0]).show(ui, |ui| {
        for (i, (label, sample, on)) in tiles.into_iter().enumerate() {
            if fd::effect_tile(ui, tl!(label), sample, on, width) {
                clicked = Some((i, !on));
            }
            if i % 3 == 2 {
                ui.end_row();
            }
        }
    });
    let Some((i, on)) = clicked else { return };
    let c = &mut form.chr;
    match i {
        0 => {
            c.strike = Some(on);
            if on {
                c.double_strike = Some(false);
            }
        }
        1 => {
            c.double_strike = Some(on);
            if on {
                c.strike = Some(false);
            }
        }
        2 => c.vert_align = Some(if on { VertAlign::Superscript } else { VertAlign::Baseline }),
        3 => c.vert_align = Some(if on { VertAlign::Subscript } else { VertAlign::Baseline }),
        4 => {
            c.small_caps = Some(on);
            if on {
                c.caps = Some(false);
            }
        }
        5 => {
            c.caps = Some(on);
            if on {
                c.small_caps = Some(false);
            }
        }
        6 => c.hidden = Some(on),
        7 => c.outline = Some(on),
        _ => {
            c.emboss = Some(on);
            if on {
                c.engrave = Some(false);
            }
        }
    }
}

/// The Font dialog's Character Spacing grid: scale, spacing and position, and kerning.
fn spacing(ui: &mut Ui, form: &mut StyleForm, rc: &warkah_doc::resolve::ResolvedChar) {
    use super::super::font_dialog as fd;
    let box_w = (ui.available_width() - 96.0 - 40.0 - 80.0 - 3.0 * 8.0 - 2.0).max(100.0);
    egui::Grid::new("ms_spacing_grid").num_columns(4).spacing([8.0, 6.0]).min_col_width(40.0).show(ui, |ui| {
        let _ = ui.allocate_ui(vec2(96.0, 26.0), |ui| {
            ui.set_min_width(96.0);
            fd::label(ui, tl!("Scale:"))
        });
        let scale = rc.scale.round() as i32;
        let mut values: Vec<i32> = fd::SCALES.iter().map(|s| *s as i32).collect();
        if !values.contains(&scale) {
            values.push(scale);
            values.sort_unstable_by(|a, b| b.cmp(a));
        }
        let items: Vec<(i32, String)> = values.iter().map(|v| (*v, format!("{v}%"))).collect();
        let refs: Vec<(i32, &str)> = items.iter().map(|(v, n)| (*v, n.as_str())).collect();
        if let Some(v) = fd::combo(ui, "ms_scale", box_w, scale, &refs, tl!("Scale:")) {
            form.chr.scale = Some(v as f32);
        }
        ui.end_row();
        if let Some(v) = fd::shift_row(ui, "ms_spacing_kind", "Spacing:", ["Normal", "Expanded", "Condensed"], rc.spacing, box_w) {
            form.chr.spacing = Some(v);
        }
        if let Some(v) = fd::shift_row(ui, "ms_position_kind", "Position:", ["Normal", "Raised", "Lowered"], rc.position, box_w) {
            form.chr.position = Some(v);
        }
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let mut kern = rc.kern > 0.0;
        let name = egui::RichText::new(tl!("Kerning for fonts:").trim_end_matches(':')).font(crate::theme::regular(13.0));
        if ui.checkbox(&mut kern, name).changed() {
            form.chr.kern = Some(if kern { 14.0 } else { 0.0 });
        }
        let k = fd::Look::of(ui);
        let mut at = if rc.kern > 0.0 { rc.kern } else { 14.0 };
        let drag = egui::DragValue::new(&mut at).speed(0.5).range(1.0..=1638.0).max_decimals(1).suffix(format!(" {}", tl!("pt")));
        let r = ui.add_enabled_ui(kern, |ui| ui.add_sized(vec2(56.0, 26.0), drag)).inner;
        let l = ui.label(egui::RichText::new(tl!("and above")).font(crate::theme::regular(12.0)).color(k.dim));
        if r.labelled_by(l.id).changed() {
            form.chr.kern = Some(at);
        }
    });
}

fn trim(v: f32) -> String {
    super::trim(v)
}

// ---------------------------------------------------------------------------------------------
// Paragraph

#[derive(Clone, Copy, PartialEq)]
enum Special {
    None,
    First,
    Hanging,
}

#[derive(Clone, Copy, PartialEq)]
enum Rule {
    Single,
    OneHalf,
    Double,
    AtLeast,
    Exactly,
    Multiple,
}

fn paragraph(app: &mut WordApp, ui: &mut Ui, form: &mut StyleForm) {
    let (rp, _) = form.resolve(&app.session.doc);
    heading(ui, tl!("General"));
    grid(ui, "general", |ui| {
        ui.label(tl!("Alignment:"));
        ui.horizontal(|ui| {
            for (a, icon, tip) in ALIGNS {
                if icon_toggle(ui, icon, rp.align == a, tl!(tip)) {
                    form.para.align = Some(a);
                }
            }
        });
        ui.end_row();
        let l = ui.label(tl!("Outline level:"));
        let levels: Vec<(u8, String)> = (0..9u8)
            .map(|i| (i, crate::i18n::fmt(tl!("Level {n}"), &[("n", &(i + 1).to_string())])))
            .chain([(9, tl!("Body Text").to_string())])
            .collect();
        let cur = rp.outline_level.unwrap_or(9).min(9);
        let shown = levels.iter().find(|(i, _)| *i == cur).map(|(_, n)| n.clone()).unwrap_or_default();
        let r = craft_ui::ComboBox::from_id_salt("modify_style_outline").selected_text(shown).width(140.0).show_ui(ui, |ui| {
            for (i, n) in &levels {
                if ui.selectable_label(*i == cur, n).clicked() {
                    form.para.outline_level = Some(*i);
                }
            }
        });
        named(&r.response, tl!("Outline level"));
        let _ = l;
        ui.end_row();
    });
    heading(ui, tl!("Indentation"));
    grid(ui, "indents", |ui| {
        let l = ui.label(tl!("Left:"));
        if let Some(v) = length(ui, rp.indent_left, &l) {
            form.para.indent_left = Some(v);
            form.para.indent_left_chars = None;
        }
        ui.end_row();
        let l = ui.label(tl!("Right:"));
        if let Some(v) = length(ui, rp.indent_right, &l) {
            form.para.indent_right = Some(v);
            form.para.indent_right_chars = None;
        }
        ui.end_row();
        ui.label(tl!("Special:"));
        let special = if rp.indent_first > 0.0 {
            Special::First
        } else if rp.indent_first < 0.0 {
            Special::Hanging
        } else {
            Special::None
        };
        ui.horizontal(|ui| {
            if let Some(sp) = combo(
                ui,
                "special",
                110.0,
                special,
                &[(Special::None, "(none)"), (Special::First, "First line"), (Special::Hanging, "Hanging")],
                tl!("Special:"),
            ) {
                let by = rp.indent_first.abs().max(if special == Special::None { 36.0 } else { 0.0 });
                form.para.indent_first = Some(match sp {
                    Special::None => 0.0,
                    Special::First => by,
                    Special::Hanging => -by,
                });
                form.para.indent_first_chars = None;
            }
            if special != Special::None {
                let by = ui.label(tl!("By:"));
                if let Some(v) = length(ui, rp.indent_first.abs(), &by) {
                    let v = v.abs();
                    form.para.indent_first = Some(if special == Special::Hanging { -v } else { v });
                    form.para.indent_first_chars = None;
                }
            }
        });
        ui.end_row();
    });
    let mut mirror = rp.mirror_indents;
    if ui.checkbox(&mut mirror, tl!("Mirror indents")).changed() {
        form.para.mirror_indents = Some(mirror);
    }
    heading(ui, tl!("Spacing"));
    grid(ui, "spacing_para", |ui| {
        let l = ui.label(tl!("Before:"));
        if let Some(v) = points(ui, rp.space_before, 0.0..=1584.0, &l) {
            form.para.space_before = Some(v);
            form.para.space_before_auto = None;
        }
        ui.end_row();
        let l = ui.label(tl!("After:"));
        if let Some(v) = points(ui, rp.space_after, 0.0..=1584.0, &l) {
            form.para.space_after = Some(v);
            form.para.space_after_auto = None;
        }
        ui.end_row();
        ui.label(tl!("Line spacing:"));
        let rule = match rp.line_spacing {
            LineSpacing::Multiple(m) if (m - 1.0).abs() < 0.01 => Rule::Single,
            LineSpacing::Multiple(m) if (m - 1.5).abs() < 0.01 => Rule::OneHalf,
            LineSpacing::Multiple(m) if (m - 2.0).abs() < 0.01 => Rule::Double,
            LineSpacing::Multiple(_) => Rule::Multiple,
            LineSpacing::AtLeast(_) => Rule::AtLeast,
            LineSpacing::Exactly(_) => Rule::Exactly,
        };
        ui.horizontal(|ui| {
            let rules = [
                (Rule::Single, "Single"),
                (Rule::OneHalf, "1.5 lines"),
                (Rule::Double, "Double"),
                (Rule::AtLeast, "At least"),
                (Rule::Exactly, "Exactly"),
                (Rule::Multiple, "Multiple"),
            ];
            if let Some(r) = combo(ui, "line_rule", 100.0, rule, &rules, tl!("Line spacing:")) {
                form.para.line_spacing = Some(match r {
                    Rule::Single => LineSpacing::Multiple(1.0),
                    Rule::OneHalf => LineSpacing::Multiple(1.5),
                    Rule::Double => LineSpacing::Multiple(2.0),
                    Rule::Multiple => LineSpacing::Multiple(1.15),
                    Rule::AtLeast => LineSpacing::AtLeast(12.0),
                    Rule::Exactly => LineSpacing::Exactly(12.0),
                });
            }
            let at = ui.label(tl!("At:"));
            match rp.line_spacing {
                LineSpacing::Multiple(m) => {
                    let mut m = m;
                    if ui.add(egui::DragValue::new(&mut m).range(0.06..=132.0).speed(0.05).max_decimals(2)).labelled_by(at.id).changed() {
                        form.para.line_spacing = Some(LineSpacing::Multiple(m));
                    }
                }
                LineSpacing::AtLeast(v) => {
                    if let Some(v) = points(ui, v, 0.7..=1584.0, &at) {
                        form.para.line_spacing = Some(LineSpacing::AtLeast(v));
                    }
                }
                LineSpacing::Exactly(v) => {
                    if let Some(v) = points(ui, v, 0.7..=1584.0, &at) {
                        form.para.line_spacing = Some(LineSpacing::Exactly(v));
                    }
                }
            }
        });
        ui.end_row();
    });
    let mut contextual = rp.contextual_spacing;
    if ui.checkbox(&mut contextual, tl!("Don't add space between paragraphs of the same style")).changed() {
        form.para.contextual_spacing = Some(contextual);
    }
    heading(ui, tl!("Line and page breaks"));
    let mut checks = [
        (rp.widow_control, "Widow/Orphan control"),
        (rp.keep_next, "Keep with next"),
        (rp.keep_lines, "Keep lines together"),
        (rp.page_break_before, "Page break before"),
    ];
    for (i, (on, label)) in checks.iter_mut().enumerate() {
        if ui.checkbox(on, tl!(label)).changed() {
            let on = Some(*on);
            match i {
                0 => form.para.widow_control = on,
                1 => form.para.keep_next = on,
                2 => form.para.keep_lines = on,
                _ => form.para.page_break_before = on,
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Tabs

const TAB_ALIGNS: [(TabAlign, &str); 5] =
    [(TabAlign::Left, "Left"), (TabAlign::Center, "Center"), (TabAlign::Right, "Right"), (TabAlign::Decimal, "Decimal"), (TabAlign::Bar, "Bar")];

const LEADERS: [(TabLeader, &str, &str); 5] = [
    (TabLeader::None, "None", ""),
    (TabLeader::Dot, "Dots", "........"),
    (TabLeader::Hyphen, "Dashes", "--------"),
    (TabLeader::Underscore, "Line", "________"),
    (TabLeader::MiddleDot, "Middle dots", "········"),
];

/// The most stops a style keeps.
const MAX_TABS: usize = 64;

/// The style's own tab stops for `visible`, the stops it should show, over the stops `inherited`
/// from its base style: the stops that differ, and a clearing stop for each inherited one it
/// no longer has. `None` when it adds and clears nothing.
pub(super) fn own_tabs(visible: &[TabStop], inherited: &[TabStop]) -> Option<Vec<TabStop>> {
    let same = |a: &TabStop, b: &TabStop| (a.pos - b.pos).abs() < TAB_POS_EPS;
    let mut own: Vec<TabStop> =
        visible.iter().filter(|v| !inherited.iter().any(|i| same(i, v) && i.align == v.align && i.leader == v.leader)).copied().collect();
    for i in inherited {
        if !visible.iter().any(|v| same(i, v)) {
            own.push(TabStop { pos: i.pos, align: TabAlign::Clear, leader: TabLeader::None });
        }
    }
    own.sort_by(|a, b| a.pos.total_cmp(&b.pos));
    own.truncate(MAX_TABS);
    (!own.is_empty()).then_some(own)
}

fn tabs(app: &mut WordApp, ui: &mut Ui, form: &mut StyleForm) {
    let (rp, _) = form.resolve(&app.session.doc);
    let inherited = form.inherited_tabs(&app.session.doc);
    let mut stops: Vec<TabStop> = rp.tabs.iter().copied().filter(|t| t.align != TabAlign::Clear && t.pos.is_finite()).take(MAX_TABS).collect();
    let unit = crate::options::unit();
    let k = unit.pt_per_unit();
    let mut changed = false;
    heading(ui, tl!("Tab stop position"));
    ui.horizontal(|ui| {
        let l = ui.label(tl!("Position:"));
        if let Some(v) = length(ui, form.tab_pos, &l) {
            form.tab_pos = v.clamp(0.0, 1584.0);
        }
        if ui.button(tl!("Set")).clicked() {
            stops.retain(|t| (t.pos - form.tab_pos).abs() >= TAB_POS_EPS);
            if stops.len() < MAX_TABS {
                stops.push(TabStop { pos: form.tab_pos, align: form.tab_align, leader: form.tab_leader });
            }
            changed = true;
        }
        if ui.button(tl!("Clear")).clicked() {
            stops.retain(|t| (t.pos - form.tab_pos).abs() >= TAB_POS_EPS);
            changed = true;
        }
        if ui.button(tl!("Clear All")).clicked() {
            stops.clear();
            changed = true;
        }
    });
    let t = Tokens::get(ui.ctx());
    egui::Frame::NONE.stroke(Stroke::new(1.0, t.input_border)).corner_radius(4).inner_margin(4).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height(90.0);
        if stops.is_empty() {
            ui.label(egui::RichText::new(tl!("The style has no tab stops: text goes to the default stops.")).small().color(t.text_dim));
        }
        let mut remove = None;
        for (i, s) in stops.iter().enumerate() {
            let align = TAB_ALIGNS.iter().find(|(a, _)| *a == s.align).map(|(_, n)| tl!(n)).unwrap_or("");
            let leader = LEADERS.iter().find(|(l, _, _)| *l == s.leader).map(|(_, n, _)| tl!(n)).unwrap_or("");
            let on = (s.pos - form.tab_pos).abs() < TAB_POS_EPS;
            ui.horizontal(|ui| {
                let text = format!("{}{}   {align} · {leader}", trim(s.pos / k), crate::options::unit_suffix(unit));
                if ui.selectable_label(on, text).clicked() {
                    form.tab_pos = s.pos;
                    form.tab_align = s.align;
                    form.tab_leader = s.leader;
                }
                if ui.small_button("×").on_hover_text(tl!("Clear")).clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            stops.remove(i);
            changed = true;
        }
    });
    heading(ui, tl!("Alignment"));
    ui.horizontal_wrapped(|ui| {
        for (a, n) in TAB_ALIGNS {
            ui.radio_value(&mut form.tab_align, a, tl!(n));
        }
    });
    heading(ui, tl!("Leader"));
    ui.horizontal_wrapped(|ui| {
        for (l, n, sample) in LEADERS {
            ui.radio_value(&mut form.tab_leader, l, format!("{} {sample}", tl!(n)));
        }
    });
    ui.label(
        egui::RichText::new(tl!("Set adds the stop with this alignment and leader, or changes the stop at this position.")).small().color(t.text_dim),
    );
    if changed {
        stops.sort_by(|a, b| a.pos.total_cmp(&b.pos));
        form.para.tabs = own_tabs(&stops, &inherited);
    }
}

// ---------------------------------------------------------------------------------------------
// Border

fn border(app: &mut WordApp, ui: &mut Ui, form: &mut StyleForm) {
    let (rp, _) = form.resolve(&app.session.doc);
    let theme = app.session.doc.settings.theme_colors.clone();
    heading(ui, tl!("Borders"));
    let before = form.border.clone();
    crate::dialogs_para::lines(ui, "modify_style_border", &mut form.border, &theme, rp.shading, crate::dialogs_para::Target::Paragraph);
    if form.border != before {
        form.para.borders = Some(form.border.borders());
    }
    heading(ui, tl!("Shading"));
    let mut fill = rp.shading.map(Rgb::hex).unwrap_or_default();
    let was = fill.clone();
    ui.horizontal(|ui| {
        ui.label(tl!("Fill:"));
        super::super::chrome::color_menu(ui, &theme, &mut fill);
    });
    if fill != was {
        form.para.shading = Rgb::parse(&fill);
    }
}

// ---------------------------------------------------------------------------------------------
// Frame

const H_ALIGNS: [(&str, &str); 6] =
    [("", "Custom"), ("left", "Left"), ("center", "Center"), ("right", "Right"), ("inside", "Inside"), ("outside", "Outside")];
const V_ALIGNS: [(&str, &str); 6] =
    [("", "Custom"), ("top", "Top"), ("center", "Center"), ("bottom", "Bottom"), ("inside", "Inside"), ("outside", "Outside")];
const H_ANCHORS: [(&str, &str); 3] = [("text", "Column"), ("margin", "Margin"), ("page", "Page")];
const V_ANCHORS: [(&str, &str); 3] = [("text", "Paragraph"), ("margin", "Margin"), ("page", "Page")];

/// A combo over string values.
pub(crate) fn str_combo(ui: &mut Ui, id: &str, value: &str, items: &[(&str, &str)], name: &str) -> Option<String> {
    let mut picked = None;
    let shown = items.iter().find(|(v, _)| *v == value).map(|(_, n)| tl!(n)).unwrap_or(value);
    let r = craft_ui::ComboBox::from_id_salt(("modify_style", id)).selected_text(shown).width(100.0).show_ui(ui, |ui| {
        for (v, n) in items {
            if ui.selectable_label(*v == value, tl!(n)).clicked() && *v != value {
                picked = Some(v.to_string());
            }
        }
    });
    named(&r.response, name);
    picked
}

fn frame(app: &mut WordApp, ui: &mut Ui, form: &mut StyleForm) {
    let (rp, _) = form.resolve(&app.session.doc);
    let mut on = rp.frame.is_some();
    if ui.checkbox(&mut on, tl!("Put the paragraph in a frame")).changed() {
        form.para.frame =
            on.then(|| TextFrame { wrap: "around".into(), h_anchor: "text".into(), v_anchor: "text".into(), h_space: 9.0, ..Default::default() });
    }
    let Some(before) = rp.frame.clone() else {
        let t = Tokens::get(ui.ctx());
        ui.label(egui::RichText::new(tl!("A frame places the paragraph apart from the text, which can flow around it.")).small().color(t.text_dim));
        return;
    };
    let mut f = before.clone();
    heading(ui, tl!("Text wrapping"));
    ui.horizontal(|ui| {
        for (v, n) in [("none", "None"), ("around", "Around")] {
            if ui.radio(f.wrap == v || (v == "around" && f.wrap != "none" && f.wrap.is_empty()), tl!(n)).clicked() {
                f.wrap = v.into();
            }
        }
    });
    heading(ui, tl!("Size"));
    grid(ui, "frame_size", |ui| {
        ui.label(tl!("Width:"));
        ui.horizontal(|ui| {
            let exact = f.w.is_some();
            if let Some(e) = combo(ui, "frame_w", 90.0, exact, &[(false, "Auto"), (true, "Exactly")], tl!("Width:")) {
                f.w = e.then_some(f.w.unwrap_or(144.0));
            }
            if let Some(w) = f.w {
                let at = ui.label(tl!("At:"));
                if let Some(v) = length(ui, w, &at) {
                    f.w = Some(v.clamp(1.0, 1584.0));
                }
            }
        });
        ui.end_row();
        ui.label(tl!("Height:"));
        ui.horizontal(|ui| {
            let mode = match (f.h, f.h_exact) {
                (None, _) => 0u8,
                (Some(_), false) => 1,
                (Some(_), true) => 2,
            };
            if let Some(m) = combo(ui, "frame_h", 90.0, mode, &[(0, "Auto"), (1, "At least"), (2, "Exactly")], tl!("Height:")) {
                f.h = (m != 0).then_some(f.h.unwrap_or(72.0));
                f.h_exact = m == 2;
            }
            if let Some(h) = f.h {
                let at = ui.label(tl!("At:"));
                if let Some(v) = length(ui, h, &at) {
                    f.h = Some(v.clamp(1.0, 1584.0));
                }
            }
        });
        ui.end_row();
    });
    heading(ui, tl!("Horizontal"));
    grid(ui, "frame_h_pos", |ui| {
        ui.label(tl!("Position:"));
        ui.horizontal(|ui| {
            let cur = f.x_align.clone().unwrap_or_default();
            if let Some(v) = str_combo(ui, "frame_x_align", &cur, &H_ALIGNS, tl!("Horizontal position")) {
                f.x_align = (!v.is_empty()).then_some(v);
            }
            if f.x_align.is_none() {
                let l = ui.label(tl!("At:"));
                if let Some(v) = length(ui, f.x, &l) {
                    f.x = v;
                }
            }
        });
        ui.end_row();
        ui.label(tl!("Relative to:"));
        if let Some(v) = str_combo(ui, "frame_h_anchor", &f.h_anchor, &H_ANCHORS, tl!("Horizontal position relative to")) {
            f.h_anchor = v;
        }
        ui.end_row();
        let l = ui.label(tl!("Distance from text:"));
        if let Some(v) = length(ui, f.h_space, &l) {
            f.h_space = v.clamp(0.0, 1584.0);
        }
        ui.end_row();
    });
    heading(ui, tl!("Vertical"));
    grid(ui, "frame_v_pos", |ui| {
        ui.label(tl!("Position:"));
        ui.horizontal(|ui| {
            let cur = f.y_align.clone().unwrap_or_default();
            if let Some(v) = str_combo(ui, "frame_y_align", &cur, &V_ALIGNS, tl!("Vertical position")) {
                f.y_align = (!v.is_empty()).then_some(v);
            }
            if f.y_align.is_none() {
                let l = ui.label(tl!("At:"));
                if let Some(v) = length(ui, f.y, &l) {
                    f.y = v;
                }
            }
        });
        ui.end_row();
        ui.label(tl!("Relative to:"));
        if let Some(v) = str_combo(ui, "frame_v_anchor", &f.v_anchor, &V_ANCHORS, tl!("Vertical position relative to")) {
            f.v_anchor = v;
        }
        ui.end_row();
        let l = ui.label(tl!("Distance from text:"));
        if let Some(v) = length(ui, f.v_space, &l) {
            f.v_space = v.clamp(0.0, 1584.0);
        }
        ui.end_row();
    });
    let mut lock = f.anchor_lock.unwrap_or(false);
    if ui.checkbox(&mut lock, tl!("Lock anchor")).changed() {
        f.anchor_lock = Some(lock);
    }
    if f != before {
        form.para.frame = Some(f);
    }
}

// ---------------------------------------------------------------------------------------------
// Numbering

/// The library: what each tile numbers with. `None`: no numbering.
#[derive(Clone, Copy, PartialEq)]
enum Pick {
    None,
    Format(NumFormat, &'static str),
    Bullet,
}

const LIBRARY: [Pick; 8] = [
    Pick::None,
    Pick::Format(NumFormat::Decimal, "."),
    Pick::Format(NumFormat::Decimal, ")"),
    Pick::Format(NumFormat::UpperRoman, ""),
    Pick::Format(NumFormat::UpperLetter, "."),
    Pick::Format(NumFormat::LowerLetter, ")"),
    Pick::Format(NumFormat::LowerRoman, "."),
    Pick::Bullet,
];

const FORMATS: [(NumFormat, &str); 10] = [
    (NumFormat::Decimal, "1, 2, 3, …"),
    (NumFormat::UpperRoman, "I, II, III, …"),
    (NumFormat::LowerRoman, "i, ii, iii, …"),
    (NumFormat::UpperLetter, "A, B, C, …"),
    (NumFormat::LowerLetter, "a, b, c, …"),
    (NumFormat::DecimalZero, "01, 02, 03, …"),
    (NumFormat::Ordinal, "1st, 2nd, 3rd, …"),
    (NumFormat::CardinalText, "One, Two, Three, …"),
    (NumFormat::Bullet, "Bullet"),
    (NumFormat::None, "(none)"),
];

/// A number format as Numbering's list shows it.
pub(super) fn format_label(f: NumFormat) -> String {
    FORMATS.iter().find(|(x, _)| *x == f).map(|(_, n)| tl!(n).to_string()).unwrap_or_else(|| tl!("Other").to_string())
}

/// The labels a tile shows for its first three numbers.
fn pick_labels(p: Pick) -> [String; 3] {
    match p {
        Pick::None => [String::new(), String::new(), String::new()],
        Pick::Bullet => ["•".into(), "•".into(), "•".into()],
        Pick::Format(f, end) => [1, 2, 3].map(|n| format!("{}{end}", f.format(n))),
    }
}

/// Whether level `l` is what tile `p` sets.
fn pick_is(p: Pick, l: Option<&Level>, level: u8) -> bool {
    match (p, l) {
        (Pick::None, None) => true,
        (Pick::Bullet, Some(l)) => l.format == NumFormat::Bullet,
        (Pick::Format(f, end), Some(l)) => l.format == f && l.text == format!("%{}{end}", level + 1),
        _ => false,
    }
}

fn numbering(_app: &mut WordApp, ui: &mut Ui, form: &mut StyleForm) {
    let t = Tokens::get(ui.ctx());
    let level = form.num_level.min(8);
    heading(ui, tl!("Library"));
    let current = form.numbering.as_ref().and_then(|ls| ls.get(level as usize));
    let mut picked = None;
    egui::Grid::new("modify_style_library").num_columns(4).spacing([8.0, 8.0]).show(ui, |ui| {
        for (i, p) in LIBRARY.iter().enumerate() {
            let on = pick_is(*p, current, level);
            let (r, resp) = ui.allocate_exact_size(vec2(84.0, 52.0), Sense::click());
            let fill = if on {
                t.checked
            } else if resp.hovered() {
                t.hover
            } else {
                t.input
            };
            ui.painter().rect(
                r,
                4.0,
                fill,
                Stroke::new(if on { 1.5 } else { 1.0 }, if on { t.accent } else { t.input_border }),
                egui::StrokeKind::Inside,
            );
            if *p == Pick::None {
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, tl!("None"), crate::theme::regular(12.0), t.text);
            } else {
                for (row, label) in pick_labels(*p).iter().enumerate() {
                    let y = r.min.y + 12.0 + row as f32 * 14.0;
                    ui.painter().text(pos2(r.min.x + 26.0, y), egui::Align2::RIGHT_CENTER, label, crate::theme::regular(10.5), t.text);
                    ui.painter().line_segment([pos2(r.min.x + 32.0, y), pos2(r.max.x - 8.0, y)], Stroke::new(2.0, t.border_strong));
                }
            }
            let name = if *p == Pick::None { tl!("None").to_string() } else { pick_labels(*p).join(" ") };
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, on, &name));
            if resp.clicked() {
                picked = Some(*p);
            }
            if i % 4 == 3 {
                ui.end_row();
            }
        }
    });
    if let Some(p) = picked {
        form.numbering_changed = true;
        match p {
            Pick::None => form.numbering = None,
            _ => {
                let levels = form.numbering.get_or_insert_with(|| levels_for(ListKind::Numbered).into_iter().take(9).collect());
                while levels.len() < 9 {
                    levels.push(Level::default());
                }
                if let Some(l) = levels.get_mut(level as usize) {
                    match p {
                        Pick::Bullet => {
                            let b = levels_for(ListKind::Bullet).into_iter().nth(level as usize).unwrap_or_default();
                            l.format = NumFormat::Bullet;
                            l.text = b.text;
                            l.chr = b.chr;
                        }
                        Pick::Format(f, end) => {
                            l.format = f;
                            l.text = format!("%{}{end}", level + 1);
                            if l.chr.font.is_some() {
                                l.chr.font = None;
                            }
                        }
                        Pick::None => {}
                    }
                }
            }
        }
    }
    let Some(levels) = form.numbering.as_mut() else {
        ui.label(egui::RichText::new(tl!("Paragraphs in this style aren't numbered.")).small().color(t.text_dim));
        return;
    };
    heading(ui, tl!("Number"));
    let mut changed = false;
    let mut new_level = None;
    grid(ui, "number", |ui| {
        ui.label(tl!("The style is list level:"));
        let items: Vec<(u8, &str)> = (0..9u8).map(|i| (i, ["1", "2", "3", "4", "5", "6", "7", "8", "9"][i as usize])).collect();
        if let Some(v) = combo(ui, "num_level", 60.0, level, &items, tl!("The style is list level:")) {
            new_level = Some(v);
        }
        ui.end_row();
        let Some(lv) = levels.get_mut(level as usize) else { return };
        let l = ui.label(tl!("Number format:"));
        let mut text = lv.text.clone();
        if ui.add(egui::TextEdit::singleline(&mut text).desired_width(120.0).char_limit(64)).labelled_by(l.id).changed() {
            lv.text = text;
            changed = true;
        }
        ui.end_row();
        ui.label(tl!("Number style:"));
        if let Some(f) = combo(ui, "num_format", 150.0, lv.format, &FORMATS, tl!("Number style:")) {
            lv.format = f;
            changed = true;
        }
        ui.end_row();
        let l = ui.label(tl!("Start at:"));
        let mut start = lv.start;
        if ui.add(egui::DragValue::new(&mut start).range(0..=32_767)).labelled_by(l.id).changed() {
            lv.start = start;
            changed = true;
        }
        ui.end_row();
        ui.label(tl!("Number alignment:"));
        if let Some(a) = combo(
            ui,
            "num_align",
            100.0,
            lv.align,
            &[(Align::Left, "Left"), (Align::Center, "Center"), (Align::Right, "Right")],
            tl!("Number alignment:"),
        ) {
            lv.align = a;
            changed = true;
        }
        ui.end_row();
        let l = ui.label(tl!("Aligned at:"));
        if let Some(v) = length(ui, lv.indent - lv.hanging, &l) {
            lv.hanging = lv.indent - v;
            changed = true;
        }
        ui.end_row();
        let l = ui.label(tl!("Text indent at:"));
        if let Some(v) = length(ui, lv.indent, &l) {
            let aligned = lv.indent - lv.hanging;
            lv.indent = v;
            lv.hanging = v - aligned;
            changed = true;
        }
        ui.end_row();
        ui.label(tl!("Follow number with:"));
        let follow = [(LevelSuffix::Tab, "Tab character"), (LevelSuffix::Space, "Space"), (LevelSuffix::Nothing, "Nothing")];
        if let Some(s) = combo(ui, "num_follow", 120.0, lv.suffix, &follow, tl!("Follow number with:")) {
            lv.suffix = s;
            changed = true;
        }
        ui.end_row();
    });
    if let Some(v) = new_level {
        form.num_level = v;
        changed = true;
    }
    form.numbering_changed |= changed;
    ui.label(
        egui::RichText::new(tl!("OK gives the style a list of its own: every paragraph in the style is numbered with it.")).small().color(t.text_dim),
    );
}

// ---------------------------------------------------------------------------------------------
// Text Effect

#[derive(Clone, Copy, PartialEq)]
enum FillMode {
    Auto,
    Solid,
    Gradient,
    NoFill,
}

const REFLECTIONS: [(u8, &str); 4] = [(0, "No reflection"), (1, "Tight"), (2, "Half"), (3, "Full")];

fn effects(app: &mut WordApp, ui: &mut Ui, form: &mut StyleForm) {
    let (_, rc) = form.resolve(&app.session.doc);
    text_effects(app, ui, &rc, &mut form.chr);
}

/// The Text Effect page's fields for text resolving to `rc`, writing what is changed into
/// `chr` (the Font dialog's Text Effects page too).
pub(crate) fn text_effects(app: &mut WordApp, ui: &mut Ui, rc: &warkah_doc::resolve::ResolvedChar, chr: &mut warkah_doc::CharProps) {
    let theme = app.session.doc.settings.theme_colors.clone();
    let before: TextEffects = rc.text_effects.as_deref().cloned().unwrap_or_default();
    let mut te = before.clone();
    let text_color = match rc.color {
        TextColor::Rgb(c) => c,
        TextColor::Auto => Rgb::BLACK,
    };
    heading(ui, tl!("Text fill"));
    let mode = match &te.fill {
        None => FillMode::Auto,
        Some(TextFill::Solid { .. }) => FillMode::Solid,
        Some(TextFill::Gradient { .. }) => FillMode::Gradient,
        Some(TextFill::None) => FillMode::NoFill,
    };
    let fill_color = te.fill.as_ref().and_then(TextFill::main_color).unwrap_or(text_color);
    ui.horizontal_wrapped(|ui| {
        for (m, n) in
            [(FillMode::Auto, "Automatic"), (FillMode::Solid, "Solid fill"), (FillMode::Gradient, "Gradient fill"), (FillMode::NoFill, "No fill")]
        {
            if ui.radio(mode == m, tl!(n)).clicked() && mode != m {
                te.fill = match m {
                    FillMode::Auto => None,
                    FillMode::Solid => Some(TextFill::Solid { color: fill_color, transparency: 0.0 }),
                    FillMode::Gradient => Some(gradient(fill_color)),
                    FillMode::NoFill => Some(TextFill::None),
                };
            }
        }
    });
    if matches!(mode, FillMode::Solid | FillMode::Gradient) {
        crate::widgets::set_current_pick(ui.ctx(), Some(fill_color.hex()));
        let picked = crate::widgets::color_grid(ui, &theme);
        crate::widgets::set_current_pick(ui.ctx(), None);
        if let Some(c) = picked.as_deref().and_then(Rgb::parse) {
            te.fill = Some(if mode == FillMode::Gradient { gradient(c) } else { TextFill::Solid { color: c, transparency: 0.0 } });
        }
        if let Some(TextFill::Solid { transparency, .. }) = &mut te.fill {
            ui.add(egui::Slider::new(transparency, 0.0..=100.0).suffix("%").text(tl!("Transparency")));
        }
    }
    heading(ui, tl!("Text outline"));
    ui.horizontal(|ui| {
        let mut on = te.outline.is_some();
        if ui.checkbox(&mut on, tl!("Outline")).changed() {
            te.outline = on.then(TextOutline::default);
        }
        if let Some(o) = &mut te.outline {
            let mut hex = o.color.map(Rgb::hex).unwrap_or_default();
            let was = hex.clone();
            super::super::chrome::color_field(ui, &theme, &mut hex, "No Color", "");
            if hex != was {
                o.color = Rgb::parse(&hex);
            }
            let l = ui.label(tl!("Width:"));
            if let Some(w) = points(ui, o.width, 0.0..=warkah_doc::wordart::MAX_OUTLINE, &l) {
                o.width = w;
            }
        }
    });
    heading(ui, tl!("Shadow"));
    let shadow_id = te.shadow.and_then(|s| SHADOW_PRESETS.iter().map(|(id, _)| *id).find(|id| Shadow::preset(id) == Some(s))).unwrap_or("");
    let mut items: Vec<(&str, &str)> = vec![("", "No shadow")];
    items.extend(SHADOW_PRESETS.iter().copied());
    if te.shadow.is_some() && shadow_id.is_empty() {
        items.push(("custom", "Custom"));
    }
    let shown_id = if te.shadow.is_some() && shadow_id.is_empty() { "custom" } else { shadow_id };
    if let Some(v) = str_combo(ui, "shadow", shown_id, &items, tl!("Shadow")) {
        te.shadow = if v.is_empty() { None } else { Shadow::preset(&v).or(te.shadow) };
    }
    heading(ui, tl!("Glow"));
    ui.horizontal(|ui| {
        let mut on = te.glow.is_some();
        if ui.checkbox(&mut on, tl!("Glow")).changed() {
            te.glow = on.then(Glow::default);
        }
        if let Some(g) = &mut te.glow {
            let mut hex = g.color.hex();
            let was = hex.clone();
            super::super::chrome::color_field(ui, &theme, &mut hex, "No Color", "");
            if hex != was
                && let Some(c) = Rgb::parse(&hex)
            {
                g.color = c;
            }
            ui.add(egui::Slider::new(&mut g.size, 0.0..=40.0).suffix(format!(" {}", tl!("pt"))).text(tl!("Size")));
        }
    });
    ui.add_space(6.0);
    let cur = match te.reflection {
        None => 0u8,
        Some(r) if r.size <= 30.0 => 1,
        Some(r) if r.size <= 60.0 => 2,
        Some(_) => 3,
    };
    let mut v = None;
    ui.horizontal(|ui| {
        ui.label(tl!("Reflection:"));
        v = combo(ui, "reflection", 150.0, cur, &REFLECTIONS, tl!("Reflection:"));
    });
    if let Some(v) = v {
        te.reflection = match v {
            0 => None,
            1 => Some(Reflection { size: 25.0, ..Reflection::default() }),
            2 => Some(Reflection { size: 50.0, ..Reflection::default() }),
            _ => Some(Reflection { size: 90.0, ..Reflection::default() }),
        };
    }
    if te != before {
        let empty = te.fill.is_none() && te.outline.is_none() && te.shadow.is_none() && te.glow.is_none() && te.reflection.is_none();
        chr.text_effects = (!empty).then(|| Box::new(te));
    }
}

/// A top-to-bottom gradient from `c` to a lighter tint of it.
fn gradient(c: Rgb) -> TextFill {
    let tint = |v: u8| (v as f32 + (255.0 - v as f32) * 0.55) as u8;
    TextFill::Gradient {
        stops: vec![
            GradStop { pos: 0.0, color: c, transparency: 0.0 },
            GradStop { pos: 100.0, color: Rgb(tint(c.0), tint(c.1), tint(c.2)), transparency: 0.0 },
        ],
        angle: 90.0,
    }
}
