use super::common::{mi_icon, mi_icon_check, submenu_icon};
use super::{Ui, WordApp, json, menu_button};

/// Word's text wrapping styles in menu order: label, model value, `arrange.wrap` parameter.
pub(crate) const WRAP_STYLES: [(&str, warkah_doc::para::Wrap, &str); 7] = {
    use warkah_doc::para::Wrap;
    [
        ("In Line with Text", Wrap::Inline, "inline"),
        ("Square", Wrap::Square, "square"),
        ("Tight", Wrap::Tight, "tight"),
        ("Through", Wrap::Through, "through"),
        ("Top and Bottom", Wrap::TopAndBottom, "topAndBottom"),
        ("Behind Text", Wrap::BehindText, "behindText"),
        ("In Front of Text", Wrap::InFrontOfText, "inFrontOfText"),
    ]
};

/// The Wrap Text menu for the selected picture, shape or text box: the seven styles (the
/// current one checked), then Move with Text / Fix Position on Page for a floating one. The
/// canvas context menu shows it; the ribbon's Wrap Text button can share it.
pub(crate) fn wrap_text_items(ui: &mut Ui, app: &mut WordApp) {
    use warkah_engine::cmd::objects::{moves_with_text, selected};
    let state = selected(&app.session).and_then(|(_, o)| o.frame().map(|(_, _, f)| (f.wrap, moves_with_text(f))));
    let wrap = state.map(|(w, _)| w);
    for (label, w, v) in WRAP_STYLES {
        mi_icon_check(ui, app, &format!("mi.wrap.{v}"), label, wrap == Some(w), "arrange.wrap", json!({"wrap": v}));
    }
    ui.separator();
    // An inline object is neither: it's part of the text.
    let with_text = state.filter(|(w, _)| *w != warkah_doc::para::Wrap::Inline).map(|(_, m)| m);
    mi_icon_check(ui, app, "mi.wrap.moveWithText", "Move with Text", with_text == Some(true), "arrange.moveWithText", json!({"value": true}));
    mi_icon_check(ui, app, "mi.wrap.fixPosition", "Fix Position on Page", with_text == Some(false), "arrange.moveWithText", json!({"value": false}));
}

/// Arrange › Rotate: turn 90° either way or flip (the angle and mirroring, not the pixels).
/// Arrange › Wrap Text: how the selected object sits in the text, and (Square, Tight, Through)
/// which of its sides text flows on.
pub(super) fn wrap_menu(ui: &mut Ui, app: &mut WordApp) {
    let (wrap, side) =
        warkah_engine::cmd::objects::selected(&app.session).and_then(|(_, o)| o.frame().map(|(_, _, f)| (f.wrap, f.wrap_text))).unwrap_or_default();
    menu_button(ui, app, crate::widgets::MenuButtonOptions::new("wrapText", Some("Wrap\nText"), "Wrap Text", true, "arrange.wrapText"), |ui, app| {
        use warkah_doc::para::{Wrap, WrapText};
        for (l, w, v) in [
            ("In Line with Text", Wrap::Inline, "inline"),
            ("Square", Wrap::Square, "square"),
            ("Tight", Wrap::Tight, "tight"),
            ("Through", Wrap::Through, "through"),
            ("Top and Bottom", Wrap::TopAndBottom, "topAndBottom"),
            ("Behind Text", Wrap::BehindText, "behindText"),
            ("In Front of Text", Wrap::InFrontOfText, "inFrontOfText"),
        ] {
            mi_icon_check(ui, app, &format!("mi.wrap.{v}"), l, wrap == w, "arrange.wrap", json!({"wrap": v}));
        }
        ui.separator();
        submenu_icon(ui, "mi.wrap.sides", "Wrap Text Sides", |ui| {
            crate::rtl::root(ui, |ui| {
                for (l, s, v) in [
                    ("Both Sides", WrapText::BothSides, "bothSides"),
                    ("Left Only", WrapText::Left, "left"),
                    ("Right Only", WrapText::Right, "right"),
                    ("Largest Only", WrapText::Largest, "largest"),
                ] {
                    mi_icon_check(ui, app, &format!("mi.wrapSide.{v}"), l, side == s, "arrange.wrapText", json!({"side": v}));
                }
            })
        });
    });
}

pub(super) fn rotate_menu(ui: &mut Ui, app: &mut WordApp, label: Option<&str>) {
    menu_button(ui, app, crate::widgets::MenuButtonOptions::new("rotate", label, "Rotate", false, "arrange.rotate"), |ui, app| {
        mi_icon(ui, app, "mi.rotate.right", "Rotate Right 90°", "arrange.rotate", json!({"direction": "right"}));
        mi_icon(ui, app, "mi.rotate.left", "Rotate Left 90°", "arrange.rotate", json!({"direction": "left"}));
        mi_icon(ui, app, "mi.rotate.flipVertical", "Flip Vertical", "arrange.rotate", json!({"direction": "flipVertical"}));
        mi_icon(ui, app, "mi.rotate.flipHorizontal", "Flip Horizontal", "arrange.rotate", json!({"direction": "flipHorizontal"}));
    });
}

/// Size › Rotation: the selected object's exact angle (a drag of the field is one undo step).
pub(super) fn rotation_field(ui: &mut Ui, app: &mut WordApp, cols: Option<(f32, f32)>) {
    let deg0 = warkah_engine::cmd::objects::selected(&app.session).and_then(|(_, o)| o.frame().map(|(_, _, f)| f.spin().deg)).unwrap_or(0.0);
    let name = super::common::field_label(ui, tl!("Rotation:"), cols.map(|c| c.0));
    let mut deg = deg0;
    let field = egui::DragValue::new(&mut deg).speed(1.0).range(-360.0..=360.0).max_decimals(1).suffix("°");
    let r = super::common::boxed(ui, field, cols.map(|c| c.1)).labelled_by(name.id);
    if r.changed() {
        if r.dragged() && !r.drag_started() {
            app.session.join_next_undo();
        }
        let _ = app.run("arrange.rotation", json!({"degrees": deg}));
    }
}

/// The command the Group menu button follows: Ungroup while a group is selected (Group is off
/// then, as one object has nothing to group), Group otherwise (#4229).
pub(super) fn group_menu_command(app: &WordApp) -> &'static str {
    if crate::widgets::enabled(app, "arrange.ungroup") { "arrange.ungroup" } else { "arrange.group" }
}

/// Arrange › Group: Group (Shift+click objects to select several) and Ungroup.
pub(super) fn group_menu(ui: &mut Ui, app: &mut WordApp, label: Option<&str>) {
    let id = group_menu_command(app);
    menu_button(ui, app, crate::widgets::MenuButtonOptions::new("group", label, "Group", false, id), |ui, app| {
        mi_icon(ui, app, "mi.group.group", "Group", "arrange.group", json!({}));
        mi_icon(ui, app, "mi.group.ungroup", "Ungroup", "arrange.ungroup", json!({}));
    });
}

/// Arrange › Align: horizontal position relative to the margin (#3242 — a plain button ran
/// `arrange.align` with no `value`, which always centers; a menu reaches Left and Right too).
pub(super) fn align_menu(ui: &mut Ui, app: &mut WordApp, label: Option<&str>) {
    menu_button(ui, app, crate::widgets::MenuButtonOptions::new("align", label, "Align", false, "arrange.align"), |ui, app| {
        mi_icon(ui, app, "mi.align.left", "Align Left", "arrange.align", json!({"value": "left"}));
        mi_icon(ui, app, "mi.align.center", "Align Center", "arrange.align", json!({"value": "center"}));
        mi_icon(ui, app, "mi.align.right", "Align Right", "arrange.align", json!({"value": "right"}));
        ui.separator();
        mi_icon(ui, app, "mi.align.top", "Align Top", "arrange.align", json!({"value": "top"}));
        mi_icon(ui, app, "mi.align.middle", "Align Middle", "arrange.align", json!({"value": "middle"}));
        mi_icon(ui, app, "mi.align.bottom", "Align Bottom", "arrange.align", json!({"value": "bottom"}));
        ui.separator();
        // Each one selected, to a side of the page or of the area inside its margins.
        for (label, to) in [("Align to Page", "page"), ("Align to Margin", "margin")] {
            submenu_icon(ui, &format!("mi.align.{to}"), label, |ui| {
                for (item, value) in [
                    ("Align Left", "left"),
                    ("Align Center", "center"),
                    ("Align Right", "right"),
                    ("Align Top", "top"),
                    ("Align Middle", "middle"),
                    ("Align Bottom", "bottom"),
                ] {
                    mi_icon(ui, app, &format!("mi.align.{value}"), item, "arrange.align", json!({"value": value, "to": to}));
                }
            });
        }
        ui.separator();
        // Three or more selected (Shift+click, or Select Objects): the gaps between them made equal.
        mi_icon(ui, app, "mi.distribute.horizontal", "Distribute Horizontally", "arrange.distribute", json!({"value": "horizontal"}));
        mi_icon(ui, app, "mi.distribute.vertical", "Distribute Vertically", "arrange.distribute", json!({"value": "vertical"}));
        ui.separator();
        mi_icon(ui, app, "mi.select.objects", "Select Objects", "ui.selectObjects", json!({}));
    });
}
