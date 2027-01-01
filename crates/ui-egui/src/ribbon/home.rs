use super::common::{gallery_heading, mi, mi_icon, mi_text, stack, submenu_icon};
use super::underline::underline_menu;
use super::{Remember, Stroke, Target, Tokens, Ui, Value, WordApp, big, group, json, menu_button, small, split, vec2};

/// The Format Painter button. A click arms it for one use (blue border only); a double-click keeps
/// it on across several uses (full checked look), like Word. Esc or another click turns it off.
fn format_painter_button(ui: &mut Ui, app: &mut WordApp) {
    let sticky = app.session.painter.as_ref().is_some_and(|p| p.sticky);
    let armed = app.session.painter.is_some();
    let resp =
        small(ui, app, "painter", Some("Format"), "Format Painter", crate::widgets::ButtonAction::new("edit.formatPainter", json!({}), sticky));
    if resp.double_clicked() {
        painter_double_click(app);
    } else if armed && !sticky {
        let t = Tokens::get(ui.ctx());
        ui.painter().rect_stroke(resp.rect, egui::CornerRadius::same(4), Stroke::new(1.0, t.accent.linear_multiply(0.5)), egui::StrokeKind::Inside);
    }
}

/// A double-click fires `clicked()` twice, so by now the painter has been armed and disarmed again.
/// Arm it once more, this time sticky.
pub(super) fn painter_double_click(app: &mut WordApp) {
    if app.session.painter.is_some() {
        let _ = app.run("edit.formatPainter", json!({}));
    }
    let _ = app.run("edit.formatPainter", json!({"sticky": true}));
}

pub(super) fn home(app: &mut WordApp, ui: &mut Ui) {
    let st = app.session.run("format.state", &json!({})).unwrap_or_default();
    let flag = |k: &str| st.get(k).and_then(Value::as_bool).unwrap_or(false);
    group(ui, "Clipboard", Some("edit.clipboardPane"), app, |ui, app| {
        menu_button(ui, app, crate::widgets::MenuButtonOptions::new("paste", Some("Paste"), "Paste (⌘V)", true, "edit.paste"), |ui, app| {
            mi_icon(ui, app, "mi.paste", "Paste", "edit.paste", json!({}));
            mi_icon(ui, app, "mi.paste.text", "Keep Text Only", "edit.pasteText", json!({}));
            mi_icon(ui, app, "mi.paste.merge", "Merge Formatting", "edit.pasteMerge", json!({}));
            mi_icon(ui, app, "mi.paste.special", "Paste Special…", "edit.pasteSpecial", json!({}));
        });
        stack(ui, |ui| {
            small(ui, app, "cut", Some("Cut"), "Cut", crate::widgets::ButtonAction::new("edit.cut", json!({}), false));
            small(ui, app, "copy", Some("Copy"), "Copy", crate::widgets::ButtonAction::new("edit.copy", json!({}), false));
            format_painter_button(ui, app);
        });
    });
    group(ui, "Font", Some("format.fontDialog"), app, |ui, app| {
        stack(ui, |ui| {
            crate::widgets::row(ui, |ui| {
                let font = st.get("font").and_then(Value::as_str).unwrap_or("").to_string();
                let warning = app.font_box_warning(&font);
                let font = app.previews.font_shown(&font);
                let fams = app.previews.families();
                let recent: Vec<String> = app.ui.recent_fonts.iter().map(|f| app.previews.font_shown(f)).collect();
                let prev = app.previews.font_preview_fn();
                let _ = crate::widgets::take_hover(ui.ctx());
                let picked = crate::widgets::font_combo_with_recent_hint(
                    ui,
                    crate::widgets::FontComboOptions {
                        id: "font",
                        width: 150.0,
                        current: &font,
                        items: &fams,
                        recent: &recent,
                        preview: Some(&*prev),
                        tip: tl!("Font"),
                        shown_as: warning.as_deref(),
                    },
                );
                // The family the pointer is over in the list is shown on the page (as the bar
                // over a selection does); it is applied when picked.
                if picked.is_none()
                    && let Some(f) = crate::widgets::take_hover(ui.ctx())
                    && f != crate::widgets::ADD_FONT
                    && f != crate::widgets::LOAD_SYSTEM_FONTS
                {
                    let name = app.previews.font_stored(&f);
                    crate::mini_toolbar::live_preview(app, "format.font", json!({"name": name}));
                }
                if let Some(f) = picked {
                    let _ = if f == crate::widgets::ADD_FONT {
                        app.run("font.add", json!({}))
                    } else if f == crate::widgets::LOAD_SYSTEM_FONTS {
                        app.run("font.loadSystem", json!({}))
                    } else {
                        let f = app.previews.font_stored(&f);
                        app.run("format.font", json!({"name": f}))
                    };
                }
                let size = st
                    .get("size")
                    .and_then(Value::as_f64)
                    .map(|s| if s.fract() == 0.0 { format!("{s:.0}") } else { format!("{s}") })
                    .unwrap_or_default();
                let sizes: Vec<String> =
                    warkah_engine::cmd::format::SIZES.iter().map(|s| if s.fract() == 0.0 { format!("{s:.0}") } else { s.to_string() }).collect();
                let _ = crate::widgets::take_hover(ui.ctx());
                let picked = crate::widgets::combo_hint(ui, "size", 52.0, &size, &sizes, None, tl!("Font Size"));
                if picked.is_none()
                    && let Some(x) = crate::widgets::take_hover(ui.ctx()).and_then(|v| v.trim().parse::<f64>().ok())
                {
                    crate::mini_toolbar::live_preview(app, "format.size", json!({"size": x}));
                }
                if let Some(v) = picked
                    && let Ok(x) = v.trim().parse::<f64>()
                {
                    let _ = app.run("format.size", json!({"size": x}));
                }
                ui.add_space(3.0);
                small(ui, app, "grow", None, "Increase Font Size", crate::widgets::ButtonAction::new("format.growFont", json!({}), false));
                small(ui, app, "shrink", None, "Decrease Font Size", crate::widgets::ButtonAction::new("format.shrinkFont", json!({}), false));
                menu_button(ui, app, crate::widgets::MenuButtonOptions::new("case", None, "Change Case", false, "format.changeCase"), |ui, app| {
                    mi_icon(ui, app, "mi.case.sentence", "Sentence case.", "format.changeCase", json!({"mode": "sentence"}));
                    mi_icon(ui, app, "mi.case.lower", "lowercase", "format.changeCase", json!({"mode": "lower"}));
                    mi_icon(ui, app, "mi.case.upper", "UPPERCASE", "format.changeCase", json!({"mode": "upper"}));
                    mi_icon(ui, app, "mi.case.title", "Capitalize Each Word", "format.changeCase", json!({"mode": "title"}));
                    mi_icon(ui, app, "mi.case.toggle", "tOGGLE cASE", "format.changeCase", json!({"mode": "toggle"}));
                });
                small(ui, app, "clear", None, "Clear All Formatting", crate::widgets::ButtonAction::new("format.clear", json!({}), false));
                small(ui, app, "phonetic", None, "Phonetic Guide", crate::widgets::ButtonAction::new("format.phonetic", json!({}), false));
            });
            ui.add_space(3.0);
            crate::widgets::row(ui, |ui| {
                small(ui, app, "bold", None, "Bold", crate::widgets::ButtonAction::new("format.bold", json!({}), flag("bold")));
                small(ui, app, "italic", None, "Italic", crate::widgets::ButtonAction::new("format.italic", json!({}), flag("italic")));
                split(
                    ui,
                    app,
                    "underline",
                    "Underline",
                    crate::widgets::ButtonAction::new("format.underline", json!({}), flag("underline")),
                    None,
                    underline_menu,
                );
                small(ui, app, "strike", None, "Strikethrough", crate::widgets::ButtonAction::new("format.strikethrough", json!({}), flag("strike")));
                small(ui, app, "subscript", None, "Subscript", crate::widgets::ButtonAction::new("format.subscript", json!({}), flag("subscript")));
                small(
                    ui,
                    app,
                    "superscript",
                    None,
                    "Superscript",
                    crate::widgets::ButtonAction::new("format.superscript", json!({}), flag("superscript")),
                );
                small(ui, app, "charborder", None, "Character Border", crate::widgets::ButtonAction::new("format.border", json!({}), flag("border")));
                small(ui, app, "enclose", None, "Enclose Characters", crate::widgets::ButtonAction::new("format.enclose", json!({}), false));
                ui.add_space(4.0);
                menu_button(ui, app, crate::widgets::MenuButtonOptions::new("effects", None, "Text Effects and Typography", false, ""), |ui, app| {
                    let theme = app.session.doc.settings.theme_colors.clone();
                    crate::wordart_menus::style_gallery(ui, app, "format.textEffects");
                    ui.separator();
                    submenu_icon(ui, "mi.fx.fill", "Text Fill", |ui| crate::wordart_menus::fill_menu(ui, app, &theme));
                    let outline = crate::wordart_menus::current_outline(app);
                    submenu_icon(ui, "mi.fx.outline", "Text Outline", |ui| crate::wordart_menus::outline_menu(ui, app, &theme, outline));
                    crate::wordart_menus::effects_menu(ui, app, &theme, false);
                    ui.separator();
                    mi_icon(ui, app, "mi.fx.hollow", "Outline", "format.outline", json!({}));
                    mi_icon(ui, app, "mi.fx.hardShadow", "Shadow", "format.shadow", json!({}));
                    mi_icon(ui, app, "mi.fx.smallCaps", "Small Caps", "format.smallCaps", json!({}));
                    mi_icon(ui, app, "mi.fx.allCaps", "All Caps", "format.allCaps", json!({}));
                    mi_icon(ui, app, "mi.fx.doubleStrike", "Double Strikethrough", "format.doubleStrikethrough", json!({}));
                });
                let hl = app.canvas.last_highlight.clone();
                let (icon, sw, color) = crate::mini_toolbar::highlight_button_appearance(&hl);
                split(
                    ui,
                    app,
                    icon,
                    "Text Highlight Color",
                    crate::widgets::ButtonAction::new("format.highlight", json!({"color": color}), false),
                    sw,
                    |ui, app| {
                        let _ = crate::widgets::take_hover(ui.ctx());
                        crate::mini_toolbar::highlight_menu(ui, app);
                        if let Some(c) = crate::widgets::take_hover(ui.ctx()) {
                            crate::mini_toolbar::live_preview(app, "format.highlight", json!({"color": c}));
                        }
                    },
                );
                let fc = app.canvas.last_font_color.clone();
                let sw = warkah_doc::Rgb::parse(&fc).map(crate::theme::c32);
                split(
                    ui,
                    app,
                    "fontcolor",
                    "Font Color",
                    crate::widgets::ButtonAction::new("format.color", json!({"color": fc}), false),
                    sw,
                    |ui, app| {
                        let _ = crate::widgets::take_hover(ui.ctx());
                        mi_icon(ui, app, "mi.color.auto", "Automatic", "format.color", json!({"color": "auto"}));
                        let theme = app.session.doc.settings.theme_colors.clone();
                        crate::colors::menu(ui, app, &theme, Target::cmd("format.color").remember(Remember::FontColor));
                        if let Some(c) = crate::widgets::take_hover(ui.ctx()) {
                            crate::mini_toolbar::live_preview(app, "format.color", json!({"color": c}));
                        }
                    },
                );
            });
        });
    });
    group(ui, "Paragraph", Some("para.dialog"), app, |ui, app| {
        let rp = app.session.doc.para_at(&app.session.sel.focus).map(|_| warkah_engine::cmd::para::selection_para(&app.session));
        // The buttons show alignment as seen on the page (Align Right is a right-to-left paragraph's start).
        let align = rp.as_ref().map(|r| r.align.visual(r.bidi)).unwrap_or_default();
        let rtl = rp.as_ref().is_some_and(|r| r.bidi);
        let lists = warkah_engine::cmd::para::list_buttons(&app.session.doc, rp.as_ref().and_then(|r| r.numbering));
        stack(ui, |ui| {
            crate::widgets::row(ui, |ui| {
                split(ui, app, "bullets", "Bullets", crate::widgets::ButtonAction::new("para.bullets", json!({}), lists.bullets), None, |ui, app| {
                    bullet_library(ui, app);
                    ui.separator();
                    mi_icon(ui, app, "mi.bullet.none", "None", "para.bullets", json!({"off": true}));
                    mi_icon(ui, app, "mi.bullet.define", "Define New Bullet…", "ui.dialog", json!({"name": "defineBullet"}));
                });
                split(
                    ui,
                    app,
                    "numbering",
                    "Numbering",
                    crate::widgets::ButtonAction::new("para.numbering", json!({}), lists.numbering),
                    None,
                    |ui, app| {
                        for (l, k) in [
                            ("1. 2. 3.", "numbered"),
                            ("1) 2) 3)", "numberedParen"),
                            ("I. II. III.", "outline"),
                            ("A. B. C.", "upperLetter"),
                            ("a) b) c)", "lowerLetter"),
                            ("i. ii. iii.", "lowerRoman"),
                        ] {
                            mi(ui, app, l, "para.numbering", json!({"kind": k}));
                        }
                        ui.separator();
                        mi(ui, app, "Restart at 1", "para.restartNumbering", json!({}));
                        mi(ui, app, "None", "para.numbering", json!({"off": true}));
                    },
                );
                split(
                    ui,
                    app,
                    "multilevel",
                    "Multilevel List",
                    crate::widgets::ButtonAction::new("para.multilevel", json!({}), lists.multilevel),
                    None,
                    |ui, app| {
                        mi(ui, app, "1. 1.1. 1.1.1.", "para.multilevel", json!({"kind": "legal"}));
                        mi(ui, app, "I. A. 1. a.", "para.multilevel", json!({"kind": "outline"}));
                        ui.separator();
                        // Lists linked to the heading styles: the headings carry the numbers. Each item
                        // reads as its first three levels, number then (translated) style name.
                        for (numbers, k) in [
                            (["1", "1.1", "1.1.1"], "headings"),
                            (["Article I.", "Section 1.01", "(a)"], "article"),
                            (["I.", "A.", "1."], "outlineHeadings"),
                            (["Chapter 1", "", ""], "chapter"),
                        ] {
                            let text = numbers
                                .iter()
                                .zip(["Heading 1", "Heading 2", "Heading 3"])
                                .map(|(n, h)| if n.is_empty() { tl!(h).to_string() } else { format!("{} {}", tl!(n), tl!(h)) })
                                .collect::<Vec<_>>()
                                .join(" / ");
                            mi_text(ui, app, &text, "list.multilevelPreset", json!({"preset": k}));
                        }
                        ui.separator();
                        mi(ui, app, "Define New Multilevel List…", "list.define", json!({}));
                        ui.separator();
                        for lv in 0..5u64 {
                            mi(ui, app, &format!("Change to Level {}", lv + 1), "para.listLevel", json!({"level": lv}));
                        }
                    },
                );
                ui.add_space(4.0);
                small(ui, app, "outdent", None, "Decrease Indent", crate::widgets::ButtonAction::new("para.outdent", json!({}), false));
                small(ui, app, "indent", None, "Increase Indent", crate::widgets::ButtonAction::new("para.indent", json!({}), false));
                ui.add_space(4.0);
                small(ui, app, "sort", None, "Sort", crate::widgets::ButtonAction::new("para.sort", json!({}), false));
                let marks = app.session.view.marks;
                small(ui, app, "pilcrow", None, "Show/Hide ¶", crate::widgets::ButtonAction::new("view.marks", json!({}), marks));
            });
            ui.add_space(3.0);
            crate::widgets::row(ui, |ui| {
                use warkah_doc::Align as A;
                small(ui, app, "alignLeft", None, "Align Left", crate::widgets::ButtonAction::new("para.alignLeft", json!({}), align == A::Left));
                small(ui, app, "alignCenter", None, "Center", crate::widgets::ButtonAction::new("para.alignCenter", json!({}), align == A::Center));
                small(ui, app, "alignRight", None, "Align Right", crate::widgets::ButtonAction::new("para.alignRight", json!({}), align == A::Right));
                small(ui, app, "justify", None, "Justify", crate::widgets::ButtonAction::new("para.justify", json!({}), align == A::Justify));
                ui.add_space(4.0);
                small(ui, app, "textLtr", None, "Left-to-Right Text Direction", crate::widgets::ButtonAction::new("para.ltr", json!({}), !rtl));
                small(ui, app, "textRtl", None, "Right-to-Left Text Direction", crate::widgets::ButtonAction::new("para.rtl", json!({}), rtl));
                ui.add_space(4.0);
                menu_button(
                    ui,
                    app,
                    crate::widgets::MenuButtonOptions::new("lineSpacing", None, "Line and Paragraph Spacing", false, "para.lineSpacing"),
                    |ui, app| {
                        for (i, v) in [1.0, 1.15, 1.5, 2.0, 2.5, 3.0].into_iter().enumerate() {
                            mi_icon(ui, app, &format!("mi.spacing.{i}"), &format!("{v}"), "para.lineSpacing", json!({"value": v}));
                        }
                        ui.separator();
                        mi_icon(ui, app, "mi.spacing.before", "Add Space Before Paragraph", "para.addSpaceBefore", json!({}));
                        mi_icon(ui, app, "mi.spacing.after", "Remove Space After Paragraph", "para.removeSpaceAfter", json!({}));
                        mi_icon(ui, app, "mi.spacing.options", "Line Spacing Options…", "para.dialog", json!({}));
                    },
                );
                let sw = warkah_doc::Rgb::parse(&app.canvas.last_shading).map(crate::theme::c32);
                split(
                    ui,
                    app,
                    "shadingNoBar",
                    "Shading",
                    crate::widgets::ButtonAction::new("para.shading", json!({"color": app.canvas.last_shading.clone()}), false),
                    sw,
                    |ui, app| {
                        mi_icon(ui, app, "mi.color.none", "No Color", "para.shading", json!({"color": null}));
                        let theme = app.session.doc.settings.theme_colors.clone();
                        crate::colors::menu(ui, app, &theme, Target::cmd("para.shading").remember(Remember::Shading));
                    },
                );
                split(
                    ui,
                    app,
                    "borders",
                    "Borders",
                    crate::widgets::ButtonAction::new("para.borders", json!({"kind": "bottom"}), false),
                    None,
                    |ui, app| {
                        for (l, k) in [
                            ("Bottom Border", "bottom"),
                            ("Top Border", "top"),
                            ("Left Border", "left"),
                            ("Right Border", "right"),
                            ("No Border", "none"),
                            ("All Borders", "all"),
                            ("Outside Borders", "outside"),
                            ("Inside Borders", "inside"),
                        ] {
                            mi_icon(ui, app, &format!("mi.border.{k}"), l, "para.borders", json!({"kind": k}));
                        }
                        ui.separator();
                        mi_icon(ui, app, "mi.hline", "Horizontal Line", "insert.horizontalLine", json!({}));
                        mi_icon(ui, app, "mi.shading", "Borders and Shading…", "para.borders", json!({}));
                    },
                );
            });
        });
    });
    // Advanced paragraph tools (#5043): conversions and cleanup over the selection, or the
    // whole document with Ctrl+A first (the commands take `scope: "all"` for that as well).
    group(ui, "Paragraph Tools", None, app, |ui, app| {
        menu_button(ui, app, crate::widgets::MenuButtonOptions::new("pilcrow", Some("Paragraph\nTools"), "Paragraph Tools", true, ""), |ui, app| {
            mi_icon(ui, app, "mi.pt.split", "Split Lines into Paragraphs", "para.convertBreaks", json!({}));
            mi_icon(ui, app, "mi.pt.blankBetween", "Add Blank Paragraphs Between", "para.blankBetween", json!({}));
            mi_icon(ui, app, "mi.pt.separate", "Separate Paragraphs", "para.separateParagraphs", json!({}));
            ui.separator();
            mi_icon(ui, app, "mi.pt.removeBlank", "Delete Blank Paragraphs", "para.removeBlank", json!({}));
            mi_icon(ui, app, "mi.pt.trimLeading", "Remove Leading Spaces", "para.trimLeadingSpaces", json!({}));
            mi_icon(ui, app, "mi.pt.extraSpaces", "Remove Extra Spaces", "para.removeExtraSpaces", json!({}));
            ui.separator();
            mi_icon(ui, app, "mi.pt.spacesToIndent", "Indent Leading Spaces", "para.spacesToIndent", json!({}));
            mi_icon(ui, app, "mi.pt.indentToSpaces", "Indents to Leading Spaces", "para.indentToSpaces", json!({}));
            mi_icon(ui, app, "mi.pt.join", "Join Lines", "para.removeLineBreaks", json!({}));
            ui.separator();
            // The whole document, not just the selection.
            for (icon, l, id) in [
                ("mi.pt.removeBlank.all", "Delete Blank Paragraphs in the Whole Document", "para.removeBlank"),
                ("mi.pt.trimLeading.all", "Remove Leading Spaces in the Whole Document", "para.trimLeadingSpaces"),
                ("mi.pt.extraSpaces.all", "Remove Extra Spaces in the Whole Document", "para.removeExtraSpaces"),
            ] {
                mi_icon(ui, app, icon, l, id, json!({"scope": "all"}));
            }
        });
    });
    group(ui, "Styles", Some("styles.pane"), app, |ui, app| {
        crate::previews::style_gallery(app, ui, &st);
    });
    group(ui, "Editing", None, app, |ui, app| {
        stack(ui, |ui| {
            menu_button(ui, app, crate::widgets::MenuButtonOptions::new("find", Some("Find"), "Find", false, "edit.find"), |ui, app| {
                // As in Word: Find searches in the Navigation pane; Advanced Find is the dialog (#712).
                mi_icon(ui, app, "mi.find", "Find", "edit.find", json!({}));
                mi_icon(ui, app, "mi.find.advanced", "Advanced Find…", "edit.advancedFind", json!({}));
                mi_icon(ui, app, "mi.goto", "Go To…", "ui.dialog", json!({"name": "goto"}));
            });
            small(ui, app, "replace", Some("Replace"), "Replace", crate::widgets::ButtonAction::new("ui.dialog", json!({"name": "replace"}), false));
            menu_button(ui, app, crate::widgets::MenuButtonOptions::new("select", Some("Select"), "Select", false, "select.all"), |ui, app| {
                mi_icon(ui, app, "mi.select.all", "Select All", "select.all", json!({}));
                mi_icon(ui, app, "mi.select.paragraph", "Select Paragraph", "select.paragraph", json!({}));
                mi_icon(ui, app, "mi.select.sentence", "Select Sentence", "select.sentence", json!({}));
                ui.separator();
                // A box dragged on the page selects the pictures and shapes inside it.
                mi_icon(ui, app, "mi.select.objects", "Select Objects", "ui.selectObjects", json!({}));
            });
        });
    });
    group(ui, "Voice", None, app, |ui, app| {
        big(ui, app, "dictate", "Dictate", "tools.dictate", json!({}), false);
    });
    group(ui, "Editor", None, app, |ui, app| {
        big(ui, app, "editor", "Editor", "review.spelling", json!({}), false);
    });
}

/// The Bullet Library (the owner's design): every bullet of [`warkah_doc::numbering::BULLET_LIBRARY`]
/// as a tile, seven a row, each drawn as a shape. The tile of the bullet the paragraph has is on.
fn bullet_library(ui: &mut Ui, app: &mut WordApp) {
    const PER_ROW: usize = 7;
    const TILE: f32 = 30.0;
    let t = Tokens::get(ui.ctx());
    let width = PER_ROW as f32 * TILE + (PER_ROW - 1) as f32 * 4.0;
    ui.set_min_width(width);
    gallery_heading(ui, tl!("Bullet Library"), width);
    // The bullet in force where the caret is, if its paragraph is bulleted.
    let now = app
        .session
        .doc
        .para_at(&app.session.sel.focus)
        .and_then(|p| p.props.numbering)
        .and_then(|n| app.session.doc.numbering.level(n.num, n.level))
        .filter(|l| l.format == warkah_doc::section::NumFormat::Bullet)
        .and_then(|l| l.text.chars().next());
    let mut picked = None;
    for row in warkah_doc::numbering::BULLET_LIBRARY.chunks(PER_ROW) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for bullet in row {
                let (r, resp) = ui.allocate_exact_size(vec2(TILE, TILE), egui::Sense::click());
                let on = now == Some(*bullet);
                let fill = if on {
                    t.checked
                } else if resp.hovered() {
                    t.hover
                } else {
                    t.input
                };
                ui.painter().rect(r, 4.0, fill, Stroke::new(1.0, if on { t.accent } else { t.border }), egui::StrokeKind::Inside);
                crate::icons::paint(
                    ui.painter(),
                    egui::Rect::from_center_size(r.center(), vec2(20.0, 20.0)),
                    &format!("bullet.{bullet}"),
                    t.text,
                    t.accent,
                );
                // The tile is named by its bullet: a name in words would be one more thing to translate.
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, bullet.to_string()));
                if resp.clicked() {
                    picked = Some(*bullet);
                }
            }
        });
    }
    if let Some(bullet) = picked {
        let _ = app.run("para.bullets", json!({"kind": bullet.to_string()}));
        ui.close();
    }
}
