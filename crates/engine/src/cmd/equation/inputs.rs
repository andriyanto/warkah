//! Inputs of a document's formulas: the numbers a person is meant to change (a problem sheet's
//! givens, a report's loads), each with the limits its author set, and the checks that say
//! whether a set of numbers makes sense together.
//!
//! An input is a formula variable defined by a plain number (`a ≔ 2,5 m/s²`). What marks it and
//! limits it is kept in a document property, `WarkahInput.<name>`
//! (`min=1;max=10;step=0.5;int=0;label=Acceleration`); a check is in `WarkahCheck.<n>`
//! (`left|op|right|message`). Properties, because they survive Word and need nothing new in the
//! file. `formula.setInput` writes a new number into the definition, and the formulas, and the
//! values named in the text, follow.

use serde_json::Value;
use warkah_doc::Pos;
use warkah_doc::math::MNode;

use super::formula::{decimal, formula_lines, nodes_at};
use super::{apply_effect, sel_result, with_eq};
use crate::{CmdError, CmdResult, Session};

/// The document property that marks the formula variable named after the prefix as an input.
pub const INPUT_PROPERTY: &str = "WarkahInput.";
/// The document properties that hold the checks, numbered from 1 after the prefix.
pub const CHECK_PROPERTY: &str = "WarkahCheck.";
/// The most inputs and checks a document has.
const MAX_INPUTS: usize = 200;
const MAX_CHECKS: usize = 50;
/// The longest label or message, in characters.
const MAX_TEXT: usize = 160;

/// What an input's author allows: a range, a step from the lower limit (or from 0), whole
/// numbers only; and what to call it. All in the unit the definition is written in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InputSpec {
    pub label: String,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub integer: bool,
}

/// A number as the property and messages write it: the shortest text that reads back the same.
fn number_text(v: f64) -> String {
    format!("{v}")
}

impl InputSpec {
    /// As kept in the property. The label comes last, so it may hold `;` and `=`.
    fn text(&self) -> String {
        let n = |v: Option<f64>| v.map(number_text).unwrap_or_default();
        format!("min={};max={};step={};int={};label={}", n(self.min), n(self.max), n(self.step), u8::from(self.integer), self.label)
    }

    /// What [`InputSpec::text`] wrote; what can't be read is left unset.
    fn read(text: &str) -> InputSpec {
        let mut spec = InputSpec::default();
        let (limits, label) = text.split_once("label=").unwrap_or((text, ""));
        spec.label = label.chars().take(MAX_TEXT).collect();
        let number = |v: &str| v.trim().parse::<f64>().ok().filter(|x| x.is_finite());
        for part in limits.split(';') {
            match part.split_once('=').map(|(k, v)| (k.trim(), v)) {
                Some(("min", v)) => spec.min = number(v),
                Some(("max", v)) => spec.max = number(v),
                Some(("step", v)) => spec.step = number(v).filter(|x| *x > 0.0),
                Some(("int", v)) => spec.integer = v.trim() == "1",
                _ => {}
            }
        }
        spec
    }

    /// Why `v` is not allowed, if it is not.
    pub fn violation(&self, v: f64) -> Option<String> {
        if !v.is_finite() {
            return Some("not a number".into());
        }
        if let Some(min) = self.min.filter(|min| v < *min) {
            return Some(format!("at least {}", number_text(min)));
        }
        if let Some(max) = self.max.filter(|max| v > *max) {
            return Some(format!("at most {}", number_text(max)));
        }
        if self.integer && !is_whole(v) {
            return Some("a whole number".into());
        }
        if let Some(step) = self.step {
            let from = self.min.unwrap_or(0.0);
            if !is_whole((v - from) / step) {
                return Some(match self.min {
                    Some(min) => format!("{} plus a multiple of {}", number_text(min), number_text(step)),
                    None => format!("a multiple of {}", number_text(step)),
                });
            }
        }
        None
    }
}

/// Whether `v` is a whole number, as far as a calculated value can tell.
fn is_whole(v: f64) -> bool {
    v.is_finite() && (v - v.round()).abs() <= 1e-9 * v.abs().max(1.0)
}

/// An input as the Inputs tab shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct FormulaInput {
    pub name: String,
    pub spec: InputSpec,
    /// Its value now, in the unit its definition is written in; `None` when it has none.
    pub value: Option<f64>,
    pub unit: String,
    /// The formula line that defines it (as `formula.goto` counts them).
    pub line: Option<usize>,
    /// Why it can't be filled in, or what its value breaks.
    pub issue: Option<String>,
}

/// How a check compares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckOp {
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
    /// The left side is a whole number.
    Whole,
}

impl CheckOp {
    pub fn text(self) -> &'static str {
        match self {
            CheckOp::Lt => "<",
            CheckOp::Le => "<=",
            CheckOp::Gt => ">",
            CheckOp::Ge => ">=",
            CheckOp::Eq => "=",
            CheckOp::Ne => "!=",
            CheckOp::Whole => "whole",
        }
    }

    fn read(text: &str) -> Option<CheckOp> {
        Some(match text.trim() {
            "<" => CheckOp::Lt,
            "<=" | "≤" => CheckOp::Le,
            ">" => CheckOp::Gt,
            ">=" | "≥" => CheckOp::Ge,
            "=" | "==" => CheckOp::Eq,
            "!=" | "≠" => CheckOp::Ne,
            "whole" => CheckOp::Whole,
            _ => return None,
        })
    }
}

/// A check: a variable against another variable or a number, or that it is whole; and what to
/// say when it does not hold.
#[derive(Clone, Debug, PartialEq)]
pub struct CheckSpec {
    pub left: String,
    pub op: CheckOp,
    /// A variable's name or a number; empty for [`CheckOp::Whole`].
    pub right: String,
    pub message: String,
}

impl CheckSpec {
    fn text(&self) -> String {
        format!("{}|{}|{}|{}", self.left, self.op.text(), self.right, self.message)
    }

    fn read(text: &str) -> Option<CheckSpec> {
        let mut parts = text.splitn(4, '|');
        let left = parts.next()?.trim().to_string();
        let op = CheckOp::read(parts.next()?)?;
        let right = parts.next()?.trim().to_string();
        let message = parts.next().unwrap_or("").chars().take(MAX_TEXT).collect();
        (!left.is_empty() && (op == CheckOp::Whole || !right.is_empty())).then_some(CheckSpec { left, op, right, message })
    }

    /// The check in words, for when it has no message of its own: `b <= d`, `n is a whole number`.
    pub fn in_words(&self) -> String {
        match self.op {
            CheckOp::Whole => format!("{} is a whole number", self.left),
            op => format!("{} {} {}", self.left, op.text(), self.right),
        }
    }
}

/// A check and whether it holds now: `None` when a side has no value.
#[derive(Clone, Debug, PartialEq)]
pub struct FormulaCheck {
    pub spec: CheckSpec,
    pub holds: Option<bool>,
}

/// A variable's name as an input or a check may carry it.
fn name_ok(name: &str) -> bool {
    !name.is_empty() && name.chars().count() <= 64 && !name.contains(['|', ';', '=', '"', '\\']) && !name.chars().any(char::is_control)
}

/// A number given in a command, or `null` (or nothing) for none.
fn optional_number(v: &Value, key: &str, now: Option<f64>) -> Result<Option<f64>, CmdError> {
    match v.get(key) {
        None => Ok(now),
        Some(Value::Null) => Ok(None),
        Some(x) => x.as_f64().filter(|x| x.is_finite()).map(Some).ok_or_else(|| CmdError::Params(format!("{key}: a number, or null"))),
    }
}

impl Session {
    /// An input's value as a definition writes it: in full, with the region's decimal separator.
    pub fn formula_input_text(&self, v: f64) -> String {
        number_text(v).replace('.', &decimal(self).to_string())
    }

    /// The number a person typed for an input (the region's decimal separator, or a point).
    pub fn formula_input_number(&self, text: &str) -> Option<f64> {
        let text = text.trim().replace('−', "-").replace(decimal(self), ".");
        text.parse::<f64>().ok().filter(|v| v.is_finite())
    }

    /// What marks `name` as an input, if it is one.
    pub fn formula_input_spec(&self, name: &str) -> Option<InputSpec> {
        let property = format!("{INPUT_PROPERTY}{name}");
        self.doc.custom_props.iter().find(|p| p.name == property).map(|p| InputSpec::read(&p.value))
    }

    /// The document's inputs, in the order their definitions come (those without a definition
    /// last, by name), with their values as the last calculation found them.
    pub fn formula_inputs(&self) -> Vec<FormulaInput> {
        let lines = formula_lines(self);
        let calculated = self.formula_issues.len() == lines.len();
        let mut out: Vec<FormulaInput> = Vec::new();
        for p in self.doc.custom_props.iter().filter(|p| p.name.starts_with(INPUT_PROPERTY)).take(MAX_INPUTS) {
            let name = p.name.get(INPUT_PROPERTY.len()..).unwrap_or("").to_string();
            if !name_ok(&name) || out.iter().any(|i| i.name == name) {
                continue;
            }
            let spec = InputSpec::read(&p.value);
            let defined = calculated.then(|| self.formula_issues.iter().position(|l| l.defines.as_deref() == Some(name.as_str()))).flatten();
            let value = defined.and_then(|i| self.formula_issues.get(i)).and_then(|l| l.value.as_ref());
            let shown = value.map(warkah_doc::math_calc::Value::shown);
            let unit = value.map(|v| v.unit.text()).unwrap_or_default();
            let plain = defined.and_then(|i| lines.get(i)).is_some_and(|at| definition_number(self, at).is_some());
            let issue = match (defined, shown) {
                (None, _) => Some("no formula defines it".to_string()),
                (Some(_), None) => Some("its definition has no value".to_string()),
                (Some(_), Some(_)) if !plain => Some("its definition is not a plain number".to_string()),
                (Some(_), Some(v)) => spec.violation(v).map(|why| format!("must be {why}")),
            };
            out.push(FormulaInput { name, spec, value: shown, unit, line: defined, issue });
        }
        out.sort_by(|a, b| match (a.line, b.line) {
            (Some(x), Some(y)) => x.cmp(&y),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.name.cmp(&b.name),
        });
        out
    }

    /// The document's checks, in their order, and whether each holds for the values the last
    /// calculation found (a variable's last value).
    pub fn formula_checks(&self) -> Vec<FormulaCheck> {
        let value_of = |name: &str| -> Option<warkah_doc::math_calc::Value> {
            let own = |l: &super::formula::FormulaLine| l.defines.as_deref().filter(|n| *n == name).and(l.value.clone());
            let solved = |l: &super::formula::FormulaLine| l.solved.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone());
            self.formula_issues.iter().rev().find_map(|l| own(l).or_else(|| solved(l)))
        };
        let mut specs: Vec<(usize, CheckSpec)> = Vec::new();
        for p in self.doc.custom_props.iter().filter(|p| p.name.starts_with(CHECK_PROPERTY)) {
            let n = p.name.get(CHECK_PROPERTY.len()..).and_then(|n| n.parse::<usize>().ok());
            if let (Some(n), Some(spec)) = (n, CheckSpec::read(&p.value)) {
                specs.push((n, spec));
            }
        }
        specs.sort_by_key(|(n, _)| *n);
        let checks = specs.into_iter().take(MAX_CHECKS).map(|(_, spec)| {
            let left = value_of(&spec.left);
            let holds = match spec.op {
                CheckOp::Whole => left.map(|l| is_whole(l.shown())),
                op => left.and_then(|l| {
                    // Against a number: in the unit the variable is written in. Against a
                    // variable: both in base units, so 500 g is less than 1 kg.
                    let (a, b) = match spec.right.replace(',', ".").parse::<f64>() {
                        Ok(number) => (l.shown(), number),
                        Err(_) => (l.number, value_of(&spec.right)?.number),
                    };
                    let same = (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0);
                    Some(match op {
                        CheckOp::Lt => a < b && !same,
                        CheckOp::Le => a < b || same,
                        CheckOp::Gt => a > b && !same,
                        CheckOp::Ge => a > b || same,
                        CheckOp::Eq => same,
                        CheckOp::Ne => !same,
                        CheckOp::Whole => false,
                    })
                }),
            };
            FormulaCheck { spec, holds }
        });
        checks.collect()
    }
}

/// Where the number of the definition at `at` is: the top-level run that holds `≔`, when all
/// that follows it is a plain number (and the unit's own runs). `None` for a definition by a
/// formula (`v ≔ a·t`, `d ≔ 1/2`).
fn definition_number(s: &Session, at: &Pos) -> Option<usize> {
    let nodes = nodes_at(s, at)?;
    let (i, run) = nodes.iter().enumerate().find_map(|(i, n)| match n {
        MNode::Run(r) if r.text.contains('≔') => Some((i, r)),
        _ => None,
    })?;
    let number = run.text.split_once('≔')?.1;
    let d = decimal(s);
    let digits = number.trim().trim_start_matches(['-', '−']);
    let plain = !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit() || c == d) && digits.matches(d).count() <= 1;
    let rest_is_unit = nodes.iter().skip(i + 1).all(|n| matches!(n, MNode::Run(r) if warkah_doc::math_calc::is_unit_run(r)));
    (plain && rest_is_unit).then_some(i)
}

/// `formula.input`: mark the formula variable `name` as an input and set what it allows
/// (`label`, `min`, `max`, `step`, `integer`; what is not given stays, `null` clears a limit), or
/// with `remove` unmark it. The variable need not be defined yet.
pub(super) fn input(s: &mut Session, v: &Value) -> CmdResult {
    let name = v.get("name").and_then(Value::as_str).map(str::trim).unwrap_or("");
    if !name_ok(name) {
        return Err(CmdError::Params("name: a formula variable's name".into()));
    }
    let property = format!("{INPUT_PROPERTY}{name}");
    if v.get("remove").and_then(Value::as_bool).unwrap_or(false) {
        s.doc.custom_props.retain(|p| p.name != property);
        return sel_result(s);
    }
    let mut spec = s.formula_input_spec(name).unwrap_or_default();
    if let Some(label) = v.get("label") {
        let label = label.as_str().ok_or_else(|| CmdError::Params("label: text".into()))?;
        spec.label = label.chars().filter(|c| !c.is_control()).take(MAX_TEXT).collect::<String>().trim().to_string();
    }
    spec.min = optional_number(v, "min", spec.min)?;
    spec.max = optional_number(v, "max", spec.max)?;
    spec.step = optional_number(v, "step", spec.step)?;
    if spec.step.is_some_and(|step| step <= 0.0) {
        return Err(CmdError::Params("step: more than 0, or null".into()));
    }
    if let (Some(min), Some(max)) = (spec.min, spec.max)
        && min > max
    {
        return Err(CmdError::Params("min is more than max".into()));
    }
    if let Some(i) = v.get("integer") {
        spec.integer = i.as_bool().ok_or_else(|| CmdError::Params("integer: true or false".into()))?;
    }
    let text = spec.text();
    match s.doc.custom_props.iter_mut().find(|p| p.name == property) {
        Some(p) => p.value = text,
        None => {
            if s.doc.custom_props.iter().filter(|p| p.name.starts_with(INPUT_PROPERTY)).count() >= MAX_INPUTS {
                return Err(CmdError::Failed(format!("a document has at most {MAX_INPUTS} inputs")));
            }
            s.doc.custom_props.push(warkah_doc::CustomProp { name: property, kind: "lpwstr".into(), value: text, ..Default::default() });
        }
    }
    sel_result(s)
}

/// `formula.setInput`: give the input `name` the value `value`, in the unit its definition is
/// written in. Refused when the value is outside what the input allows, and when the variable
/// is not defined by a plain number. The formulas are calculated again.
pub(super) fn set_input(s: &mut Session, v: &Value) -> CmdResult {
    let name = v.get("name").and_then(Value::as_str).map(str::trim).unwrap_or("");
    let value = v.get("value").and_then(Value::as_f64).filter(|x| x.is_finite()).ok_or_else(|| CmdError::Params("value: a number".into()))?;
    let spec = s.formula_input_spec(name).filter(|_| name_ok(name)).ok_or_else(|| CmdError::Params(format!("{name} is not an input")))?;
    if let Some(why) = spec.violation(value) {
        return Err(CmdError::Params(format!("{name} must be {why}")));
    }
    // A number written out in full: an exponent is not what a definition holds.
    if value != 0.0 && !(1e-9..1e15).contains(&value.abs()) {
        return Err(CmdError::Params("value: too large or too small to write out".into()));
    }
    if s.math.is_some() {
        return Err(CmdError::Disabled("leave the equation first".into()));
    }
    if s.formula_issues.len() != formula_lines(s).len() {
        super::formula::refresh_issues(s);
    }
    let lines = formula_lines(s);
    let line = s
        .formula_issues
        .iter()
        .position(|l| l.defines.as_deref() == Some(name))
        .ok_or_else(|| CmdError::Failed(format!("no formula defines {name}")))?;
    let at = lines.get(line).cloned().ok_or_else(|| CmdError::Failed(format!("no formula defines {name}")))?;
    let run = definition_number(s, &at).ok_or_else(|| CmdError::Failed(format!("{name} is not defined by a plain number")))?;
    let written = number_text(value).replace('.', &decimal(s).to_string());
    let (changed, effect) = with_eq(s, &at, |math, _| {
        let Some(MNode::Run(r)) = math.nodes.get_mut(run) else { return false };
        let Some((head, _)) = r.text.split_once('≔') else { return false };
        r.text = format!("{head}≔{written}");
        true
    })?;
    if !changed {
        return Err(CmdError::Failed(format!("{name} is not defined by a plain number")));
    }
    apply_effect(s, effect, false);
    super::formula::recalculate(s);
    sel_result(s)
}

/// `formula.checks`: the document's checks, replacing the ones it had (`{"checks": []}` removes
/// them all).
pub(super) fn checks(s: &mut Session, v: &Value) -> CmdResult {
    let list = v.get("checks").and_then(Value::as_array).ok_or_else(|| CmdError::Params("checks: a list".into()))?;
    if list.len() > MAX_CHECKS {
        return Err(CmdError::Params(format!("checks: at most {MAX_CHECKS}")));
    }
    let mut specs = Vec::with_capacity(list.len());
    for c in list {
        let text = |key: &str| c.get(key).and_then(Value::as_str).map(str::trim).unwrap_or("").to_string();
        let op = CheckOp::read(&text("op")).ok_or_else(|| CmdError::Params("op: <, <=, >, >=, =, != or whole".into()))?;
        let left = text("left");
        // A number may be given as one.
        let right = match c.get("right") {
            Some(Value::Number(n)) => n.to_string(),
            _ => text("right"),
        };
        let right_ok = match op {
            CheckOp::Whole => right.is_empty(),
            _ => name_ok(&right) || right.parse::<f64>().is_ok_and(f64::is_finite),
        };
        if !name_ok(&left) || !right_ok {
            return Err(CmdError::Params("a check compares a variable (left) with a variable or a number (right); whole has no right".into()));
        }
        let message: String = text("message").chars().filter(|ch| !ch.is_control()).take(MAX_TEXT).collect();
        specs.push(CheckSpec { left, op, right, message });
    }
    s.doc.custom_props.retain(|p| !p.name.starts_with(CHECK_PROPERTY));
    for (i, spec) in specs.iter().enumerate() {
        s.doc.custom_props.push(warkah_doc::CustomProp {
            name: format!("{CHECK_PROPERTY}{}", i + 1),
            kind: "lpwstr".into(),
            value: spec.text(),
            ..Default::default()
        });
    }
    sel_result(s)
}
