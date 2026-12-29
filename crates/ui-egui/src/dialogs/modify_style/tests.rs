//! Modify Style tests.

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use warkah_doc::props::{TabAlign, TabLeader, TabStop};
use warkah_doc::section::NumFormat;
use warkah_engine::Session;

use super::pages::own_tabs;
use super::{StyleForm, StylePage};
use crate::WordApp;
use crate::dialogs::{Dialog, show};

fn app_with(text: &str, style: &str) -> WordApp {
    let mut app = WordApp::new(Session::new(warkah_doc::Document::new()), crate::Services::default());
    let _ = app.run("document.setText", json!({"text": text}));
    let _ = app.run("para.style", json!({"style": style}));
    app
}

fn style(app: &WordApp, id: &str) -> warkah_doc::Style {
    app.session.doc.styles.get(id).cloned().unwrap()
}

/// The dialog drawn in a 1440×900 window, after the fonts are installed.
fn harness(app: WordApp) -> egui_kittest::Harness<'static, WordApp> {
    let mut fonts = false;
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
        move |ui, app: &mut WordApp| {
            let ctx = ui.ctx().clone();
            if fonts {
                show(app, &ctx);
            } else {
                crate::theme::install_fonts_for(&ctx, false);
                fonts = true;
            }
        },
        app,
    );
    h.run_steps(3);
    h
}

fn form(h: &egui_kittest::Harness<'_, WordApp>) -> StyleForm {
    match &h.state().dialog {
        Some(Dialog::ModifyStyle { form, .. }) => (**form).clone(),
        d => panic!("Modify Style isn't open: {d:?}"),
    }
}

fn key(key: egui::Key) -> egui::Event {
    egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }
}

/// Nothing changed: OK sends nothing. Each change sends that property alone, and a property
/// the style stops setting is cleared, so the base style's shows again.
#[test]
fn ok_sends_only_what_changed() {
    let app = app_with("Pendahuluan", "Heading 1");
    let mut f = StyleForm::read(&app, "Heading1").unwrap();
    assert_eq!(f.params(), None, "nothing changed");
    f.chr.italic = Some(true);
    f.para.keep_next = None;
    f.quick = !f.quick;
    let p = f.params().unwrap();
    assert_eq!(p["style"], "Heading1");
    assert_eq!(p["chr"], json!({"italic": true}), "only the edited property");
    assert_eq!(p["clear"], json!({"para": ["keepNext"]}), "the one the style stops setting");
    assert!(p.get("para").is_none() && p.get("name").is_none() && p.get("numbering").is_none(), "{p}");
    assert_eq!(p["quick"], json!(!style(&app, "Heading1").quick));
    // A changed property that the engine overlays part by part is cleared and set again.
    let mut f = StyleForm::read(&app, "Heading1").unwrap();
    f.chr.size = Some(30.0);
    let p = f.params().unwrap();
    assert_eq!(p["chr"], json!({"size": 30.0}));
    assert_eq!(p["clear"], json!({"chr": ["size"]}));
}

/// The dialog opens on Styles with the style's name; the side menu moves between pages; Bold
/// Italic on Fonts and OK change the style in one undo step, and leave what wasn't touched.
#[test]
fn pages_and_ok_change_the_style() {
    let app = app_with("Pendahuluan", "Heading 1");
    let size = style(&app, "Heading1").chr.size;
    let mut app = app;
    app.dialog = Dialog::modify_style(&app, "Heading1");
    let mut h = harness(app);
    assert_eq!(form(&h).page, StylePage::Styles);
    assert!(h.query_by_label("Heading 1, Paragraph style").is_some(), "the side menu names the style");
    for (_, label, _) in super::PAGES {
        assert!(h.query_by_role_and_label(Role::Tab, label).is_some(), "{label} in the side menu");
    }
    h.get_by_role_and_label(Role::Tab, "Fonts").click();
    h.run_steps(2);
    assert_eq!(form(&h).page, StylePage::Fonts);
    h.get_by_label("Bold Italic").click();
    h.run_steps(2);
    h.event(key(egui::Key::Enter));
    h.run_steps(2);
    assert!(h.state().dialog.is_none(), "Enter pressed OK");
    let st = style(h.state(), "Heading1");
    assert_eq!((st.chr.bold, st.chr.italic), (Some(true), Some(true)));
    assert_eq!(st.chr.size, size, "the size wasn't touched");
    let _ = h.state_mut().run("edit.undo", json!({}));
    assert_eq!(style(h.state(), "Heading1").chr.italic, None, "one undo step");
}

/// Escape cancels: the style stays as it was.
#[test]
fn cancel_changes_nothing() {
    let mut app = app_with("Pendahuluan", "Heading 1");
    let before = style(&app, "Heading1");
    app.dialog = Dialog::modify_style(&app, "Heading1");
    let mut h = harness(app);
    h.get_by_role_and_label(Role::Tab, "Fonts").click();
    h.run_steps(2);
    h.get_by_label("Bold Italic").click();
    h.run_steps(2);
    h.event(key(egui::Key::Escape));
    h.run_steps(2);
    assert!(h.state().dialog.is_none());
    assert_eq!(style(h.state(), "Heading1"), before);
}

/// Numbering: a library tile gives the style a list of its own; the heading is numbered I, II
/// by its style, and OK is one undo step.
#[test]
fn numbering_gives_the_style_roman_numbers() {
    let mut app = app_with("Pendahuluan\nIsi\nData proyek", "Heading 1");
    let _ = app.run("select.range", json!({"anchor": {"block": 2, "off": 0}, "focus": {"block": 2, "off": 0}}));
    let _ = app.run("para.style", json!({"style": "Heading 1"}));
    let _ = app.run("ui.dialog", json!({"name": "modifyStyle"}));
    match &mut app.dialog {
        Some(Dialog::ModifyStyle { form, .. }) => {
            assert_eq!(form.id, "Heading1", "ui.dialog opens it on the caret paragraph's style");
            form.page = StylePage::Numbering;
        }
        d => panic!("{d:?}"),
    }
    let mut h = harness(app);
    h.get_by_label("I II III").click();
    h.run_steps(2);
    let f = form(&h);
    assert!(f.numbering_changed);
    assert_eq!(f.numbering.as_ref().and_then(|l| l.first()).map(|l| (l.format, l.text.clone())), Some((NumFormat::UpperRoman, "%1".into())));
    h.event(key(egui::Key::Enter));
    h.run_steps(2);
    let app = h.state();
    let n = style(app, "Heading1").para.numbering.unwrap();
    assert_eq!(app.session.doc.numbering.level(n.num, 0).map(|l| l.format), Some(NumFormat::UpperRoman));
    let labels: Vec<String> = [0usize, 2]
        .iter()
        .map(|i| {
            let p = app.session.doc.body.get(*i).and_then(|b| b.as_para()).unwrap();
            app.session.doc.styles.resolve_para(&p.props).numbering.map(|x| x.num).unwrap_or(0).to_string()
        })
        .collect();
    assert_eq!(labels, [n.num.to_string(), n.num.to_string()], "both headings take the style's list");
}

/// A character style has no paragraph pages.
#[test]
fn a_character_style_shows_its_own_pages() {
    let mut app = app_with("Sample", "Normal");
    app.dialog = Dialog::modify_style(&app, "Strong");
    let h = harness(app);
    for (page, label, _) in super::PAGES {
        let shown = h.query_by_role_and_label(Role::Tab, label).is_some();
        assert_eq!(shown, matches!(page, StylePage::Styles | StylePage::Fonts | StylePage::Effects), "{label}");
    }
}

/// The style's own tab stops: what differs from the base style, and clearing stops for the
/// base style's stops it no longer shows.
#[test]
fn own_tabs_keep_what_differs_from_the_base_style() {
    let stop = |pos: f32, align| TabStop { pos, align, leader: TabLeader::None };
    let base = [stop(72.0, TabAlign::Left), stop(144.0, TabAlign::Left)];
    assert_eq!(own_tabs(&base, &base), None, "the same stops: nothing of its own");
    let shown = [stop(72.0, TabAlign::Left), stop(216.0, TabAlign::Right)];
    assert_eq!(own_tabs(&shown, &base), Some(vec![stop(144.0, TabAlign::Clear), stop(216.0, TabAlign::Right)]));
    let moved = [stop(72.0, TabAlign::Center), stop(144.0, TabAlign::Left)];
    assert_eq!(own_tabs(&moved, &base), Some(vec![stop(72.0, TabAlign::Center)]), "a changed alignment is its own");
}

/// Every page draws in a window as small as the dialog allows, and in a large one; set
/// `WARKAH_MODIFY_STYLE_SHOTS` to a folder to save a picture of each.
#[test]
fn every_page_draws() {
    for size in [egui::vec2(1440.0, 900.0), egui::vec2(800.0, 560.0)] {
        for (page, label, _) in super::PAGES {
            let mut app = app_with("Pendahuluan", "Heading 1");
            app.dialog = Dialog::modify_style(&app, "Heading1");
            if let Some(Dialog::ModifyStyle { form, .. }) = &mut app.dialog {
                form.page = page;
                if page == StylePage::Frame {
                    form.para.frame = Some(warkah_doc::props::TextFrame {
                        w: Some(110.0),
                        wrap: "around".into(),
                        h_anchor: "text".into(),
                        v_anchor: "text".into(),
                        h_space: 9.0,
                        ..Default::default()
                    });
                }
            }
            let mut fonts = false;
            let mut h = egui_kittest::Harness::builder().with_size(size).build_ui_state(
                move |ui, app: &mut WordApp| {
                    let ctx = ui.ctx().clone();
                    if fonts {
                        show(app, &ctx);
                    } else {
                        crate::theme::install_fonts_for(&ctx, false);
                        crate::theme::apply(&ctx, crate::theme::Appearance::Light);
                        fonts = true;
                    }
                },
                app,
            );
            h.run_steps(6);
            assert!(h.state().dialog.is_some(), "{label} stays open");
            if let Some(dir) = std::env::var_os("WARKAH_MODIFY_STYLE_SHOTS") {
                let name = format!("{}-{}x{}.png", label.replace(' ', "-"), size.x, size.y);
                h.render().unwrap().save(std::path::Path::new(&dir).join(name)).unwrap();
            }
        }
    }
}

/// While the document is protected (tracked changes only, here) Modify…, Update to Match
/// Selection, and the Styles pane's, Manage Styles' and the Organizer's Delete, Rename and Copy
/// are greyed out: OK closed the dialog and lost what was set in it, the refusal only on the
/// status line.
#[test]
fn style_buttons_are_off_while_the_document_is_protected() {
    for protected in [false, true] {
        let mut app = app_with("Pendahuluan", "Heading 1");
        if protected {
            let _ = app.run("review.restrict", json!({"mode": "trackedChanges"}));
        }
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(400.0, 200.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                super::style_button(ui, app, "styles.modify", "Modify…");
                super::style_button(ui, app, "styles.updateToMatch", "Update to Match Selection");
                for (cmd, label) in [("styles.delete", "Delete"), ("styles.rename", "Rename…"), ("styles.copyFrom", "Copy")] {
                    super::style_button_if(ui, app, cmd, egui::Button::new(label), true);
                }
            },
            app,
        );
        h.run_steps(2);
        for label in ["Modify…", "Update to Match Selection", "Delete", "Rename…", "Copy"] {
            assert_eq!(h.get_by_label(label).accesskit_node().is_disabled(), protected, "{label}, protected: {protected}");
        }
    }
}

/// Automatically update: the Styles page's check box sends `autoUpdate`, and the style then
/// takes formatting given to its paragraphs. Normal can't update automatically.
#[test]
fn automatically_update_is_sent_and_normal_cant_have_it() {
    let mut app = app_with("Pendahuluan", "Heading 1");
    let mut f = StyleForm::read(&app, "Heading1").unwrap();
    f.auto_update = true;
    let p = f.params().unwrap();
    assert_eq!(p["autoUpdate"], json!(true));
    assert!(app.run("styles.modify", p).is_ok());
    assert!(style(&app, "Heading1").auto_update);
    let _ = app.run("para.alignCenter", json!({}));
    assert_eq!(style(&app, "Heading1").para.align, Some(warkah_doc::props::Align::Center), "the style took the formatting");
    // The check box is greyed out for Normal.
    let mut app = app_with("Isi", "Normal");
    app.dialog = Dialog::modify_style(&app, "Normal");
    let h = harness(app);
    let node = h.get_by_label("Automatically update");
    assert!(node.accesskit_node().is_disabled(), "Normal doesn't update automatically");
}

/// The bottom bar's Units box picks centimetres, millimetres or inches for the dialog's
/// lengths (File › Options › Advanced › Measurement units): the Paragraph page's indents are
/// then shown and typed in that unit. Set `WARKAH_MODIFY_STYLE_SHOTS` to a folder to save a
/// picture.
#[test]
fn the_units_box_shows_lengths_in_centimetres() {
    let mut app = app_with("Pendahuluan", "Heading 1");
    let _ = app.run("file.options", json!({"units": "inches"}));
    let _ = app.run("styles.modify", json!({"style": "Heading1", "para": {"indentLeft": 36.0}}));
    app.dialog = Dialog::modify_style(&app, "Heading1");
    if let Some(Dialog::ModifyStyle { form, .. }) = &mut app.dialog {
        form.page = StylePage::Paragraph;
    }
    let mut h = harness(app);
    h.run_steps(2);
    let left = |h: &egui_kittest::Harness<'_, WordApp>| h.get_by_label("Left:").accesskit_node().value().map(|v| v.to_string());
    assert_eq!(left(&h).as_deref(), Some("0.50\""), "half an inch, in inches");
    h.get_by_label("Units:").click();
    h.run_steps(2);
    h.get_by_label("Centimeters").click();
    h.run_steps(3);
    assert_eq!(h.state().session.units(), warkah_geom::Unit::Centimeters);
    assert_eq!(left(&h).as_deref(), Some("1.27 cm"), "the indent is shown in centimetres");
    if let Some(dir) = std::env::var_os("WARKAH_MODIFY_STYLE_SHOTS") {
        h.render().unwrap().save(std::path::Path::new(&dir).join("units-cm.png")).unwrap();
    }
}

/// The Fonts page is the Font dialog's Font page (§143): its lists show the style's font, style
/// and size (the size scrolled into sight, 20 being past the list's end), and picking in them
/// sets the style's, +Body as the theme's font and not the family it is now.
#[test]
fn the_fonts_page_is_the_font_dialogs() {
    use egui_kittest::kittest::By;
    let mut app = app_with("Pendahuluan", "Heading 1");
    app.dialog = Dialog::modify_style(&app, "Heading1");
    if let Some(Dialog::ModifyStyle { form, .. }) = &mut app.dialog {
        form.page = StylePage::Fonts;
    }
    let mut h = harness(app);
    h.run_steps(3);
    let option = |h: &egui_kittest::Harness<'_, WordApp>, label: &str| h.get(By::new().role(Role::ListBoxOption).label(label)).rect();
    let field = h.get(By::new().role(Role::TextInput).label("Size")).rect();
    let twenty = option(&h, "20");
    assert!(twenty.top() > field.bottom() && twenty.bottom() < field.bottom() + 120.0, "20 is in sight: {twenty:?} under {field:?}");
    let fonts: Vec<String> =
        h.query_all(By::new().role(Role::TextInput).label("Font")).filter_map(|n| n.accesskit_node().value().map(|v| v.to_string())).collect();
    assert!(fonts.iter().any(|v| v == "+Headings"), "Heading 1 is +Headings: {fonts:?}");

    h.get(By::new().role(Role::ListBoxOption).label("Bold Italic")).click();
    h.run_steps(2);
    h.get(By::new().role(Role::ListBoxOption).label("+Body")).click();
    h.run_steps(2);
    let f = form(&h);
    assert_eq!((f.chr.bold, f.chr.italic), (Some(true), Some(true)));
    assert_eq!(f.chr.font_theme, Some(warkah_doc::props::ThemeFont::Minor), "+Body is the theme's font");
    // Below the page's fold: brought into sight first, as a scroll would.
    h.get(By::new().role(Role::CheckBox).label("Small caps")).scroll_to_me();
    h.run_steps(3);
    h.get(By::new().role(Role::CheckBox).label("Small caps")).click();
    h.run_steps(2);
    assert_eq!(form(&h).chr.small_caps, Some(true), "the effect tiles set the style's");
}
