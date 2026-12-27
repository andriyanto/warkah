//! The Formula pane's Author tab: where a document is made into one to be filled in. Each
//! formula variable can be made an input (what the Inputs tab fills in, with what it allows) or
//! an answer (a row of the packets' key, with the wrong options of its question); the checks
//! between the numbers are listed, added and removed; and an answer's options and its letter
//! are put in the text at the caret.
//!
//! It only runs the commands a template's author could run by hand: `formula.input`,
//! `formula.answers`, `formula.checks`, `formula.insertChoices`, `formula.insertKey`.

use egui::{RichText, Ui};
use serde_json::{Value, json};
use warkah_engine::cmd::equation::formula::FormulaOverview;
use warkah_engine::cmd::equation::inputs::{CheckOp, InputSpec};

use crate::WordApp;
use crate::i18n::fmt;
use crate::theme::{Tokens, regular, semibold};

/// What a variable is in the sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    /// A variable like any other.
    Plain,
    /// A number to fill in.
    Input,
    /// What a question asks for.
    Answer,
}

pub(crate) fn role_of(app: &WordApp, name: &str) -> Role {
    if app.session.formula_input_spec(name).is_some() {
        Role::Input
    } else if app.session.formula_answers().iter().any(|a| a.name == name) {
        Role::Answer
    } else {
        Role::Plain
    }
}

/// The answers as `formula.answers` takes them, after `change` (the command replaces the list).
fn answers_with(app: &WordApp, change: impl FnOnce(&mut Vec<(String, String, Vec<String>)>)) -> Value {
    // A label that is only the answer's place is not kept: it follows the place.
    let mut list: Vec<(String, String, Vec<String>)> = app
        .session
        .formula_answers()
        .into_iter()
        .enumerate()
        .map(|(i, a)| (a.name, if a.label == (i + 1).to_string() { String::new() } else { a.label }, a.wrong))
        .collect();
    change(&mut list);
    let answers: Vec<Value> = list.into_iter().map(|(name, label, wrong)| json!({"name": name, "label": label, "wrong": wrong})).collect();
    json!({"answers": answers})
}

/// Makes the variable `name` an input, an answer, or neither. What it was is undone first.
pub(crate) fn set_role(app: &mut WordApp, name: &str, role: Role) -> Result<(), String> {
    let was = role_of(app, name);
    if was == role {
        return Ok(());
    }
    let run = |app: &mut WordApp, id: &str, v: Value| app.run(id, v).map(|_| ()).map_err(|e| e.to_string());
    match was {
        Role::Input => run(app, "formula.input", json!({"name": name, "remove": true}))?,
        Role::Answer => {
            let v = answers_with(app, |list| list.retain(|(n, _, _)| n != name));
            run(app, "formula.answers", v)?;
        }
        Role::Plain => {}
    }
    match role {
        Role::Input => run(app, "formula.input", json!({"name": name})),
        Role::Answer => {
            let v = answers_with(app, |list| list.push((name.to_string(), String::new(), Vec::new())));
            run(app, "formula.answers", v)
        }
        Role::Plain => Ok(()),
    }
}

/// One of an input's limits, as typed: a number in the region's writing, or nothing for none.
fn limit(app: &WordApp, typed: &str) -> Result<Value, String> {
    if typed.trim().is_empty() {
        return Ok(Value::Null);
    }
    app.session.formula_input_number(typed).map(|n| json!(n)).ok_or_else(|| tl!("Not a number").to_string())
}

/// Sets what the input `name` allows: `field` is `label`, `min`, `max`, `step` or `integer`.
pub(crate) fn set_input_field(app: &mut WordApp, name: &str, field: &str, typed: &str) -> Result<(), String> {
    let value = match field {
        "label" => json!(typed.trim()),
        "integer" => json!(typed == "true"),
        _ => limit(app, typed)?,
    };
    let mut v = json!({"name": name});
    if let Some(map) = v.as_object_mut() {
        map.insert(field.to_string(), value);
    }
    app.run("formula.input", v).map(|_| ()).map_err(|e| e.to_string())
}

/// The variables named in `typed`, parted by commas, semicolons or spaces.
fn names(typed: &str) -> Vec<String> {
    typed.split([',', ';', ' ']).map(str::trim).filter(|n| !n.is_empty()).map(str::to_string).collect()
}

/// Sets the answer `name`'s label (the question's number) and its wrong options.
pub(crate) fn set_answer(app: &mut WordApp, name: &str, label: &str, wrong: &str) -> Result<(), String> {
    let v = answers_with(app, |list| {
        if let Some(a) = list.iter_mut().find(|(n, _, _)| n == name) {
            a.1 = label.trim().to_string();
            a.2 = names(wrong);
        }
    });
    app.run("formula.answers", v).map(|_| ()).map_err(|e| e.to_string())
}

/// The checks as `formula.checks` takes them, after `change`.
fn checks_with(app: &WordApp, change: impl FnOnce(&mut Vec<Value>)) -> Value {
    let mut list: Vec<Value> = app
        .session
        .formula_checks()
        .into_iter()
        .map(|c| json!({"left": c.spec.left, "op": c.spec.op.text(), "right": c.spec.right, "message": c.spec.message}))
        .collect();
    change(&mut list);
    json!({"checks": list})
}

/// Adds a check: `left` compared with `right` (a variable or a number in the region's
/// writing), or `left` a whole number.
pub(crate) fn add_check(app: &mut WordApp, left: &str, op: CheckOp, right: &str, message: &str) -> Result<(), String> {
    let right = match op {
        CheckOp::Whole => String::new(),
        _ => app.session.formula_input_number(right).map(|n| n.to_string()).unwrap_or_else(|| right.trim().to_string()),
    };
    let check = json!({"left": left.trim(), "op": op.text(), "right": right, "message": message.trim()});
    let v = checks_with(app, |list| list.push(check));
    app.run("formula.checks", v).map(|_| ()).map_err(|e| e.to_string())
}

/// Removes the check at `index` (from 0).
pub(crate) fn remove_check(app: &mut WordApp, index: usize) -> Result<(), String> {
    let v = checks_with(app, |list| {
        if index < list.len() {
            list.remove(index);
        }
    });
    app.run("formula.checks", v).map(|_| ()).map_err(|e| e.to_string())
}

fn error_id() -> egui::Id {
    egui::Id::unique("formula_author_error")
}

/// A text box that keeps what is typed while it has the keyboard and gives it back once, when
/// it loses the keyboard with something other than `shown` in it.
fn edit(ui: &mut Ui, key: (&str, &str), shown: &str, width: f32, label: &str) -> Option<String> {
    let id = egui::Id::unique(("formula_author_edit", key.0, key.1));
    let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| shown.to_string());
    let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(width).hint_text(label));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, format!("{label}: {}", key.1)));
    if r.changed() {
        ui.data_mut(|d| d.insert_temp(id, text.clone()));
    }
    if r.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(id));
        return (text.trim() != shown).then_some(text);
    }
    if !r.has_focus() {
        ui.data_mut(|d| d.remove::<String>(id));
    }
    None
}

fn role_name(role: Role) -> &'static str {
    match role {
        Role::Plain => tl!("Variable"),
        Role::Input => tl!("Input"),
        Role::Answer => tl!("Answer"),
    }
}

/// What the tab asks the app to do once it is drawn.
enum Act {
    Role(String, Role),
    Input(String, &'static str, String),
    Answer(String, String, String),
    Insert(&'static str, String),
    AddCheck(String, CheckOp, String, String),
    RemoveCheck(usize),
}

fn input_fields(app: &WordApp, ui: &mut Ui, name: &str, spec: &InputSpec, act: &mut Option<Act>) {
    let t = Tokens::get(ui.ctx());
    let n = |v: Option<f64>| v.map(|v| app.session.formula_input_text(v)).unwrap_or_default();
    if let Some(typed) = edit(ui, ("label", name), &spec.label, f32::INFINITY, tl!("Label on the Inputs tab")) {
        *act = Some(Act::Input(name.to_string(), "label", typed));
    }
    ui.horizontal(|ui| {
        for (field, shown, label) in [("min", n(spec.min), tl!("Least")), ("max", n(spec.max), tl!("Most")), ("step", n(spec.step), tl!("Step"))] {
            ui.label(RichText::new(label).font(regular(11.5)).color(t.text_dim));
            if let Some(typed) = edit(ui, (field, name), &shown, 44.0, label) {
                *act = Some(Act::Input(name.to_string(), field, typed));
            }
        }
    });
    let mut whole = spec.integer;
    if ui.checkbox(&mut whole, tl!("Whole numbers only")).changed() {
        *act = Some(Act::Input(name.to_string(), "integer", whole.to_string()));
    }
}

fn answer_fields(app: &WordApp, ui: &mut Ui, name: &str, act: &mut Option<Act>) {
    let t = Tokens::get(ui.ctx());
    let answers = app.session.formula_answers();
    let Some(answer) = answers.iter().find(|a| a.name == name) else { return };
    let wrong = answer.wrong.join(", ");
    ui.horizontal(|ui| {
        ui.label(RichText::new(tl!("Question")).font(regular(11.5)).color(t.text_dim));
        if let Some(typed) = edit(ui, ("number", name), &answer.label, 40.0, tl!("Question")) {
            *act = Some(Act::Answer(name.to_string(), typed, wrong.clone()));
        }
        if let Some(typed) = edit(ui, ("wrong", name), &wrong, f32::INFINITY, tl!("Wrong answers (variables)")) {
            *act = Some(Act::Answer(name.to_string(), answer.label.clone(), typed));
        }
    });
    ui.label(
        RichText::new(tl!(
            "Wrong answers are variables that hold the result of a mistake. Options left over are filled with numbers around the answer."
        ))
        .font(regular(11.0))
        .color(t.text_dim),
    );
    let can_insert = app.session.math.is_none();
    ui.horizontal(|ui| {
        for (command, label, tip) in [
            ("formula.insertChoices", tl!("Insert options"), tl!("Puts the question's five options, A to E, at the caret")),
            ("formula.insertKey", tl!("Insert letter"), tl!("Puts the letter of the right option at the caret")),
        ] {
            let button = ui.add_enabled(can_insert, egui::Button::new(RichText::new(label).font(regular(11.5))).small());
            button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, can_insert, format!("{label}: {name}")));
            if button.on_hover_text(tip).clicked() {
                *act = Some(Act::Insert(command, name.to_string()));
            }
        }
    });
}

const OPS: [CheckOp; 7] = [CheckOp::Lt, CheckOp::Le, CheckOp::Gt, CheckOp::Ge, CheckOp::Eq, CheckOp::Ne, CheckOp::Whole];

fn op_name(op: CheckOp) -> &'static str {
    match op {
        CheckOp::Lt => "<",
        CheckOp::Le => "≤",
        CheckOp::Gt => ">",
        CheckOp::Ge => "≥",
        CheckOp::Eq => "=",
        CheckOp::Ne => "≠",
        CheckOp::Whole => tl!("is whole"),
    }
}

fn checks(app: &WordApp, ui: &mut Ui, act: &mut Option<Act>) {
    let t = Tokens::get(ui.ctx());
    ui.label(RichText::new(tl!("Checks")).font(semibold(12.0)).color(t.text));
    ui.label(
        RichText::new(tl!("What must hold between the numbers. Packets are only made of numbers that pass.")).font(regular(11.0)).color(t.text_dim),
    );
    for (i, c) in app.session.formula_checks().iter().enumerate() {
        ui.horizontal(|ui| {
            let remove = ui.small_button("×");
            remove.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{}: {}", tl!("Remove check"), c.spec.in_words())));
            if remove.on_hover_text(tl!("Remove check")).clicked() {
                *act = Some(Act::RemoveCheck(i));
            }
            let words = if c.spec.message.is_empty() { c.spec.in_words() } else { format!("{} · {}", c.spec.in_words(), c.spec.message) };
            ui.add(egui::Label::new(RichText::new(words).font(regular(12.0)).color(t.text)).wrap());
        });
    }
    // A new check, kept while it is being typed.
    let id = egui::Id::unique("formula_author_new_check");
    let (mut left, mut op, mut right, mut message) = ui.data(|d| d.get_temp::<(String, usize, String, String)>(id)).unwrap_or_default();
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut left).desired_width(64.0).hint_text(tl!("Variable")));
        let compare =
            craft_ui::ComboBox::from_id_salt("formula_author_op").width(64.0).selected_text(op_name(OPS[op.min(OPS.len() - 1)])).show_ui(ui, |ui| {
                for (i, o) in OPS.iter().enumerate() {
                    if ui.selectable_label(op == i, op_name(*o)).clicked() {
                        op = i;
                    }
                }
            });
        compare.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, tl!("How they compare")));
        let whole = OPS.get(op) == Some(&CheckOp::Whole);
        ui.add_enabled(!whole, egui::TextEdit::singleline(&mut right).desired_width(112.0).hint_text(tl!("Variable or number")));
    });
    ui.add(egui::TextEdit::singleline(&mut message).desired_width(f32::INFINITY).hint_text(tl!("What to say when it does not hold")));
    if ui.add_enabled(!left.trim().is_empty(), egui::Button::new(tl!("Add check"))).clicked() {
        *act = Some(Act::AddCheck(left.clone(), OPS[op.min(OPS.len() - 1)], right.clone(), message.clone()));
        (left, right, message) = Default::default();
    }
    ui.data_mut(|d| d.insert_temp(id, (left, op, right, message)));
}

/// The Author tab.
pub(crate) fn author(app: &mut WordApp, ui: &mut Ui, o: &FormulaOverview) {
    let t = Tokens::get(ui.ctx());
    let mut act: Option<Act> = None;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new(tl!("Make this document one to fill in: choose the numbers that are inputs and the variables that are answers."))
                .font(regular(11.5))
                .color(t.text_dim),
        );
        if let Some(why) = ui.data(|d| d.get_temp::<String>(error_id())) {
            ui.label(RichText::new(why).font(regular(12.0)).color(t.orange));
        }
        ui.add_space(4.0);
        let inputs = app.session.formula_inputs();
        for v in &o.variables {
            let role = role_of(app, &v.name);
            let value = v.definitions.last().and_then(|d| d.value).map(|x| {
                let number = app.session.formula_number(x);
                let unit = v.definitions.last().map(|d| d.unit.as_str()).unwrap_or("");
                if unit.is_empty() { number } else { format!("{number} {unit}") }
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new(&v.name).font(semibold(13.0)).italics().color(t.text));
                ui.label(RichText::new(format!("= {}", value.unwrap_or_else(|| tl!("error").to_string()))).font(regular(12.5)).color(t.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let combo = craft_ui::ComboBox::from_id_salt(("formula_author_role", v.name.as_str())).width(84.0).selected_text(role_name(role));
                    let shown = combo.show_ui(ui, |ui| {
                        for r in [Role::Plain, Role::Input, Role::Answer] {
                            if ui.selectable_label(role == r, role_name(r)).clicked() && role != r {
                                act = Some(Act::Role(v.name.clone(), r));
                            }
                        }
                    });
                    shown
                        .response
                        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, fmt(tl!("What {name} is"), &[("name", &v.name)])));
                });
            });
            match role {
                Role::Input => {
                    if let Some(spec) = app.session.formula_input_spec(&v.name) {
                        input_fields(app, ui, &v.name, &spec, &mut act);
                    }
                    if let Some(issue) = inputs.iter().find(|i| i.name == v.name).and_then(|i| i.issue.as_ref()) {
                        ui.label(RichText::new(issue).font(regular(11.5)).color(t.orange));
                    }
                }
                Role::Answer => answer_fields(app, ui, &v.name, &mut act),
                Role::Plain => {}
            }
            ui.separator();
        }
        if o.variables.is_empty() {
            ui.label(RichText::new(tl!("This document has no formulas yet. Insert › Formula adds one.")).weak());
            ui.separator();
        }
        checks(app, ui, &mut act);
    });
    let Some(act) = act else { return };
    let outcome = match act {
        Act::Role(name, role) => set_role(app, &name, role),
        Act::Input(name, field, typed) => set_input_field(app, &name, field, &typed),
        Act::Answer(name, label, wrong) => set_answer(app, &name, &label, &wrong),
        Act::Insert(command, name) => {
            app.canvas.want_focus = true;
            app.run(command, json!({"name": name})).map(|_| ()).map_err(|e| e.to_string())
        }
        Act::AddCheck(left, op, right, message) => add_check(app, &left, op, &right, &message),
        Act::RemoveCheck(i) => remove_check(app, i),
    };
    ui.data_mut(|d| match outcome {
        Ok(()) => d.remove::<String>(error_id()),
        Err(why) => {
            d.insert_temp(error_id(), why);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> WordApp {
        let mut a = WordApp::new(warkah_engine::Session::new(warkah_doc::Document::new()), crate::Services::default());
        a.run("text.insert", json!({"text": "How much?"})).unwrap();
        a.run("text.newParagraph", json!({})).unwrap();
        a.run("insert.formula", json!({})).unwrap();
        for line in ["b:=3", "d:=5", "N:=b·4", "w:=b·2"] {
            a.run("equation.type", json!({"text": line})).unwrap();
            a.run("equation.enter", json!({})).unwrap();
        }
        a.run("equation.enter", json!({})).unwrap();
        a
    }

    /// A variable is made an input with its limits, an answer with its number and wrong
    /// answers, and a plain variable again; what it was is undone.
    #[test]
    fn a_variable_becomes_an_input_or_an_answer() {
        let mut a = app();
        assert_eq!(role_of(&a, "b"), Role::Plain);
        set_role(&mut a, "b", Role::Input).unwrap();
        set_input_field(&mut a, "b", "label", " Right answers ").unwrap();
        set_input_field(&mut a, "b", "min", "1").unwrap();
        set_input_field(&mut a, "b", "max", "9").unwrap();
        set_input_field(&mut a, "b", "integer", "true").unwrap();
        let spec = a.session.formula_input_spec("b").unwrap();
        assert_eq!((spec.label.as_str(), spec.min, spec.max, spec.step, spec.integer), ("Right answers", Some(1.0), Some(9.0), None, true));
        assert_eq!(set_input_field(&mut a, "b", "step", "often"), Err("Not a number".to_string()));
        assert!(set_input_field(&mut a, "b", "min", "20").unwrap_err().contains("min is more than max"));
        set_input_field(&mut a, "b", "max", "").unwrap();
        assert_eq!(a.session.formula_input_spec("b").unwrap().max, None);

        set_role(&mut a, "N", Role::Answer).unwrap();
        set_role(&mut a, "w", Role::Answer).unwrap();
        set_answer(&mut a, "N", "", "w; d").unwrap();
        set_answer(&mut a, "w", "2b", "").unwrap();
        let answers = a.session.formula_answers();
        assert_eq!(
            answers.iter().map(|x| (x.name.as_str(), x.label.as_str(), x.wrong.join(","))).collect::<Vec<_>>(),
            [("N", "1", "w,d".to_string()), ("w", "2b", String::new())]
        );
        // An answer made an input is no answer any more, and the other keeps what it had.
        set_role(&mut a, "N", Role::Input).unwrap();
        assert_eq!(role_of(&a, "N"), Role::Input);
        assert_eq!(a.session.formula_answers().iter().map(|x| (x.name.as_str(), x.label.as_str())).collect::<Vec<_>>(), [("w", "2b")]);
        set_role(&mut a, "N", Role::Plain).unwrap();
        set_role(&mut a, "b", Role::Plain).unwrap();
        assert!(a.session.formula_inputs().is_empty());
    }

    /// Checks are added (against a variable, a number as the region writes it, or whole) and
    /// removed, the others kept in their order.
    #[test]
    fn checks_are_added_and_removed() {
        let mut a = app();
        add_check(&mut a, "b", CheckOp::Lt, "d", "More right than answered").unwrap();
        add_check(&mut a, " N ", CheckOp::Whole, "ignored", "").unwrap();
        add_check(&mut a, "b", CheckOp::Ge, "1.5", "").unwrap();
        let words = |a: &WordApp| a.session.formula_checks().iter().map(|c| c.spec.in_words()).collect::<Vec<_>>();
        assert_eq!(words(&a), ["b < d", "N is a whole number", "b >= 1.5"]);
        assert_eq!(a.session.formula_checks()[0].spec.message, "More right than answered");
        assert!(add_check(&mut a, "", CheckOp::Lt, "d", "").is_err());
        remove_check(&mut a, 1).unwrap();
        remove_check(&mut a, 7).unwrap();
        assert_eq!(words(&a), ["b < d", "b >= 1.5"]);
    }

    /// The tab lists the variables with what each is, an input's limits and an answer's
    /// buttons, and the checks; Insert options puts the five options at the caret.
    #[test]
    fn the_author_tab_shows_roles_limits_and_checks() {
        use egui_kittest::kittest::Queryable;
        let mut a = app();
        set_role(&mut a, "b", Role::Input).unwrap();
        set_input_field(&mut a, "b", "max", "9").unwrap();
        set_role(&mut a, "N", Role::Answer).unwrap();
        add_check(&mut a, "b", CheckOp::Lt, "d", "").unwrap();
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(340.0, 900.0))
            .with_context_setup(|ctx| ctx.set_fonts(crate::theme::font_definitions(false, false)))
            .build_ui_state(
                |ui, app: &mut WordApp| {
                    let overview = app.session.formula_overview();
                    author(app, ui, &overview);
                },
                a,
            );
        h.run_steps(2);
        for label in [
            "What b is",
            "What N is",
            "Least: b",
            "Most: b",
            "Whole numbers only",
            "Insert options: N",
            "Insert letter: N",
            "Remove check: b < d",
            "Add check",
        ] {
            assert!(h.query_by_label(label).is_some(), "{label}");
        }
        assert!(h.query_by_label("Least: d").is_none(), "a plain variable has no limits");
        if let Some(path) = std::env::var_os("WARKAH_AUTHOR_SHOT") {
            h.render().unwrap().save(path).unwrap();
        }
        h.get_by_label("Insert options: N").click();
        h.run_steps(2);
        let text = h.state().session.doc.plain_text(warkah_doc::StoryRef::Body);
        assert_eq!(text.matches("A. ").count() + text.matches("E. ").count(), 2, "{text}");
        assert!(text.contains("12"), "the right answer is among the options: {text}");
    }
}
