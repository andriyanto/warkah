use super::common::{mi, mi_icon, mi_icon_text, mi_text, stack};
use super::{CONTENT_H, Rect, Sense, Target, Ui, WordApp, big, group, json, menu_button, small, vec2};

/// The Design tab's style set gallery in a box of its own, sized from its thumbnails and clipped
/// to it, with a gap on each side: the Colors and Fonts column can't be drawn over, or cut by,
/// the thumbnails (#638). In a right-to-left interface, the thumbnails lay out from the right
/// (#5750). Returns the box and the space the thumbnails used.
pub(super) fn style_set_box(app: &mut WordApp, ui: &mut Ui) -> (Rect, Rect) {
    ui.add_space(4.0);
    let (gallery, _) = ui.allocate_exact_size(vec2(crate::previews::STYLE_SET_GALLERY_W, CONTENT_H), Sense::hover());
    let mut gui = ui.new_child(egui::UiBuilder::new().max_rect(gallery).layout(crate::rtl::row_layout(ui, egui::Align::Min)));
    gui.set_clip_rect(gallery.intersect(ui.clip_rect()));
    gui.spacing_mut().item_spacing = vec2(1.0, 1.0);
    crate::previews::style_set_gallery(app, &mut gui);
    ui.add_space(8.0);
    (gallery, gui.min_rect())
}

pub(super) fn design(app: &mut WordApp, ui: &mut Ui) {
    group(ui, "Themes", None, app, |ui, app| {
        menu_button(ui, app, crate::widgets::MenuButtonOptions::new("themes", Some("Themes"), "Themes", true, "design.themes"), |ui, app| {
            for (name, ..) in warkah_engine::cmd::design::THEMES {
                mi(ui, app, name, "design.theme", json!({"name": name}));
            }
        });
    });
    group(ui, "Document Formatting", None, app, |ui, app| {
        style_set_box(app, ui);
        stack(ui, |ui| {
            menu_button(
                ui,
                app,
                crate::widgets::MenuButtonOptions::new("colors", Some("Colors"), "Theme Colors", false, "design.themeColors"),
                |ui, app| {
                    for (name, ..) in warkah_engine::cmd::design::THEMES {
                        mi(ui, app, name, "design.themeColors", json!({"name": name}));
                    }
                },
            );
            menu_button(
                ui,
                app,
                crate::widgets::MenuButtonOptions::new("fonts", Some("Fonts"), "Theme Fonts", false, "design.themeFonts"),
                |ui, app| {
                    for (name, h, b, _) in warkah_engine::cmd::design::THEMES {
                        mi_text(ui, app, &format!("{}: {h} / {b}", tl!(name)), "design.themeFonts", json!({"heading": h, "body": b}));
                    }
                },
            );
        });
        stack(ui, |ui| {
            menu_button(
                ui,
                app,
                crate::widgets::MenuButtonOptions::new(
                    "paraSpacing",
                    Some("Paragraph Spacing"),
                    "Paragraph Spacing",
                    false,
                    "design.paragraphSpacing",
                ),
                |ui, app| {
                    for (l, v) in [
                        ("Default", "default"),
                        ("No Paragraph Space", "none"),
                        ("Compact", "compact"),
                        ("Tight", "tight"),
                        ("Open", "open"),
                        ("Relaxed", "relaxed"),
                        ("Double", "double"),
                    ] {
                        // "Open" here is roomy spacing, not the file verb: only a `spacing` row
                        // translates it, else it stays English.
                        if l == "Open" {
                            let label = crate::i18n::get("spacing", l).unwrap_or(l);
                            mi_icon_text(ui, app, "mi.paraSpacing.open", label, "design.paragraphSpacing", json!({"value": v}));
                            continue;
                        }
                        mi_icon(ui, app, &format!("mi.paraSpacing.{v}"), l, "design.paragraphSpacing", json!({"value": v}));
                    }
                },
            );
            small(ui, app, "effectsDesign", Some("Effects"), "Effects", crate::widgets::ButtonAction::new("design.effects", json!({}), false));
            small(
                ui,
                app,
                "setDefault",
                Some("Set as Default"),
                "Set as Default",
                crate::widgets::ButtonAction::new("design.setDefault", json!({}), false),
            );
        });
    });
    group(ui, "Page Background", None, app, |ui, app| {
        menu_button(
            ui,
            app,
            crate::widgets::MenuButtonOptions::new("watermark", Some("Watermark"), "Watermark", true, "design.watermark"),
            |ui, app| {
                watermark_gallery(ui, app);
                ui.separator();
                mi_icon(ui, app, "mi.watermark.custom", "Custom Watermark…", "ui.dialog", json!({"name": "watermark"}));
                mi_icon(ui, app, "mi.watermark.remove", "Remove Watermark", "design.watermark", json!({"remove": true}));
            },
        );
        menu_button(
            ui,
            app,
            crate::widgets::MenuButtonOptions::new("pageColor", Some("Page\nColor"), "Page Color", true, "design.pageColor"),
            |ui, app| {
                mi_icon(ui, app, "mi.color.none", "No Color", "design.pageColor", json!({"color": null}));
                let theme = app.session.doc.settings.theme_colors.clone();
                crate::colors::menu(ui, app, &theme, Target::cmd("design.pageColor"));
            },
        );
        big(ui, app, "pageBorders", "Page\nBorders", "design.pageBorders", json!({}), false);
    });
}

/// The ready-made watermarks, in the gallery's order.
pub(crate) const WATERMARKS: [&str; 6] = ["DRAFT", "CONFIDENTIAL", "DO NOT COPY", "SAMPLE", "ASAP", "URGENT"];
const WATERMARKS_PER_ROW: usize = 3;
const WATERMARK_TILE: egui::Vec2 = vec2(112.0, 130.0);
const WATERMARK_PAGE: egui::Vec2 = vec2(76.0, 98.0);

/// Design › Watermark's gallery: each ready-made watermark as a small page with its word across
/// it, as it comes out in the document, and its name below. The one the document has is marked;
/// a watermark of the user's own making (other words, or not across the page) marks none.
fn watermark_gallery(ui: &mut Ui, app: &mut WordApp) {
    let t = crate::theme::Tokens::get(ui.ctx());
    let enabled = crate::widgets::enabled(app, "design.watermark");
    let ready = warkah_doc::Watermark::default();
    let current = app.session.doc.settings.watermark.clone();
    ui.add_enabled_ui(enabled, |ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for row in WATERMARKS.chunks(WATERMARKS_PER_ROW) {
            ui.horizontal(|ui| {
                for word in row {
                    let name = tl!(word);
                    let on = current.as_ref().is_some_and(|w| w.text == *word && w.diagonal == ready.diagonal && w.size.is_none());
                    let (r, resp) = ui.allocate_exact_size(WATERMARK_TILE, Sense::click());
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), on, name));
                    crate::widgets::bg(ui, r, &resp, on, &t);
                    if ui.is_rect_visible(r) {
                        let page = Rect::from_min_size(egui::pos2(r.center().x - WATERMARK_PAGE.x / 2.0, r.min.y + 7.0), WATERMARK_PAGE);
                        watermark_page(ui.painter(), page, word, &ready, &t);
                        let below = egui::pos2(r.center().x, r.max.y - 6.0);
                        let color = if ui.is_enabled() { t.text } else { t.text_disabled };
                        ui.painter().text(below, egui::Align2::CENTER_BOTTOM, name, egui::FontId::proportional(11.0), color);
                    }
                    if resp.clicked() {
                        crate::widgets::run_from_ribbon(app, "design.watermark", json!({"text": word}));
                        ui.close();
                    }
                }
            });
        }
    });
}

/// A page with `word` across it as the watermark `look`: behind the text's lines, from the
/// lower left to the upper right, as large as the page lets it be. The page is white in every
/// theme, as the document's is.
fn watermark_page(painter: &egui::Painter, page: Rect, word: &str, look: &warkah_doc::Watermark, t: &crate::theme::Tokens) {
    use egui::{Color32, Stroke, pos2};
    painter.rect_filled(page, 0.0, Color32::WHITE);
    let inside = painter.with_clip_rect(page.shrink(1.0));
    let color = crate::theme::c32(look.color);
    let font = |size: f32| crate::theme::semibold_or_regular(painter.ctx(), size);
    // Its size from its length: the word spans most of the page's diagonal.
    let width_at_ten = painter.layout_no_wrap(word.to_string(), font(10.0), color).size().x.max(1.0);
    let across = page.width().hypot(page.height()) * 0.66;
    let galley = painter.layout_no_wrap(word.to_string(), font((10.0 * across / width_at_ten).clamp(6.0, 24.0)), color);
    let angle = if look.diagonal { -std::f32::consts::FRAC_PI_4 } else { 0.0 };
    // The text turns about its top left corner: put that where the turned text's middle is the page's.
    let (half, (sin, cos)) = (galley.size() / 2.0, angle.sin_cos());
    let middle = vec2(half.x * cos - half.y * sin, half.x * sin + half.y * cos);
    inside.add(egui::epaint::TextShape::new(page.center() - middle, galley, color).with_angle(angle));
    // The text's lines, over the watermark: three paragraphs.
    let ink = Stroke::new(1.0, Color32::BLACK.gamma_multiply(0.22));
    let (x0, full) = (page.min.x + 9.0, page.width() - 18.0);
    let mut y = page.min.y + 11.0;
    for share in [1.0, 1.0, 0.7, 0.0, 1.0, 1.0, 1.0, 0.55, 0.0, 1.0, 1.0, 0.8] {
        if share > 0.0 {
            inside.line_segment([pos2(x0, y.round() + 0.5), pos2(x0 + full * share, y.round() + 0.5)], ink);
            y += 6.5;
        } else {
            y += 4.0;
        }
    }
    painter.rect_stroke(page, 0.0, Stroke::new(1.0, t.border_strong), egui::StrokeKind::Inside);
}
