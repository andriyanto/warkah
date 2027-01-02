//! The Size dialog (Picture Format › Size launcher), in the Font dialog's form: the side menu in
//! its green, a page of fields, and a bottom bar with OK and Cancel. Its pages are Size (height,
//! width, rotation, scale, and the original size with Reset), Crop and Alt Text; a shape has the
//! Size page alone. Nothing changes until OK, which is one undo step ([`SizeForm::apply`]).

use egui::{Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};

use super::page::SizeForm;
use super::{MeasureExt, WordApp, unit};
use crate::dialogs::font_dialog::{Look, bar_buttons, bottom_bar, form_style, label, nav_item, section};
use crate::theme::{regular, semibold};

/// The side menu's pages: id, name, icon, and the line under the page's title.
const PAGES: [(&str, &str, &str, &str); 3] = [
    ("size", "Size", "size", "Height, width, rotation and scale"),
    ("crop", "Crop", "crop", "What is cut off each side of the picture"),
    ("alt", "Alt Text", "altText", "A description for people who cannot see the picture"),
];

/// 680 by 430 points under the title bar, smaller in a small window.
fn body_size(ctx: &egui::Context) -> Vec2 {
    let screen = ctx.content_rect().size();
    vec2((screen.x - 48.0).clamp(520.0, 680.0), (screen.y - 100.0).clamp(340.0, 430.0))
}

/// The Size page's icon: a frame, and an arrow from its corner to the size it is pulled to.
fn size_icon(p: &egui::Painter, at: Rect, c: egui::Color32) {
    let pen = Stroke::new(1.45, c);
    let at = at.shrink(2.5);
    let small = Rect::from_min_max(pos2(at.min.x, at.min.y + at.height() * 0.4), pos2(at.min.x + at.width() * 0.6, at.max.y));
    p.rect_stroke(small, 1.5, pen, egui::StrokeKind::Middle);
    let (from, to) = (pos2(small.max.x + 1.5, small.min.y - 1.5), pos2(at.max.x, at.min.y));
    p.line_segment([from, to], pen);
    p.add(egui::Shape::line(vec![pos2(to.x - 4.5, to.y), to, pos2(to.x, to.y + 4.5)], pen));
}

fn side_menu(ui: &mut Ui, f: &mut SizeForm, size: Vec2, k: &Look) {
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter_at(r);
    p.rect_filled(r, 0.0, k.nav);
    let white = egui::Color32::WHITE;
    let title = if f.picture { tl!("Picture") } else { tl!("Shape") };
    p.text(pos2(r.min.x + 16.0, r.min.y + 12.0), egui::Align2::LEFT_TOP, title, semibold(15.0), white);
    let now = format!("{} × {}", crate::options::length(f.width), crate::options::length(f.height));
    p.text(pos2(r.min.x + 16.0, r.min.y + 33.0), egui::Align2::LEFT_TOP, now, regular(12.0), k.nav_sub);
    let mut y = r.min.y + 60.0;
    for (id, name, icon, _) in PAGES.into_iter().take(if f.picture { 3 } else { 1 }) {
        let row = Rect::from_min_size(pos2(r.min.x + 8.0, y), vec2(r.width() - 16.0, 34.0));
        let draw = |p: &egui::Painter, at: Rect| match icon {
            "size" => size_icon(p, at, white),
            _ => crate::icons::paint(p, at, icon, white, white),
        };
        if nav_item(ui, &p, row, name, f.page == id, k, draw).clicked() {
            f.page = id;
        }
        y += 36.0;
    }
}

/// A row of a page: the label in a column 96 points wide, then the field.
fn row<R>(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui, egui::Id) -> R) -> R {
    ui.horizontal(|ui| {
        let id = ui.allocate_ui_with_layout(vec2(96.0, 26.0), egui::Layout::left_to_right(egui::Align::Center), |ui| label(ui, name).id).inner;
        ui.add_space((96.0 - ui.min_rect().width()).max(0.0));
        add(ui, id)
    })
    .inner
}

/// A number box 110 points wide. The value is applied once typed (Enter, Tab or a click
/// elsewhere, OK included), so a half-typed number never moves the other side; a value already
/// outside the range is shown as it is, not clamped (which egui would report as a change).
fn number(ui: &mut Ui, name: egui::Id, field: egui::DragValue<'_>) -> bool {
    ui.add_sized(vec2(110.0, 26.0), field.clamp_existing_to_range(false).update_while_editing(false)).labelled_by(name).changed()
}

fn size_page(ui: &mut Ui, f: &mut SizeForm, k: &Look) {
    let unit = unit();
    let pt = unit.pt_per_unit();
    let length = |ui: &mut Ui, name: &str, points: f32| {
        let was = points / pt;
        let mut v = was;
        let changed = row(ui, tl!(name), |ui, id| {
            number(ui, id, egui::DragValue::new(&mut v).speed(1.0 / pt).range(1.0 / pt..=4000.0 / pt).measure(unit).max_decimals(2))
        });
        (changed && v != was).then_some(v * pt)
    };
    let percent = |ui: &mut Ui, name: &str, was: f32| {
        let mut v = was;
        let changed =
            row(ui, tl!(name), |ui, id| number(ui, id, egui::DragValue::new(&mut v).speed(1.0).range(1.0..=10_000.0).suffix(" %").max_decimals(1)));
        (changed && v != was).then_some(v)
    };
    let text = |s: &str| egui::RichText::new(s).font(regular(13.0)).color(k.text);
    crate::rtl::horizontal_top(ui, |ui| {
        // The gap between the two columns is the 18 points below, and nothing more.
        let between = std::mem::replace(&mut ui.spacing_mut().item_spacing.x, 0.0);
        let card_w = 190.0;
        let form_w = ui.available_width() - card_w - 18.0;
        ui.allocate_ui_with_layout(vec2(form_w, ui.available_height()), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(form_w);
            ui.spacing_mut().item_spacing = vec2(between, 6.0);
            section(ui, tl!("Size"));
            if let Some(h) = length(ui, "Height:", f.height) {
                f.set_height(h);
            }
            if let Some(w) = length(ui, "Width:", f.width) {
                f.set_width(w);
            }
            let mut deg = f.rotation;
            if row(ui, tl!("Rotation:"), |ui, id| {
                number(ui, id, egui::DragValue::new(&mut deg).speed(1.0).range(-360.0..=360.0).max_decimals(1).suffix("°"))
            }) {
                f.rotation = deg;
            }
            ui.add_space(8.0);
            section(ui, tl!("Scale"));
            let (sw, sh) = f.scale();
            if let Some(p) = percent(ui, "Height:", sh) {
                f.set_scale_height(p);
            }
            if let Some(p) = percent(ui, "Width:", sw) {
                f.set_scale_width(p);
            }
            ui.add_space(2.0);
            ui.checkbox(&mut f.lock, text(tl!("Lock aspect ratio")));
            ui.add_enabled_ui(f.original.is_some(), |ui| ui.checkbox(&mut f.relative, text(tl!("Relative to original picture size"))));
        });
        ui.add_space(18.0);
        let Some((w, h)) = f.uncropped else { return };
        ui.allocate_ui_with_layout(vec2(card_w, ui.available_height()), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(card_w);
            ui.spacing_mut().item_spacing.x = between;
            section(ui, tl!("Original size"));
            ui.add_space(2.0);
            egui::Frame::new().fill(k.preview_bg).stroke(Stroke::new(1.0, k.tile_border)).corner_radius(8.0).inner_margin(12.0).show(ui, |ui| {
                ui.set_width(card_w - 24.0);
                ui.spacing_mut().item_spacing.y = 5.0;
                let fact = |ui: &mut Ui, what: &str, how: String| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(what.trim_end_matches(':')).font(regular(12.5)).color(k.label));
                        ui.with_layout(crate::rtl::far_side(ui, egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(how).font(semibold(12.5)).color(k.text));
                        });
                    });
                };
                fact(ui, tl!("Height:"), crate::options::length(h));
                fact(ui, tl!("Width:"), crate::options::length(w));
                if let Some((pw, ph)) = f.pixels {
                    let (pw, ph) = (pw.to_string(), ph.to_string());
                    let pixels = crate::i18n::fmt(tl!("{width} × {height} pixels"), &[("width", &pw), ("height", &ph)]);
                    ui.label(egui::RichText::new(pixels).font(regular(12.0)).color(k.dim));
                }
                ui.add_space(4.0);
                let reset = egui::Button::new(text(tl!("Reset"))).min_size(vec2(card_w - 24.0, 28.0)).corner_radius(6.0);
                if ui.add(reset).on_hover_text(tl!("Back to the picture's original size")).clicked() {
                    f.reset();
                }
            });
        });
    });
}

fn crop_page(ui: &mut Ui, f: &mut SizeForm, k: &Look) {
    ui.spacing_mut().item_spacing.y = 6.0;
    section(ui, tl!("Crop"));
    for (side, name) in ["Left:", "Top:", "Right:", "Bottom:"].into_iter().enumerate() {
        let was = f.crop.get(side).copied().unwrap_or(0.0) * 100.0;
        let mut v = was;
        if row(ui, tl!(name), |ui, id| number(ui, id, egui::DragValue::new(&mut v).speed(0.5).range(0.0..=95.0).suffix(" %").max_decimals(1)))
            && v != was
        {
            f.set_crop(side, v);
        }
    }
    ui.add_space(4.0);
    let reset =
        egui::Button::new(egui::RichText::new(tl!("Reset Crop")).font(regular(13.0)).color(k.text)).min_size(vec2(110.0, 28.0)).corner_radius(6.0);
    if ui.add_enabled(f.crop != [0.0; 4], reset).clicked() {
        for side in 0..4 {
            f.set_crop(side, 0.0);
        }
    }
    ui.add_space(6.0);
    let note = tl!(
        "A percentage of the picture's own width or height. The picture keeps its size on the page; to crop by hand, use Crop on the ribbon and drag the handles."
    );
    ui.add(egui::Label::new(egui::RichText::new(note).font(regular(12.0)).color(k.dim)).wrap());
}

fn alt_page(ui: &mut Ui, f: &mut SizeForm, k: &Look) {
    section(ui, tl!("Alt Text"));
    ui.add_space(2.0);
    let w = ui.available_width();
    let field = egui::TextEdit::multiline(&mut f.alt).desired_width(w).desired_rows(6).hint_text(tl!("Alt text")).font(regular(13.0));
    let r = ui.add_sized(vec2(w, 130.0), field);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, tl!("Alt text")));
    ui.add_space(6.0);
    let note = tl!("One or two sentences that say what the picture shows. A screen reader reads it aloud, and it is saved with the document.");
    ui.add(egui::Label::new(egui::RichText::new(note).font(regular(12.0)).color(k.dim)).wrap());
}

/// The Size dialog; returns true to close it.
pub(super) fn size_ui(app: &mut WordApp, ui: &mut Ui, f: &mut SizeForm) -> bool {
    if !f.follow(app) {
        return true;
    }
    let k = Look::of(ui);
    let size = body_size(ui.ctx());
    let (bar_h, nav_w) = (56.0, 168.0);
    let content_h = size.y - bar_h;
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    crate::rtl::horizontal_top(ui, |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        side_menu(ui, f, vec2(nav_w, content_h), &k);
        let page_w = size.x - nav_w;
        ui.allocate_ui_with_layout(vec2(page_w, content_h), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(page_w);
            ui.set_height(content_h);
            egui::Frame::new().inner_margin(egui::Margin { left: 20, right: 20, top: 12, bottom: 12 }).show(ui, |ui| {
                ui.set_width(page_w - 40.0);
                form_style(ui, &k);
                let (_, title, _, hint) = PAGES.into_iter().find(|p| p.0 == f.page).unwrap_or(PAGES[0]);
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(egui::RichText::new(tl!(title)).font(semibold(16.0)).color(k.text));
                ui.label(egui::RichText::new(tl!(hint)).font(regular(12.0)).color(k.dim));
                ui.add_space(10.0);
                ui.spacing_mut().item_spacing.y = 4.0;
                match f.page {
                    "crop" if f.picture => crop_page(ui, f, &k),
                    "alt" if f.picture => alt_page(ui, f, &k),
                    _ => size_page(ui, f, &k),
                }
            });
        });
    });
    let bar = bottom_bar(ui, vec2(size.x, bar_h), &k);
    let (ok, cancel) = ui
        .scope_builder(egui::UiBuilder::new().max_rect(bar).layout(crate::rtl::row_layout(ui, egui::Align::Center)), |ui| {
            form_style(ui, &k);
            ui.spacing_mut().item_spacing.x = 12.0;
            ui.spacing_mut().interact_size.y = 30.0;
            // The unit the lengths are shown and typed in (File › Options' own, so the ribbon
            // and the ruler follow), as in the Modify Style dialog.
            crate::dialogs::modify_style::unit_picker(app, ui);
            ui.add_space((ui.available_width() - 2.0 * 80.0 - 12.0).max(0.0));
            // Enter ends the typing in a box, and is a new line in the alternative text: here
            // it is not OK, as it was not in this dialog before.
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
            let (ok, cancel) = bar_buttons(ui, &k);
            (ok && !enter, cancel)
        })
        .inner;
    if ok {
        return f.apply(app);
    }
    cancel
}
