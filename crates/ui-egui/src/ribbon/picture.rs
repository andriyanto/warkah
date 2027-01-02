use super::arrange::{align_menu, group_menu, rotate_menu, rotation_field, wrap_menu};
use super::common::{size_field, stack};
use super::picture_gallery::{Look, gallery, tile, transparency_tiles};
use super::shape::alt_text_group;
use super::{Target, Ui, WordApp, big, group, json, menu_button, small};

/// Draws the Picture Format tab's Adjust, Picture Styles, Accessibility (Alt Text), Arrange and
/// Size groups.
pub(super) fn picture_format(app: &mut WordApp, ui: &mut Ui) {
    group(ui, "Adjust", None, app, |ui, app| {
        menu_button(
            ui,
            app,
            crate::widgets::MenuButtonOptions::new(
                "pic.corrections",
                Some("Corrections"),
                "Brightness, contrast and sharpness",
                true,
                "picture.corrections",
            ),
            |ui, app| {
                let corrected = |label, b: f32, c: f32| tile(label, Look::Corrected(b, c), json!({"brightness": b, "contrast": c}));
                let tiles = [
                    corrected("Brighter +20%", 20.0, 0.0),
                    corrected("Darker −20%", -20.0, 0.0),
                    corrected("More Contrast +20%", 0.0, 20.0),
                    corrected("Less Contrast −20%", 0.0, -20.0),
                    tile("Sharpen", Look::Sharpened, json!({"sharpen": 40.0})),
                    tile("Soften", Look::Softened, json!({"sharpen": -40.0})),
                ];
                gallery(ui, app, "picture.corrections", 3, 122.0, &tiles);
            },
        );
        menu_button(
            ui,
            app,
            crate::widgets::MenuButtonOptions::new("pic.color", Some("Color"), "Saturation and recolor", true, "picture.color"),
            |ui, app| {
                let saturated = |label, v: f32| tile(label, Look::Saturated(v), json!({"mode": "saturation", "saturation": v}));
                let tiles = [
                    saturated("Full Saturation 100%", 100.0),
                    saturated("Muted 50%", 50.0),
                    saturated("Gray 0%", 0.0),
                    saturated("Vivid 200%", 200.0),
                    tile("Grayscale", Look::Grayscale, json!({"mode": "grayscale"})),
                    tile("Sepia", Look::Sepia, json!({"mode": "sepia"})),
                    tile("Washout", Look::Washout, json!({"mode": "washout"})),
                ];
                gallery(ui, app, "picture.color", 4, 122.0, &tiles);
            },
        );
        menu_button(
            ui,
            app,
            crate::widgets::MenuButtonOptions::new(
                "icons",
                Some("Icon Color"),
                "Recolor a one-color picture, such as an icon",
                true,
                "picture.iconColor",
            ),
            |ui, app| {
                let theme = app.session.doc.settings.theme_colors.clone();
                crate::colors::menu(ui, app, &theme, Target::cmd("picture.iconColor"));
            },
        );
        menu_button(
            ui,
            app,
            crate::widgets::MenuButtonOptions::new("pic.transparency", Some("Transparency"), "Picture transparency", true, "picture.transparency"),
            |ui, app| {
                let values = [0.0_f32, 15.0, 30.0, 50.0, 65.0, 80.0, 95.0].map(|v| (v, format!("{v:.0}%")));
                gallery(ui, app, "picture.transparency", 4, 106.0, &transparency_tiles(&values));
                ui.separator();
                // An exact value, dragged with a live preview: absolute from the original
                // pixels, one undo step for the whole drag (same pattern as Size › W/H).
                // The current value isn't stored anywhere, so the slider reopens where it
                // was last left for this picture.
                let (media, off) = match warkah_engine::cmd::objects::selected(&app.session) {
                    Some((pos, warkah_doc::para::InlineObject::Image { media, .. })) => (media, pos.off),
                    _ => (String::new(), 0),
                };
                let key = egui::Id::unique(("picture_transparency", media, off));
                let mut v = ui.data(|d| d.get_temp::<f64>(key)).unwrap_or(0.0);
                let r = ui.add(egui::DragValue::new(&mut v).speed(1.0).range(0.0..=100.0).suffix("%"));
                if r.changed() {
                    ui.data_mut(|d| d.insert_temp(key, v));
                    if r.dragged() && !r.drag_started() {
                        app.session.join_next_undo();
                    }
                    let _ = app.run("picture.transparency", json!({"percent": v}));
                }
            },
        );
        stack(ui, |ui| {
            small(ui, app, "pic.change", Some("Change"), "Change Picture", crate::widgets::ButtonAction::new("ui.changePicture", json!({}), false));
            small(ui, app, "pic.reset", Some("Reset"), "Reset Picture", crate::widgets::ButtonAction::new("picture.reset", json!({}), false));
            small(
                ui,
                app,
                "pic.compress",
                Some("Compress"),
                "Compress Pictures",
                crate::widgets::ButtonAction::new("ui.dialog", json!({"name": "compressPictures"}), false),
            );
        });
    });
    group(ui, "Picture Styles", None, app, |ui, app| {
        menu_button(
            ui,
            app,
            crate::widgets::MenuButtonOptions::new("pic.styles", Some("Styles"), "Frames and effects", true, "picture.style"),
            |ui, app| {
                let tiles = [
                    tile("Simple Frame", Look::SimpleFrame, json!({"style": "simpleFrame"})),
                    tile("Thick Frame", Look::ThickFrame, json!({"style": "thickFrame"})),
                    tile("Rounded", Look::Rounded, json!({"style": "rounded"})),
                    tile("Soft Edge", Look::SoftEdge, json!({"style": "softEdge"})),
                    tile("Shadow", Look::Shadow, json!({"style": "shadow"})),
                ];
                gallery(ui, app, "picture.style", 3, 100.0, &tiles);
            },
        );
        menu_button(
            ui,
            app,
            crate::widgets::MenuButtonOptions::new("pic.border", Some("Border"), "Picture border", true, "picture.border"),
            |ui, app| {
                let tiles =
                    [("Thin", 2, 1.0), ("Medium", 4, 2.0), ("Thick", 8, 4.0)].map(|(l, w, drawn)| tile(l, Look::Border(drawn), json!({"width": w})));
                gallery(ui, app, "picture.border", 3, 100.0, &tiles);
            },
        );
    });
    alt_text_group(ui, app);
    group(ui, "Arrange", None, app, |ui, app| {
        big(ui, app, "position", "Position", "arrange.position", json!({}), false);
        wrap_menu(ui, app);
        stack(ui, |ui| {
            rotate_menu(ui, app, Some("Rotate"));
            align_menu(ui, app, Some("Align"));
            group_menu(ui, app, Some("Group"));
        });
    });
    // The launcher opens the Size dialog: scale, Lock aspect ratio, the original size (#2573).
    group(ui, "Size", Some("picture.size"), app, |ui, app| {
        let (media, off, w0, h0, alt0) = match warkah_engine::cmd::objects::selected(&app.session) {
            Some((pos, warkah_doc::para::InlineObject::Image { media, w, h, alt, .. })) => (media, pos.off, w, h, alt),
            _ => (String::new(), 0, 0.0, 0.0, String::new()),
        };
        // `picture.size` locks the aspect ratio unless told otherwise, so one dimension suffices.
        // Three rows in two columns of name and box, so the boxes stand under one another:
        // Width and Height, Crop and Rotation, and the alternative text across both. (What is
        // cropped off each side, in percent, is on the Size dialog's Crop page.)
        const FIRST: (f32, f32) = (40.0, 76.0);
        const SECOND: (f32, f32) = (56.0, 76.0);
        const GAP: f32 = 12.0;
        stack(ui, |ui| {
            crate::widgets::row(ui, |ui| {
                for (label, key, pt, cols) in [("Width:", "width", w0, FIRST), ("Height:", "height", h0, SECOND)] {
                    let hint = tl!("Type a size in any unit, such as 5 cm or 300 px. The other side follows, so the picture keeps its proportions.");
                    if let Some(v) = size_field(ui, app, label, pt, egui::Id::unique(("picture_size_field", key)), hint, Some(cols)) {
                        let _ = app.run("picture.size", json!({key: v}));
                    }
                    if key == "width" {
                        ui.add_space(GAP);
                    }
                }
            });
            ui.add_space(3.0);
            crate::widgets::row(ui, |ui| {
                let cropping = crate::crop::active(app).is_some();
                let first = FIRST.0 + FIRST.1 + ui.spacing().item_spacing.x;
                let height = ui.spacing().interact_size.y;
                ui.allocate_ui_with_layout(egui::vec2(first, height), crate::rtl::row_layout(ui, egui::Align::Center), |ui| {
                    ui.set_min_width(first);
                    small(ui, app, "crop", Some("Crop"), "Crop", crate::widgets::ButtonAction::new("ui.crop", json!({}), cropping));
                });
                ui.add_space(GAP);
                rotation_field(ui, app, Some(SECOND));
            });
            ui.add_space(3.0);
            crate::widgets::row(ui, |ui| {
                let name = super::common::field_label(ui, tl!("Alt:"), Some(FIRST.0));
                // Frame-local buffers lose keystrokes; keep the draft in egui temp memory keyed
                // by picture (same pattern as the comment editor in panes.rs).
                let key = egui::Id::unique(("picture_alt", media.clone(), off));
                let mut alt = ui.data(|d| d.get_temp::<String>(key)).unwrap_or_else(|| alt0.clone());
                let wide = FIRST.1 + GAP + SECOND.0 + SECOND.1 + 3.0 * ui.spacing().item_spacing.x;
                let height = ui.spacing().interact_size.y;
                let r = ui.add_sized(egui::vec2(wide, height), egui::TextEdit::singleline(&mut alt).hint_text(tl!("Alt text"))).labelled_by(name.id);
                if r.changed() {
                    ui.data_mut(|d| d.insert_temp(key, alt.clone()));
                }
                if r.lost_focus() {
                    ui.data_mut(|d| d.remove::<String>(key));
                    // The click that took focus may have selected another picture; never commit
                    // one picture's draft onto another.
                    if alt != alt0 && app.selected_picture_media().as_deref() == Some(media.as_str()) {
                        let _ = app.run("picture.altText", json!({"text": alt}));
                    }
                }
            });
        });
    });
}
