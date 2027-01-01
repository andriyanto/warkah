//! The Compress Pictures dialog, laid out as its approved design (Rancangan dialog Compress
//! Pictures): the side menu in the Font dialog's green, the options with what they would do
//! beside them, a second page listing the document's pictures, and a foot with Cancel and
//! Compress.
//!
//! The dialog only chooses: what the options would do is the engine's plan
//! (`warkah_engine::cmd::objects::compress_plan`), worked out from the document as it is each
//! frame, and nothing changes until Compress runs `picture.compress`.

use egui::{Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};
use serde_json::json;
use warkah_engine::cmd::objects::{CompressOptions, CompressPlan, PictureRow, compress_plan};

use super::Dialog;
use super::font_dialog::{Look, bottom_bar, form_style, section};
use crate::WordApp;
use crate::theme::{regular, semibold};

/// The pages of the side menu.
const PAGES: [(&str, &str); 2] = [("compress", "Compress"), ("pictures", "Pictures")];

/// The resolutions offered, with what each is for.
const RESOLUTIONS: [(u32, &str, &str); 4] = [
    (0, "Keep as it is", "pixels are not changed"),
    (220, "Print, 220 ppi", "sharp on paper and on most screens"),
    (150, "Screen, 150 ppi", "good for reading on a screen"),
    (96, "E-mail, 96 ppi", "smallest file, soft when printed"),
];

/// The design's 920 by 546 points under the title bar, smaller in a small window.
fn body_size(ctx: &egui::Context) -> Vec2 {
    let screen = ctx.content_rect().size();
    vec2((screen.x - 48.0).clamp(640.0, 920.0), (screen.y - 100.0).clamp(400.0, 546.0))
}

/// A size in megabytes to one decimal, as the design writes it; in kilobytes below a tenth of one.
fn megabytes(bytes: u64) -> String {
    if bytes < 104_858 {
        return crate::i18n::fmt(tl!("{size} KB"), &[("size", &bytes.div_ceil(1024).to_string())]);
    }
    let tenths = (bytes as f64 / 104_857.6).round() as u64;
    crate::i18n::fmt(tl!("{size} MB"), &[("size", &format!("{}.{}", tenths / 10, tenths % 10))])
}

fn pixels(p: (u32, u32)) -> String {
    crate::i18n::fmt(tl!("{width} × {height}"), &[("width", &p.0.to_string()), ("height", &p.1.to_string())])
}

fn centimetres(points: (f32, f32)) -> String {
    let cm = |pt: f32| format!("{:.1}", pt / 72.0 * 2.54);
    crate::i18n::fmt(tl!("{width} × {height} cm"), &[("width", &cm(points.0)), ("height", &cm(points.1))])
}

fn dim(ui: &mut Ui, k: &Look, text: &str) {
    ui.add(egui::Label::new(egui::RichText::new(text).font(regular(12.0)).color(k.dim)).wrap());
}

/// A button as designed: 32 points tall, filled with the accent when `primary`.
fn button(ui: &mut Ui, k: &Look, text: &str, primary: bool, enabled: bool) -> bool {
    let rich = egui::RichText::new(text).font(if primary { semibold(13.0) } else { regular(13.0) });
    let b = if primary {
        egui::Button::new(rich.color(crate::theme::Tokens::get(ui.ctx()).on_accent)).fill(k.accent)
    } else {
        egui::Button::new(rich.color(k.text)).fill(k.field).stroke(Stroke::new(1.0, k.field_border))
    };
    ui.add_enabled(enabled, b.min_size(vec2(88.0, 32.0)).corner_radius(6.0)).clicked()
}

/// A bar `fraction` full.
fn bar(ui: &mut Ui, k: &Look, fraction: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 10.0), Sense::hover());
    ui.painter().rect_filled(r, 5.0, k.bar);
    let filled = Rect::from_min_size(r.min, vec2(r.width() * fraction.clamp(0.0, 1.0), r.height()));
    ui.painter().rect_filled(filled, 5.0, k.accent);
}

/// A row of a list of facts: what, and how many.
fn fact(ui: &mut Ui, k: &Look, what: &str, how: &str) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(what).font(regular(12.5)).color(k.text));
        ui.with_layout(crate::rtl::far_side(ui, egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(how).font(regular(12.5)).color(k.text));
        });
    });
}

/// The dialog's body. Returns true to close.
pub(super) fn compress_pictures_dialog(app: &mut WordApp, ui: &mut Ui, d: &mut Dialog) -> bool {
    let Dialog::CompressPictures { page, all, ppi, delete_cropped, discard_originals, can_select } = d else { return false };
    let k = Look::of(ui);
    let size = body_size(ui.ctx());
    let (bar_h, nav_w) = (54.0, 168.0);
    let content_h = size.y - bar_h;
    let options = CompressOptions { all: *all || !*can_select, ppi: *ppi, delete_cropped: *delete_cropped, discard_originals: *discard_originals };
    let plan = compress_plan(&app.session, &options);
    // Every picture in the document, for "All pictures in this document (12)".
    let count = if options.all { plan.rows.len() } else { compress_plan(&app.session, &CompressOptions { all: true, ..options }).rows.len() };
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    let mut go = None;
    crate::rtl::horizontal_top(ui, |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        go = side_menu(ui, page, vec2(nav_w, content_h), &k);
        let page_w = size.x - nav_w;
        ui.allocate_ui_with_layout(vec2(page_w, content_h), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(page_w);
            ui.set_height(content_h);
            egui::Frame::new().inner_margin(egui::Margin { left: 22, right: 22, top: 18, bottom: 12 }).show(ui, |ui| {
                ui.set_width(page_w - 44.0);
                form_style(ui, &k);
                ui.spacing_mut().item_spacing = vec2(8.0, 7.0);
                if page.as_str() == "pictures" {
                    pictures_page(app, ui, &plan, &k);
                } else {
                    crate::rtl::horizontal_top(ui, |ui| {
                        let result_w = 250.0;
                        let form_w = ui.available_width() - result_w - 22.0;
                        ui.allocate_ui_with_layout(vec2(form_w, content_h - 30.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                            ui.set_width(form_w);
                            options_form(ui, &k, count, *can_select, all, ppi, delete_cropped, discard_originals);
                        });
                        ui.add_space(22.0);
                        ui.allocate_ui_with_layout(vec2(result_w, content_h - 30.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                            ui.set_width(result_w);
                            result(ui, &k, &plan, &options);
                        });
                    });
                }
            });
        });
    });
    if let Some(to) = go {
        *page = to.to_string();
    }
    // The foot: Cancel and Compress.
    let foot = bottom_bar(ui, vec2(size.x, bar_h), &k);
    let mut close = false;
    let mut run = false;
    ui.scope_builder(egui::UiBuilder::new().max_rect(foot).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
        form_style(ui, &k);
        ui.spacing_mut().item_spacing = vec2(10.0, 0.0);
        run = button(ui, &k, tl!("Compress"), true, !plan.rows.is_empty());
        close = button(ui, &k, tl!("Cancel"), false, true) || ui.input(|i| i.key_pressed(egui::Key::Escape));
    });
    if run {
        let params = json!({
            "scope": if options.all { "all" } else { "selected" },
            "ppi": options.ppi,
            "deleteCropped": options.delete_cropped,
            "discardOriginals": options.discard_originals,
        });
        match app.run("picture.compress", params) {
            Ok(done) => {
                let (before, after) = (done["before"].as_u64().unwrap_or(0), done["after"].as_u64().unwrap_or(0));
                app.status(crate::i18n::fmt(
                    tl!("Pictures compressed: {before} to {after}"),
                    &[("before", &megabytes(before)), ("after", &megabytes(after))],
                ));
            }
            Err(e) => app.status(e.to_string()),
        }
        close = true;
    }
    close
}

/// The side menu: the two pages. The page clicked, if any.
fn side_menu(ui: &mut Ui, page: &str, size: Vec2, k: &Look) -> Option<&'static str> {
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter_at(r);
    p.rect_filled(r, 0.0, k.nav);
    let mut picked = None;
    let mut y = r.min.y + 14.0;
    for (id, name) in PAGES {
        let row = Rect::from_min_size(pos2(r.min.x + 10.0, y), vec2(r.width() - 20.0, 36.0));
        let on = page == id;
        let resp = ui.interact(row, ui.scope_id().with(("compress_nav", id)), Sense::click());
        if on {
            p.rect_filled(row, 6.0, k.nav_on);
        } else if resp.hovered() {
            p.rect_filled(row, 6.0, k.nav_on.gamma_multiply(0.35));
        }
        let font = if on { semibold(13.5) } else { regular(13.5) };
        p.text(pos2(row.min.x + 12.0, row.center().y), egui::Align2::LEFT_CENTER, tl!(name), font, crate::theme::Tokens::get(ui.ctx()).on_accent);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, tl!(name)));
        if resp.clicked() {
            picked = Some(id);
        }
        y += 40.0;
    }
    picked
}

/// Apply to, Resolution and Options.
#[allow(clippy::too_many_arguments)]
fn options_form(
    ui: &mut Ui,
    k: &Look,
    count: usize,
    can_select: bool,
    all: &mut bool,
    ppi: &mut u32,
    delete_cropped: &mut bool,
    discard_originals: &mut bool,
) {
    let text = |s: &str| egui::RichText::new(s).font(regular(13.5)).color(k.text);
    section(ui, tl!("Apply to"));
    ui.add_enabled_ui(can_select, |ui| ui.radio_value(all, false, text(tl!("Selected picture only"))));
    let every = crate::i18n::fmt(tl!("All pictures in this document ({count})"), &[("count", &count.to_string())]);
    let mut every_on = *all || !can_select;
    if ui.radio_value(&mut every_on, true, text(&every)).clicked() {
        *all = true;
    }
    ui.add_space(7.0);
    section(ui, tl!("Resolution"));
    for (value, name, what) in RESOLUTIONS {
        let mut job = egui::text::LayoutJob::default();
        job.append(tl!(name), 0.0, egui::TextFormat { font_id: regular(13.5), color: k.text, ..Default::default() });
        job.append(&format!(" · {}", tl!(what)), 0.0, egui::TextFormat { font_id: regular(13.5), color: k.dim, ..Default::default() });
        if ui.radio(*ppi == value, job).clicked() {
            *ppi = value;
        }
    }
    dim(ui, k, tl!("A picture already below the chosen resolution is left alone; nothing is ever enlarged."));
    ui.add_space(7.0);
    section(ui, tl!("Options"));
    ui.checkbox(delete_cropped, text(tl!("Delete cropped areas of pictures")));
    ui.checkbox(discard_originals, text(tl!("Discard original pictures")));
    if *discard_originals {
        // The warning of the design: what is given up, and when to give it up.
        let warn = crate::theme::Tokens::get(ui.ctx()).orange;
        ui.horizontal(|ui| {
            ui.add_space(24.0);
            egui::Frame::new().fill(warn.gamma_multiply(0.18)).stroke(Stroke::new(1.0, warn)).corner_radius(6.0).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let note = tl!("Reset Picture will no longer go back to the picture as it was before corrections. Use this before sharing a file, so nobody can recover what a correction covered.");
                ui.add(egui::Label::new(egui::RichText::new(note).font(regular(12.0)).color(k.text)).wrap());
            });
        });
    }
}

/// What the options would do: sizes now and afterwards, and how many pictures each part touches.
fn result(ui: &mut Ui, k: &Look, plan: &CompressPlan, options: &CompressOptions) {
    section(ui, tl!("Result"));
    egui::Frame::new().fill(k.preview_bg).stroke(Stroke::new(1.0, k.tile_border)).corner_radius(8.0).inner_margin(14.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing = vec2(8.0, 5.0);
        let line = |ui: &mut Ui, what: &str, bytes: u64| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(what).font(regular(12.5)).color(k.text));
                ui.with_layout(crate::rtl::far_side(ui, egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(megabytes(bytes)).font(semibold(12.5)).color(k.text));
                });
            });
        };
        line(ui, tl!("Pictures now"), plan.now);
        bar(ui, k, 1.0);
        ui.add_space(6.0);
        line(ui, tl!("After, about"), plan.after);
        let share = if plan.now == 0 { 1.0 } else { plan.after as f32 / plan.now as f32 };
        bar(ui, k, share);
        ui.add_space(6.0);
        let smaller = ((1.0 - share) * 100.0).round().clamp(0.0, 100.0) as u32;
        let headline = if smaller == 0 {
            tl!("No smaller").to_string()
        } else {
            crate::i18n::fmt(tl!("{percent}% smaller"), &[("percent", &smaller.to_string())])
        };
        ui.label(egui::RichText::new(headline).font(semibold(22.0)).color(k.head));
    });
    ui.add_space(5.0);
    if options.ppi > 0 {
        fact(ui, k, &crate::i18n::fmt(tl!("Resampled to {ppi} ppi"), &[("ppi", &options.ppi.to_string())]), &plan.resampled.to_string());
        fact(ui, k, tl!("Already small enough"), &plan.small_enough.to_string());
    }
    if options.delete_cropped {
        fact(ui, k, tl!("Cropped areas deleted"), &plan.cropped.to_string());
    }
    if options.discard_originals {
        fact(ui, k, tl!("Originals discarded"), &plan.originals.to_string());
    }
    ui.add_space(5.0);
    dim(ui, k, tl!("An estimate. Undo brings every picture back until the document is closed."));
}

/// What the options would do to one picture, in a few words.
fn outcome(row: &PictureRow) -> (String, bool) {
    let mut parts = Vec::new();
    if let Some(new) = row.new_pixels {
        parts.push(pixels(new));
        parts.push(megabytes(row.after_bytes));
    }
    if row.original_discarded > 0 {
        parts.push(tl!("original discarded").to_string());
    }
    if parts.is_empty() { (tl!("Left as it is").to_string(), false) } else { (parts.join(" · "), true) }
}

/// The document's pictures, largest first, with what the options would do to each. A row of a
/// picture in the body goes to it when clicked.
fn pictures_page(app: &mut WordApp, ui: &mut Ui, plan: &CompressPlan, k: &Look) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(tl!("Pictures in this document, largest first")).font(semibold(12.5)).color(k.head));
        ui.with_layout(crate::rtl::far_side(ui, egui::Align::Center), |ui| {
            let total =
                crate::i18n::fmt(tl!("{count} pictures · {size}"), &[("count", &plan.rows.len().to_string()), ("size", &megabytes(plan.now))]);
            ui.label(egui::RichText::new(total).font(regular(12.5)).color(k.dim));
        });
    });
    let layout = app.session.layout();
    let columns = [0.10, 0.19, 0.19, 0.12, 0.12, 0.28];
    let heads = ["Page", "Pixels", "Shown at", "Now", "Size", "With these settings"];
    let mut go = None;
    egui::Frame::new().stroke(Stroke::new(1.0, k.tile_border)).corner_radius(8.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let width = ui.available_width();
        let cells = |ui: &mut Ui, r: Rect, texts: &[String; 6], font: egui::FontId, colours: [egui::Color32; 6]| {
            let mut x = r.min.x + 12.0;
            for ((share, text), colour) in columns.iter().zip(texts).zip(colours) {
                let cell = Rect::from_min_size(pos2(x, r.min.y), vec2((width - 24.0) * share - 8.0, r.height()));
                let galley = ui.painter().layout(text.clone(), font.clone(), colour, cell.width());
                ui.painter().with_clip_rect(cell).galley(pos2(cell.min.x, cell.center().y - galley.size().y / 2.0), galley, colour);
                x += (width - 24.0) * share;
            }
        };
        let (head, _) = ui.allocate_exact_size(vec2(width, 32.0), Sense::hover());
        ui.painter().rect_filled(head, egui::CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }, k.tile_on);
        cells(ui, head, &heads.map(|h| tl!(h).to_string()), semibold(12.0), [k.head; 6]);
        egui::ScrollArea::vertical().max_height((ui.available_height() - 46.0).max(120.0)).auto_shrink([false, true]).show(ui, |ui| {
            for (i, row) in plan.rows.iter().enumerate() {
                let (after, changes) = outcome(row);
                let page = row.block.and_then(|b| layout.page_of(&warkah_doc::Pos::body(b, 0))).map(|p| (p + 1).to_string());
                let texts = [
                    page.unwrap_or_else(|| "–".into()),
                    row.pixels.map_or_else(|| "–".into(), pixels),
                    centimetres(row.shown),
                    if row.ppi == 0 { "–".into() } else { crate::i18n::fmt(tl!("{ppi} ppi"), &[("ppi", &row.ppi.to_string())]) },
                    megabytes(row.bytes),
                    after,
                ];
                let (r, _) = ui.allocate_exact_size(vec2(width, 34.0), Sense::hover());
                let resp = ui.interact(r, ui.scope_id().with(("compress_row", i)), if row.block.is_some() { Sense::click() } else { Sense::hover() });
                if resp.hovered() && row.block.is_some() {
                    ui.painter().rect_filled(r, 0.0, k.menu_on);
                }
                ui.painter().line_segment([r.left_top(), r.right_top()], Stroke::new(1.0, k.light_rule));
                let last = if changes { k.head } else { k.dim };
                cells(ui, r, &texts, regular(13.0), [k.text, k.text, k.text, k.text, k.text, last]);
                let told = texts.join(", ");
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &told));
                if resp.clicked() {
                    go = row.block;
                }
            }
        });
    });
    dim(
        ui,
        k,
        tl!(
            "\"Now\" is the picture's pixels over the size it is shown at. A photograph shown 16 cm wide often has far more pixels than any screen or printer can use."
        ),
    );
    if let Some(block) = go {
        // To the picture: selected, and scrolled into view.
        let _ = app.run("select.range", json!({"anchor": {"block": block, "off": 0}, "focus": {"block": block, "off": 0}}));
        app.canvas.scroll_to_caret = true;
    }
}
