//! The Formula pane (View › Show › Formula Pane): the document's formula blocks and the variables
//! they define. It opens while the caret is in a formula block and closes when the caret leaves;
//! View › Show › Formula Pane keeps it open. Closing it while it opened by itself hides it until
//! the caret leaves the block.
//!
//! Its Author tab ([`crate::formula_author`]) is where such a document is made. Its Inputs tab is where a document made to be filled in (a problem sheet, a calculation
//! report) gets its numbers: the variables its author marked, each with what it allows, and the
//! checks that say whether the numbers make sense together.

use egui::{RichText, Ui};
use serde_json::json;
use warkah_doc::Pos;
use warkah_doc::math::Notation;
use warkah_engine::cmd::equation::formula::{FormulaOverview, FormulaVariable, OverviewLine};
use warkah_engine::cmd::equation::inputs::{FormulaInput, InputSpec};

use crate::WordApp;
use crate::i18n::fmt;
use crate::theme::{Tokens, regular, semibold};

/// The pane's tabs.
const TABS: [(&str, &str); 5] =
    [("blocks", "Blocks"), ("variables", "Variables"), ("inputs", "Inputs"), ("author", "Author"), ("settings", "Settings")];
/// The Inputs, Author and Settings tabs' places among [`TABS`].
const INPUTS_TAB: usize = 2;
const AUTHOR_TAB: usize = 3;
const SETTINGS_TAB: usize = 4;

fn tab_id() -> egui::Id {
    egui::Id::unique("formula_pane_tab")
}

/// The first line of the formula block the caret is in, if it is in one.
fn block_start(app: &WordApp) -> Option<Pos> {
    app.session.formula_block().into_iter().next()
}

/// Whether the pane shows: kept open, or opened by the block the caret is in and not closed for it.
/// A block the agent is writing in does not open it (`agent::working_here`).
pub(crate) fn shown(app: &WordApp) -> bool {
    app.session.view.formula_pane
        || (!crate::agent::working_here(app) && block_start(app).is_some_and(|b| app.canvas.formula_pane_closed_for.as_ref() != Some(&b)))
}

/// Forgets the block the pane was closed for once the caret has left it, so the next block opens
/// the pane again. Called every frame.
pub(crate) fn track(app: &mut WordApp) {
    if app.canvas.formula_pane_closed_for.is_some() && block_start(app) != app.canvas.formula_pane_closed_for {
        app.canvas.formula_pane_closed_for = None;
    }
}

/// The pane's ✕: no longer kept open, and hidden until the caret leaves the block it is in.
pub(crate) fn close(app: &mut WordApp) {
    let _ = app.run("view.formulaPane", json!({"value": false}));
    app.canvas.formula_pane_closed_for = block_start(app);
}

/// The Settings tab: how the document's formulas write their results (`formula.settings`). A
/// formula can write its own way (the picker's Result tab).
fn settings(app: &mut WordApp, ui: &mut Ui) {
    let f = app.session.formula_settings();
    let mut change: Option<serde_json::Value> = None;
    egui::Grid::new("formula_settings").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
        ui.label(tl!("Decimals"));
        let mut digits = f.digits;
        if ui
            .add(egui::DragValue::new(&mut digits).range(0..=15))
            .on_hover_text(tl!("Most digits after the decimal separator; trailing zeros are dropped"))
            .changed()
        {
            change = Some(json!({"digits": digits}));
        }
        ui.end_row();
        ui.label(tl!("Large numbers"));
        let name = |n: Notation| match n {
            Notation::Auto => tl!("Automatic"),
            Notation::Scientific => tl!("Scientific"),
            Notation::Engineering => tl!("Engineering"),
        };
        craft_ui::ComboBox::from_id_salt("formula_notation").selected_text(name(f.notation)).show_ui(ui, |ui| {
            for (n, key) in [(Notation::Auto, "auto"), (Notation::Scientific, "scientific"), (Notation::Engineering, "engineering")] {
                if ui.selectable_label(f.notation == n, name(n)).clicked() && f.notation != n {
                    change = Some(json!({"notation": key}));
                }
            }
        });
        ui.end_row();
        ui.label(tl!("Thousands"));
        let mut t = f.thousands;
        if ui.checkbox(&mut t, tl!("Group thousands")).changed() {
            change = Some(json!({"thousands": t}));
        }
        ui.end_row();
        // Which separator the formulas are written with now. Formulas follow the region; this is
        // for a document written with the other one before documents said which.
        ui.label(tl!("Written with"));
        let written = f.decimal;
        let name = |d: Option<char>| match d {
            Some(',') => tl!("Decimal comma (2,5)"),
            Some(_) => tl!("Decimal point (2.5)"),
            None => tl!("The region's"),
        };
        craft_ui::ComboBox::from_id_salt("formula_decimal").selected_text(name(written)).show_ui(ui, |ui| {
            for (d, key) in [(',', "comma"), ('.', "point")] {
                if ui.selectable_label(written == Some(d), name(Some(d))).clicked() && written != Some(d) {
                    change = Some(json!({"decimal": key}));
                }
            }
        });
        ui.end_row();
    });
    ui.add_space(8.0);
    ui.label(
        RichText::new(tl!("For every formula in this document. One formula can write its result its own way from the Result tab beside it. Numbers are shown in your region's decimal separator; \"Written with\" is for a document that was written with the other one and no longer calculates.")).weak(),
    );
    if let Some(change) = change {
        let _ = app.run("formula.settings", change);
    }
}

/// The block's heading: its number and the page it starts on.
fn block_label(app: &mut WordApp, n: usize, first: &OverviewLine) -> String {
    let layout = app.session.layout();
    let page = layout.page_of(&first.at).and_then(|i| layout.pages.get(i)).map(|p| p.number.to_string());
    match page {
        Some(page) => fmt(tl!("Block {n} · p. {page}"), &[("n", &(n + 1).to_string()), ("page", &page)]),
        None => fmt(tl!("Block {n}"), &[("n", &(n + 1).to_string())]),
    }
}

pub fn body(app: &mut WordApp, ui: &mut Ui) {
    // A document made to be filled in opens on its inputs, unless the caret is in a formula.
    let first = || if block_start(app).is_none() && !app.session.formula_inputs().is_empty() { INPUTS_TAB } else { 0 };
    let mut tab = ui.data(|d| d.get_temp::<usize>(tab_id())).unwrap_or_else(first).min(TABS.len() - 1);
    ui.horizontal(|ui| {
        for (i, (_, label)) in TABS.iter().enumerate() {
            if ui.selectable_label(tab == i, tl!(label)).clicked() {
                tab = i;
                // Only a tab the person picked is remembered: until then the pane follows the caret.
                ui.data_mut(|d| d.insert_temp(tab_id(), tab));
            }
        }
    });
    ui.separator();
    if tab == SETTINGS_TAB {
        settings(app, ui);
        return;
    }
    if tab == AUTHOR_TAB {
        let overview = app.session.formula_overview();
        crate::formula_author::author(app, ui, &overview);
        return;
    }
    if tab == INPUTS_TAB {
        inputs(app, ui);
        return;
    }
    let overview = app.session.formula_overview();
    if overview.blocks.is_empty() {
        ui.label(RichText::new(tl!("This document has no formulas yet. Insert › Formula adds one.")).weak());
        return;
    }
    let mut goto: Option<usize> = None;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.set_width(ui.available_width());
        if tab == 0 {
            blocks(app, ui, &overview, &mut goto);
        } else {
            variables(app, ui, &overview, &mut goto);
        }
    });
    if let Some(line) = goto {
        let _ = app.run("formula.goto", json!({"line": line}));
        app.canvas.want_focus = true;
    }
}

/// What an input allows, in a line: `0 to 100 · whole number · step 5`. Empty when anything goes.
fn allowed(app: &WordApp, spec: &InputSpec) -> String {
    let n = |v: f64| app.session.formula_input_text(v);
    let mut parts = Vec::new();
    match (spec.min, spec.max) {
        (Some(min), Some(max)) => parts.push(fmt(tl!("{min} to {max}"), &[("min", &n(min)), ("max", &n(max))])),
        (Some(min), None) => parts.push(fmt(tl!("{min} or more"), &[("min", &n(min))])),
        (None, Some(max)) => parts.push(fmt(tl!("{max} or less"), &[("max", &n(max))])),
        (None, None) => {}
    }
    if spec.integer {
        parts.push(tl!("whole number").to_string());
    }
    if let Some(step) = spec.step {
        parts.push(fmt(tl!("step {step}"), &[("step", &n(step))]));
    }
    parts.join(" · ")
}

/// Gives the input `name` what was typed for it. `Err` says why not, for showing under the box.
fn commit_input(app: &mut WordApp, name: &str, typed: &str) -> Result<(), String> {
    let value = app.session.formula_input_number(typed).ok_or_else(|| tl!("Not a number").to_string())?;
    app.run("formula.setInput", json!({"name": name, "value": value})).map(|_| ()).map_err(|e| e.to_string())
}

fn input_text_id(name: &str) -> egui::Id {
    egui::Id::unique(("formula_input_text", name))
}

fn input_error_id(name: &str) -> egui::Id {
    egui::Id::unique(("formula_input_error", name))
}

/// One input: its label, a box for its number with its unit, what it allows, and what is wrong.
/// A number typed is taken when the box loses the keyboard (Enter, Tab, a click elsewhere).
fn input_row(app: &mut WordApp, ui: &mut Ui, input: &FormulaInput, commit: &mut Option<(String, String)>) {
    let t = Tokens::get(ui.ctx());
    let label = if input.spec.label.is_empty() { input.name.clone() } else { input.spec.label.clone() };
    let named = ui
        .horizontal(|ui| {
            let named = ui.label(RichText::new(&label).font(semibold(12.5)).color(t.text)).id;
            if label != input.name {
                ui.label(RichText::new(&input.name).font(regular(12.0)).italics().color(t.text_dim));
            }
            named
        })
        .inner;
    let (text_id, error_id) = (input_text_id(&input.name), input_error_id(&input.name));
    let shown = input.value.map(|v| app.session.formula_input_text(v)).unwrap_or_default();
    let mut text = ui.data(|d| d.get_temp::<String>(text_id)).unwrap_or_else(|| shown.clone());
    // A variable a formula works out, or none defines, has nothing to type into.
    let fillable = input.line.is_some() && input.value.is_some() && input.issue.as_deref().is_none_or(|i| i.starts_with("must be"));
    ui.horizontal(|ui| {
        let r = ui.add_enabled(fillable, egui::TextEdit::singleline(&mut text).desired_width(96.0)).labelled_by(named);
        if r.changed() {
            ui.data_mut(|d| {
                d.insert_temp(text_id, text.clone());
                d.remove::<String>(error_id);
            });
        }
        if r.lost_focus() {
            if text.trim() != shown {
                *commit = Some((input.name.clone(), text.clone()));
            }
            ui.data_mut(|d| d.remove::<String>(text_id));
        } else if !r.has_focus() {
            ui.data_mut(|d| d.remove::<String>(text_id));
        }
        if !input.unit.is_empty() {
            ui.label(RichText::new(&input.unit).font(regular(12.5)).color(t.text));
        }
    });
    let allowed = allowed(app, &input.spec);
    if !allowed.is_empty() {
        ui.label(RichText::new(allowed).font(regular(11.5)).color(t.text_dim));
    }
    let refused = ui.data(|d| d.get_temp::<String>(error_id));
    for problem in refused.iter().chain(input.issue.iter()) {
        ui.label(RichText::new(problem).font(regular(11.5)).color(t.orange));
    }
}

/// The Inputs tab: the document's inputs to fill in, then its checks that do not hold.
fn inputs(app: &mut WordApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let list = app.session.formula_inputs();
    let checks = app.session.formula_checks();
    if list.is_empty() && checks.is_empty() {
        ui.label(RichText::new(tl!("This document has no inputs. An input is a formula variable its author marked to be filled in here.")).weak());
        return;
    }
    let mut commit: Option<(String, String)> = None;
    let mut make: Option<usize> = None;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.set_width(ui.available_width());
        for input in &list {
            input_row(app, ui, input, &mut commit);
            ui.add_space(6.0);
        }
        if !checks.is_empty() {
            ui.separator();
            let failing: Vec<_> = checks.iter().filter(|c| c.holds == Some(false)).collect();
            let unknown = checks.iter().filter(|c| c.holds.is_none()).count();
            for c in &failing {
                let text = if c.spec.message.is_empty() {
                    fmt(tl!("Does not hold: {check}"), &[("check", &c.spec.in_words())])
                } else {
                    c.spec.message.clone()
                };
                ui.label(RichText::new(text).font(regular(12.0)).color(t.orange));
            }
            if unknown > 0 {
                ui.label(
                    RichText::new(crate::i18n::tn(unknown as u64, "{n} check has no value to check", "{n} checks have no value to check"))
                        .font(regular(11.5))
                        .color(t.text_dim),
                );
            }
            if failing.is_empty() && unknown == 0 {
                ui.label(RichText::new(tl!("These numbers pass every check.")).font(regular(12.0)).color(t.text_dim));
            }
        }
        if !list.is_empty() {
            ui.separator();
            packets_row(ui, &mut make);
        }
    });
    if let Some((name, typed)) = commit {
        let outcome = commit_input(app, &name, &typed);
        ui.data_mut(|d| match outcome {
            Ok(()) => d.remove::<String>(input_error_id(&name)),
            Err(why) => {
                d.insert_temp(input_error_id(&name), why);
            }
        });
    }
    if let Some(count) = make {
        // The packets open as a new document: this window's document changes with the command.
        let outcome = make_packets(app, count, crate::clock::now_ms() as u64);
        ui.data_mut(|d| match outcome {
            Ok(()) => d.remove::<String>(packets_error_id()),
            Err(why) => {
                d.insert_temp(packets_error_id(), why);
            }
        });
    }
}

fn packets_count_id() -> egui::Id {
    egui::Id::unique("formula_packets_count")
}

fn packets_error_id() -> egui::Id {
    egui::Id::unique("formula_packets_error")
}

/// Makes `count` packets of the sheet (`formula.packets`): the same questions with other
/// numbers, and one answer key, as a new document.
fn make_packets(app: &mut WordApp, count: usize, seed: u64) -> Result<(), String> {
    app.run("formula.packets", json!({"count": count, "seed": seed})).map(|_| ()).map_err(|e| e.to_string())
}

/// Question packets: how many, and the button that makes them.
fn packets_row(ui: &mut Ui, make: &mut Option<usize>) {
    let t = Tokens::get(ui.ctx());
    ui.label(RichText::new(tl!("Question packets")).font(semibold(12.0)).color(t.text));
    ui.label(
        RichText::new(tl!("The same questions with other numbers the inputs allow, and one answer key, as a new document."))
            .font(regular(11.5))
            .color(t.text_dim),
    );
    let mut count = ui.data(|d| d.get_temp::<usize>(packets_count_id())).unwrap_or(3);
    ui.horizontal(|ui| {
        let most = warkah_engine::cmd::equation::packets::MAX_PACKETS;
        ui.add(egui::DragValue::new(&mut count).range(2..=most)).on_hover_text(tl!("How many packets"));
        if ui.button(tl!("Make packets")).clicked() {
            *make = Some(count);
        }
    });
    ui.data_mut(|d| d.insert_temp(packets_count_id(), count));
    if let Some(why) = ui.data(|d| d.get_temp::<String>(packets_error_id())) {
        ui.label(RichText::new(why).font(regular(12.0)).color(t.orange));
    }
}

fn blocks(app: &mut WordApp, ui: &mut Ui, o: &FormulaOverview, goto: &mut Option<usize>) {
    let t = Tokens::get(ui.ctx());
    let current = block_start(app);
    for (n, block) in o.blocks.iter().enumerate() {
        let Some(first) = block.first() else { continue };
        let label = block_label(app, n, first);
        let here = current.as_ref() == Some(&first.at);
        let frame = egui::Frame::new()
            .fill(if here { t.selection } else { egui::Color32::TRANSPARENT })
            .corner_radius(4)
            .inner_margin(egui::Margin::symmetric(6, 4));
        let shown = frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(label).font(semibold(12.0)).color(t.text));
            for line in block {
                let (color, tip) = match &line.issue {
                    Some(i) => (if i.warning { t.orange } else { t.red }, Some(i.message.clone())),
                    None => (t.text, None),
                };
                let font = regular(12.5);
                let text = drawable(&line.text, |c| ui.fonts_mut(|f| f.has_glyph(&font, c)));
                let r = ui.add(egui::Label::new(RichText::new(text).font(font).color(color)).sense(egui::Sense::click()).truncate());
                let r = match tip {
                    Some(tip) => r.on_hover_text(tip),
                    None => r,
                };
                if r.clicked() {
                    *goto = Some(line.line);
                }
            }
        });
        let r = ui.interact(shown.response.rect, egui::Id::unique(("formula_pane_block", n)), egui::Sense::click());
        if r.clicked() && goto.is_none() {
            *goto = Some(first.line);
        }
        ui.add_space(4.0);
    }
}

/// A number and its unit (`2.5 kN/m`); the number alone without one.
fn with_unit(number: String, unit: &str) -> String {
    if unit.is_empty() { number } else { format!("{number} {unit}") }
}

/// `text` with each character the interface font can't draw shown as `?` (a formula may hold
/// math symbols the interface font lacks; a missing glyph would draw a box).
fn drawable(text: &str, mut has: impl FnMut(char) -> bool) -> String {
    text.chars().map(|c| if c.is_whitespace() || has(c) { c } else { '?' }).collect()
}

/// What to say under a variable: where it is defined, how often it is read, and what may be wrong.
fn notes(app: &mut WordApp, v: &FormulaVariable) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    let several = v.definitions.len() > 1;
    for d in &v.definitions {
        let mut text = fmt(if d.solved { tl!("Solved in block {n}") } else { tl!("Defined in block {n}") }, &[("n", &(d.block + 1).to_string())]);
        if several {
            let value = d.value.map_or_else(|| tl!("error").to_string(), |x| with_unit(app.session.formula_number(x), &d.unit));
            text = format!("{text}: {value}");
        }
        out.push((text, false));
    }
    if v.uses == 0 {
        out.push((tl!("Not used").to_string(), true));
    } else {
        out.push((crate::i18n::tn(v.uses as u64, "Used in {n} line", "Used in {n} lines"), false));
    }
    if v.used_before_defined {
        out.push((tl!("Used above its definition").to_string(), true));
    }
    let values: Vec<(Option<f64>, &str)> = v.definitions.iter().map(|d| (d.value, d.unit.as_str())).collect();
    if values.windows(2).any(|w| w[0] != w[1]) {
        out.push((tl!("Defined again with another value").to_string(), true));
    }
    out
}

fn variables(app: &mut WordApp, ui: &mut Ui, o: &FormulaOverview, goto: &mut Option<usize>) {
    let t = Tokens::get(ui.ctx());
    let qid = egui::Id::unique("formula_pane_search");
    let mut q = ui.data(|d| d.get_temp::<String>(qid)).unwrap_or_default();
    if ui.add(egui::TextEdit::singleline(&mut q).hint_text(tl!("Search variables")).desired_width(f32::INFINITY)).changed() {
        ui.data_mut(|d| d.insert_temp(qid, q.clone()));
    }
    ui.add_space(4.0);
    let needle = q.trim().to_lowercase();
    let can_insert = app.session.math.is_none();
    let mut insert: Option<String> = None;
    let mut any = false;
    for v in o.variables.iter().filter(|v| needle.is_empty() || v.name.to_lowercase().contains(&needle)) {
        any = true;
        let value = v
            .definitions
            .last()
            .and_then(|d| d.value.map(|x| with_unit(app.session.formula_number(x), &d.unit)))
            .unwrap_or_else(|| tl!("error").to_string());
        let notes = notes(app, v);
        let frame = egui::Frame::new().inner_margin(egui::Margin::symmetric(6, 3));
        let shown = frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(&v.name).font(semibold(13.0)).italics().color(t.text));
                ui.label(RichText::new(format!("= {value}")).font(regular(12.5)).color(t.text));
            });
            for (note, flag) in notes {
                ui.label(RichText::new(note).font(regular(11.5)).color(if flag { t.orange } else { t.text_dim }));
            }
        });
        let r = ui.interact(shown.response.rect, egui::Id::unique(("formula_pane_var", v.name.as_str())), egui::Sense::click());
        if r.hovered() {
            ui.painter().rect_stroke(shown.response.rect, 4.0, egui::Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
        }
        if r.on_hover_text(tl!("Go to its definition")).clicked()
            && let Some(d) = v.definitions.first()
        {
            *goto = Some(d.line);
        }
        // Its value in the sentence at the caret, following the formulas from then on.
        let label = tl!("Insert value in text");
        let button = ui.add_enabled(can_insert, egui::Button::new(RichText::new(label).font(regular(11.5))).small());
        button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, can_insert, format!("{label}: {}", v.name)));
        if button.on_hover_text(tl!("Puts this variable's value at the caret. It changes when the formula does.")).clicked() {
            insert = Some(v.name.clone());
        }
        ui.separator();
    }
    if !any {
        ui.label(RichText::new(tl!("No variables")).weak());
    }
    if let Some(name) = insert {
        let _ = app.run("formula.insertValue", json!({"name": name}));
        app.canvas.want_focus = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panes::Pane;

    fn app() -> WordApp {
        WordApp::new(warkah_engine::Session::new(warkah_doc::Document::new()), crate::Services::default())
    }

    fn formula_open(app: &WordApp) -> bool {
        crate::panes::open(app).contains(&Pane::Formula)
    }

    #[test]
    fn the_pane_opens_in_a_block_and_closes_out_of_it() {
        let mut a = app();
        assert!(!formula_open(&a), "a document without formulas has no Formula pane");
        a.run("insert.formula", json!({})).unwrap();
        assert!(formula_open(&a));
        a.run("equation.type", json!({"text": "x:=1"})).unwrap();
        a.run("equation.enter", json!({})).unwrap();
        a.run("equation.enter", json!({})).unwrap();
        track(&mut a);
        assert!(!formula_open(&a), "out of the block");
    }

    #[test]
    fn closing_hides_it_until_the_caret_leaves_the_block() {
        let mut a = app();
        a.run("insert.formula", json!({})).unwrap();
        a.run("equation.type", json!({"text": "x:=1"})).unwrap();
        close(&mut a);
        track(&mut a);
        assert!(!formula_open(&a), "closed for this block");
        a.run("equation.enter", json!({})).unwrap();
        a.run("equation.enter", json!({})).unwrap();
        track(&mut a);
        a.run("formula.goto", json!({"line": 0})).unwrap();
        track(&mut a);
        assert!(formula_open(&a), "back in a block after leaving it");
    }

    #[test]
    fn characters_the_interface_font_lacks_are_not_drawn() {
        assert_eq!(drawable("∫ x dx = 2", |c| c != '∫'), "? x dx = 2");
    }

    /// The Variables tab puts a variable's value in the text at the caret, and not while the
    /// caret is in a formula.
    #[test]
    fn a_variables_value_goes_into_the_text_from_the_pane() {
        use egui_kittest::kittest::Queryable;
        let mut a = app();
        a.run("insert.formula", json!({})).unwrap();
        a.run("equation.type", json!({"text": "k:=3"})).unwrap();
        a.run("equation.enter", json!({})).unwrap();
        a.run("equation.enter", json!({})).unwrap();
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(320.0, 400.0))
            .with_context_setup(|ctx| ctx.set_fonts(crate::theme::font_definitions(false, false)))
            .build_ui_state(
                |ui, app: &mut WordApp| {
                    ui.data_mut(|d| d.insert_temp(tab_id(), 1_usize));
                    body(app, ui);
                },
                a,
            );
        h.run_steps(2);
        h.get_by_label("Insert value in text: k").click();
        h.run_steps(2);
        let fields = |app: &WordApp| {
            let paras = app.session.doc.paras_with_objects(warkah_doc::StoryRef::Body);
            let objects = paras.iter().flat_map(|(_, p)| p.objects.iter());
            objects
                .filter_map(|o| if let warkah_doc::InlineObject::Field { result, .. } = o { Some(result.clone()) } else { None })
                .collect::<Vec<_>>()
        };
        assert_eq!(fields(h.state()), ["3"]);
        h.state_mut().run("formula.goto", json!({"line": 0})).unwrap();
        h.run_steps(2);
        h.get_by_label("Insert value in text: k").click();
        h.run_steps(2);
        assert_eq!(fields(h.state()), ["3"], "off while the caret is in a formula");
    }

    /// The Inputs tab lists what the author marked, with what each allows, takes a number, says
    /// why it refuses one, and names the check that does not hold.
    #[test]
    fn the_inputs_tab_fills_in_the_documents_numbers() {
        use egui_kittest::kittest::Queryable;
        let mut a = app();
        a.run("insert.formula", json!({})).unwrap();
        for line in ["b:=30", "d:=40", "N:=b·4-(d-b)·2"] {
            a.run("equation.type", json!({"text": line})).unwrap();
            a.run("equation.enter", json!({})).unwrap();
        }
        a.run("equation.enter", json!({})).unwrap();
        a.run("formula.input", json!({"name": "b", "label": "Answered right", "min": 0, "max": 100, "integer": true})).unwrap();
        a.run("formula.input", json!({"name": "d", "step": 5})).unwrap();
        a.run("formula.checks", json!({"checks": [{"left": "b", "op": "<=", "right": "d", "message": "More right answers than answers"}]})).unwrap();
        assert_eq!(allowed(&a, &a.session.formula_input_spec("b").unwrap()), "0 to 100 · whole number");
        assert_eq!(commit_input(&mut a, "b", "35"), Ok(()));
        assert_eq!(a.session.formula_inputs()[0].value, Some(35.0));
        assert!(commit_input(&mut a, "b", "35.5").unwrap_err().contains("whole number"));
        assert_eq!(commit_input(&mut a, "b", "many"), Err("Not a number".to_string()));
        assert_eq!(commit_input(&mut a, "d", "20"), Ok(()));
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(320.0, 420.0))
            .with_context_setup(|ctx| ctx.set_fonts(crate::theme::font_definitions(false, false)))
            .build_ui_state(
                |ui, app: &mut WordApp| {
                    ui.data_mut(|d| d.insert_temp(tab_id(), INPUTS_TAB));
                    body(app, ui);
                },
                a,
            );
        h.run_steps(2);
        for text in ["Answered right", "0 to 100 · whole number", "step 5", "More right answers than answers"] {
            assert!(h.query_by_label(text).is_some(), "{text}");
        }
        assert!(h.query_by_label("These numbers pass every check.").is_none());
        h.state_mut().run("formula.setInput", json!({"name": "d", "value": 40})).unwrap();
        h.run_steps(2);
        assert!(h.query_by_label("These numbers pass every check.").is_some());
        assert!(h.query_by_label("Make packets").is_some());
    }

    /// Make packets opens the packets as a new document, and says why when it can't: this
    /// sheet's answers are not on a page of their own.
    #[test]
    fn make_packets_opens_them_or_says_why_not() {
        let mut a = app();
        a.run("text.insert", json!({"text": "How much is it?"})).unwrap();
        a.run("text.newParagraph", json!({})).unwrap();
        let formulas = |a: &mut WordApp| {
            a.run("insert.formula", json!({})).unwrap();
            for line in ["b:=3", "N:=b·4"] {
                a.run("equation.type", json!({"text": line})).unwrap();
                a.run("equation.enter", json!({})).unwrap();
            }
            a.run("equation.enter", json!({})).unwrap();
            a.run("formula.input", json!({"name": "b", "min": 1, "max": 9, "integer": true})).unwrap();
            a.run("formula.answers", json!({"answers": ["N"]})).unwrap();
        };
        formulas(&mut a);
        assert!(make_packets(&mut a, 2, 1).unwrap_err().contains("page of their own"));
        let mut a = app();
        a.run("text.insert", json!({"text": "How much is it?"})).unwrap();
        a.run("text.pageBreak", json!({})).unwrap();
        a.run("text.newParagraph", json!({})).unwrap();
        formulas(&mut a);
        let sheet = a.session.document_id();
        assert_eq!(make_packets(&mut a, 2, 1), Ok(()));
        assert_ne!(a.session.document_id(), sheet);
        let text = a.session.doc.plain_text(warkah_doc::StoryRef::Body);
        assert!(text.contains("Packet A") && text.contains("Packet B") && text.contains("Answer key"), "{text}");
    }

    #[test]
    fn view_formula_pane_keeps_it_open() {
        let mut a = app();
        a.run("view.formulaPane", json!({"value": true})).unwrap();
        assert!(formula_open(&a), "kept open with no formula");
        close(&mut a);
        assert!(!a.session.view.formula_pane && !formula_open(&a));
    }
}
