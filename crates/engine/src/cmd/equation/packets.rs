//! Question packets from a problem sheet: the same questions with other numbers, packet A, B,
//! C…, in one new document, and one answer key for all of them at its end.
//!
//! The sheet is a document whose numbers are inputs ([`super::inputs`]) and whose answers and
//! worked solutions start on a page of their own, after the questions. A packet is the
//! questions' part with the inputs given values their limits allow and their checks accept,
//! and every value in the text turned into plain text, so a packet no longer follows any
//! formula. Packet A keeps the sheet's own numbers; the others are drawn from a seed, so the
//! same seed makes the same packets. Each packet is a section with its letter in the title
//! and in the footer. The key is a table: a row for each answer, a column for each packet.
//!
//! Which variables are answers is kept in `WarkahAnswer.<n>` properties (`name|label|wrong`,
//! `formula.answers`). A sheet without them gets a row for every variable its answer pages
//! show that is not an input.
//!
//! **Multiple choice.** A question's five options are value fields too, named
//! `choice:<answer>:<1 to 5>`, and `key:<answer>` shows the letter of the right one
//! (`formula.insertChoices`, `formula.insertKey`). The wrong options are first the variables the
//! author named for the answer (`wrong`: the results of common mistakes, each a formula of its
//! own), then numbers at even steps around the right one, written like it. Where the right
//! option stands, and where it falls among the numbers around it, is drawn from the answer's
//! name and the sheet's `WarkahChoiceSeed` property, so it stays put while the sheet is worked
//! on, and every packet gets its own.

use std::sync::Arc;

use serde_json::{Value, json};
use warkah_doc::para::{OBJ, PAGE_BREAK, Paragraph};
use warkah_doc::props::{Align, CharProps};
use warkah_doc::section::SectionStart;
use warkah_doc::{Block, Blocks, Cell, Document, InlineObject, Part, PartKind, SectionProps, StoryRef, Table, para_block};

use super::formula::{formula_lines, recalculate, update_value_fields, value_field_name, variable_text, variable_value};
use super::inputs::{CHECK_PROPERTY, INPUT_PROPERTY, InputSpec};
use super::sel_result;
use crate::{CmdError, CmdResult, Session, p};

/// The document properties that name the answers, numbered from 1 after the prefix.
pub const ANSWER_PROPERTY: &str = "WarkahAnswer.";
/// The most answers a sheet names, and the most rows a key has.
const MAX_ANSWERS: usize = 200;
/// The fewest and the most packets made at once.
const MIN_PACKETS: usize = 2;
pub const MAX_PACKETS: usize = 10;
/// How many sets of numbers are tried for one packet before giving up.
const MAX_TRIES: usize = 400;
/// The longest label, in characters.
const MAX_TEXT: usize = 80;
/// Nesting depth of tables a packet's values are looked for in.
const MAX_DEPTH: usize = 32;

/// An answer: the variable, what its row is called (the question's number), and the variables
/// that are wrong options of its question.
#[derive(Clone, Debug, PartialEq)]
pub struct FormulaAnswer {
    pub name: String,
    pub label: String,
    pub wrong: Vec<String>,
}

/// How many options a question has.
pub const CHOICES: usize = 5;
/// What a value field is named to show an option (`choice:<answer>:<n>`) or the letter of the
/// right one (`key:<answer>`).
const CHOICE_FIELD: &str = "choice:";
const KEY_FIELD: &str = "key:";
/// The document property the options' order is drawn from, a number.
pub const SEED_PROPERTY: &str = "WarkahChoiceSeed";

fn name_ok(name: &str) -> bool {
    !name.is_empty() && name.chars().count() <= 64 && !name.contains(['|', ';', '=', '"', '\\']) && !name.chars().any(char::is_control)
}

fn clean(text: &str) -> String {
    text.chars().filter(|c| !c.is_control() && *c != '|' && *c != OBJ).take(MAX_TEXT).collect::<String>().trim().to_string()
}

impl Session {
    /// The answers the sheet names, in their order.
    pub fn formula_answers(&self) -> Vec<FormulaAnswer> {
        let mut found: Vec<(usize, FormulaAnswer)> = Vec::new();
        for prop in self.doc.custom_props.iter().filter(|prop| prop.name.starts_with(ANSWER_PROPERTY)) {
            let n = prop.name.get(ANSWER_PROPERTY.len()..).and_then(|n| n.parse::<usize>().ok());
            let mut parts = prop.value.splitn(3, '|');
            let (name, label, wrong) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
            if let Some(n) = n
                && name_ok(name)
            {
                let label = if label.is_empty() { n.to_string() } else { label.to_string() };
                let wrong = wrong.split(';').filter(|w| name_ok(w)).take(CHOICES).map(str::to_string).collect();
                found.push((n, FormulaAnswer { name: name.to_string(), label, wrong }));
            }
        }
        found.sort_by_key(|(n, _)| *n);
        found.into_iter().take(MAX_ANSWERS).map(|(_, a)| a).collect()
    }
}

/// `formula.answers`: the variables that are the sheet's answers, replacing the ones it named
/// (`{"answers": []}` removes them all). A label is the question's number; without one an
/// answer is numbered by its place.
pub(super) fn answers(s: &mut Session, v: &Value) -> CmdResult {
    let list = v.get("answers").and_then(Value::as_array).ok_or_else(|| CmdError::Params("answers: a list".into()))?;
    if list.len() > MAX_ANSWERS {
        return Err(CmdError::Params(format!("answers: at most {MAX_ANSWERS}")));
    }
    let mut named = Vec::with_capacity(list.len());
    for a in list {
        let name = a.as_str().or_else(|| a.get("name").and_then(Value::as_str)).map(str::trim).unwrap_or("");
        if !name_ok(name) {
            return Err(CmdError::Params("an answer names a formula variable".into()));
        }
        let mut wrong = Vec::new();
        for w in a.get("wrong").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) {
            let w = w.as_str().map(str::trim).unwrap_or("");
            if !name_ok(w) || wrong.len() >= CHOICES {
                return Err(CmdError::Params(format!("wrong: at most {CHOICES} formula variables")));
            }
            wrong.push(w.to_string());
        }
        named.push((name.to_string(), clean(a.get("label").and_then(Value::as_str).unwrap_or("")), wrong));
    }
    s.doc.custom_props.retain(|prop| !prop.name.starts_with(ANSWER_PROPERTY));
    for (i, (name, label, wrong)) in named.into_iter().enumerate() {
        s.doc.custom_props.push(warkah_doc::CustomProp {
            name: format!("{ANSWER_PROPERTY}{}", i + 1),
            kind: "lpwstr".into(),
            value: format!("{name}|{label}|{}", wrong.join(";")),
            ..Default::default()
        });
    }
    if let Some(seed) = v.get("seed") {
        let seed = seed.as_u64().ok_or_else(|| CmdError::Params("seed: a whole number".into()))?;
        set_seed(&mut s.doc, seed);
    }
    super::formula::refresh_value_fields(s);
    sel_result(s)
}

fn set_seed(doc: &mut Document, seed: u64) {
    match doc.custom_props.iter_mut().find(|prop| prop.name == SEED_PROPERTY) {
        Some(prop) => prop.value = seed.to_string(),
        None => doc.custom_props.push(warkah_doc::CustomProp {
            name: SEED_PROPERTY.into(),
            kind: "lpwstr".into(),
            value: seed.to_string(),
            ..Default::default()
        }),
    }
}

/// A question's options as written, and which is the right one.
#[derive(Clone, Debug, PartialEq)]
pub struct Choices {
    pub options: Vec<String>,
    pub correct: usize,
}

/// The step between the numbers put around the right answer `x`: about a twentieth of it, to
/// one digit (78 → 4, 14.4 → 0.7), and 1 for a whole number written without grouped thousands
/// (a year, a count).
fn step_around(x: f64, grouped: bool) -> f64 {
    let whole = (x - x.round()).abs() <= 1e-9 * x.abs().max(1.0);
    if x == 0.0 || (whole && !grouped) {
        return 1.0;
    }
    let rough = x.abs() * 0.05;
    let unit = 10f64.powf(rough.log10().floor());
    let step = ((rough / unit).round() * unit * 1e9).round() / 1e9;
    if whole { step.round().max(1.0) } else { step }
}

impl Session {
    /// The options of the question whose answer is the variable `answer`, from the last
    /// calculation; `None` when the answer has no value.
    pub fn formula_choices(&self, answer: &str) -> Option<Choices> {
        let (value, format) = variable_value(self, answer)?;
        let right = super::formula::number_text(value.shown(), &value.unit.text(), &format);
        let seed = self.doc.custom_props.iter().find(|prop| prop.name == SEED_PROPERTY).and_then(|prop| prop.value.parse::<u64>().ok()).unwrap_or(0);
        // The answer's name in the draw (FNV-1a), so two questions do not move together.
        let name_hash = answer.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3));
        let mut draw = Draw(seed ^ name_hash);
        let mut options = vec![right];
        // The author's wrong answers first.
        let named = self.formula_answers().into_iter().find(|a| a.name == answer).map(|a| a.wrong).unwrap_or_default();
        for wrong in named {
            if let Some(text) = variable_text(self, &wrong)
                && !options.contains(&text)
                && options.len() < CHOICES
            {
                options.push(text);
            }
        }
        // Then numbers at even steps around the right one; where it falls among them is drawn.
        let x = value.shown();
        if x.is_finite() && options.len() < CHOICES {
            let step = step_around(x, format.thousands);
            let below = draw.upto((CHOICES - options.len()) as u64) as i64;
            // The nearest steps first, `below` of them under the answer; then further out, for
            // the ones that were left out (not above zero, or written like another option).
            let mut offsets: Vec<i64> = (-below..=CHOICES as i64 - below).filter(|k| *k != 0).collect();
            offsets.extend((1..40).flat_map(|k| [k, -k]));
            for k in offsets {
                if options.len() >= CHOICES {
                    break;
                }
                let other = ((x + step * k as f64) * 1e9).round() / 1e9;
                // An answer above zero keeps options above zero (a mass, a length, a count).
                if (x > 0.0 && other <= 0.0) || (x == 0.0 && other < 0.0) {
                    continue;
                }
                let text = super::formula::number_text(other, &value.unit.text(), &format);
                if !options.contains(&text) {
                    options.push(text);
                }
            }
        }
        // Their order, drawn (Fisher–Yates); the right one starts first.
        let mut correct = 0;
        for i in (1..options.len()).rev() {
            let j = draw.upto(i as u64) as usize;
            options.swap(i, j);
            if correct == i {
                correct = j;
            } else if correct == j {
                correct = i;
            }
        }
        Some(Choices { options, correct })
    }
}

/// What a value field named `name` shows when it is an option of a question or the letter of
/// its answer; `None` for a variable's name. `known` keeps a question's options between its
/// fields.
pub(super) fn special_text(s: &Session, name: &str, known: &mut std::collections::BTreeMap<String, Option<Choices>>) -> Option<String> {
    let (answer, place) = if let Some(rest) = name.strip_prefix(CHOICE_FIELD) {
        let (answer, n) = rest.rsplit_once(':')?;
        (answer, Some(n.parse::<usize>().ok()?))
    } else {
        (name.strip_prefix(KEY_FIELD)?, None)
    };
    if !known.contains_key(answer) {
        known.insert(answer.to_string(), s.formula_choices(answer));
    }
    let choices = known.get(answer).and_then(Option::as_ref);
    let text = match place {
        Some(n) => choices.and_then(|c| c.options.get(n.checked_sub(1)?).cloned()),
        None => choices.map(|c| letter(c.correct).to_string()),
    };
    Some(text.unwrap_or_else(|| format!("[{answer}?]")))
}

/// The answers whose questions show options, from the option fields in `blocks`.
fn with_options(blocks: &[Arc<Block>]) -> Vec<String> {
    let mut names = Vec::new();
    shown_fields(blocks, 0, &mut names);
    let mut answers: Vec<String> =
        names.iter().filter_map(|n| n.strip_prefix(CHOICE_FIELD)?.rsplit_once(':').map(|(answer, _)| answer.to_string())).collect();
    answers.dedup();
    answers
}

fn run_text(s: &mut Session, id: &str, v: &Value) -> CmdResult {
    let spec = crate::cmd::text::specs().into_iter().find(|c| c.id == id).ok_or_else(|| CmdError::Failed(format!("{id} is not a command")))?;
    (spec.run)(s, v)
}

fn answer_param(v: &Value) -> Result<&str, CmdError> {
    let name = v.get("name").and_then(Value::as_str).map(str::trim).unwrap_or("");
    if !name_ok(name) || name.contains(':') {
        return Err(CmdError::Params("name: the formula variable that is the answer".into()));
    }
    Ok(name)
}

/// `formula.insertChoices`: put the five options of the question whose answer is `name` at
/// the caret, each on a line of its own after its letter (`A. …` to `E. …`). They follow the
/// formulas like any value in the text.
pub(super) fn insert_choices(s: &mut Session, v: &Value) -> CmdResult {
    let name = answer_param(v)?.to_string();
    for k in 0..CHOICES {
        run_text(s, "text.insert", &json!({"text": format!("{}. ", letter(k))}))?;
        super::formula::insert_value(s, &json!({"name": format!("{CHOICE_FIELD}{name}:{}", k + 1)}))?;
        run_text(s, "text.newParagraph", &json!({}))?;
    }
    sel_result(s)
}

/// `formula.insertKey`: put the letter of the right option of the question whose answer is
/// `name` at the caret.
pub(super) fn insert_key(s: &mut Session, v: &Value) -> CmdResult {
    let name = answer_param(v)?.to_string();
    super::formula::insert_value(s, &json!({"name": format!("{KEY_FIELD}{name}")}))
}

/// Numbers from a seed (SplitMix64): the same seed draws the same packets on every computer.
struct Draw(u64);

impl Draw {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// A number from 0 up to and including `most`.
    fn upto(&mut self, most: u64) -> u64 {
        match most.checked_add(1) {
            Some(n) => self.next() % n,
            None => self.next(),
        }
    }
}

/// The values an input may be drawn from: its lower limit, the step between two of them, and
/// how many steps reach its upper limit. `None` for an input without both limits, which keeps
/// the sheet's number in every packet.
fn drawable(spec: &InputSpec) -> Option<(f64, f64, u64)> {
    let (min, max) = (spec.min?, spec.max?);
    let range = max - min;
    if !range.is_finite() || range < 0.0 {
        return None;
    }
    let step = match spec.step {
        Some(step) if step > 0.0 => step,
        _ if spec.integer || range == 0.0 => 1.0,
        // No step given: about ten to a hundred values across the range.
        _ => 10f64.powf(range.log10().floor() - 1.0),
    };
    let first = if spec.integer { min.ceil() } else { min };
    let steps = ((max - first) / step + 1e-9).floor();
    (steps.is_finite() && steps >= 0.0).then_some((first, step, steps.min(1e12) as u64))
}

/// `first + k·step` without the noise of adding in binary (0.1 + 0.2).
fn stepped(first: f64, step: f64, k: u64) -> f64 {
    let v = first + step * k as f64;
    (v * 1e9).round() / 1e9
}

/// Where the questions end: the blocks before `end`, and of block `end` the text before byte
/// `cut` (when there is one). The answers start on a page of their own, so the questions end
/// at the last page break, section break or paragraph that starts a page, before the first
/// formula.
struct Questions {
    end: usize,
    cut: Option<usize>,
}

fn questions(s: &Session) -> Result<Questions, CmdError> {
    let first = formula_lines(s).iter().filter(|at| at.story == StoryRef::Body).filter_map(|at| at.path.0.first().copied()).min();
    let first = first.ok_or_else(|| CmdError::Failed("the document has no formulas".into()))? as usize;
    for i in (0..=first.min(s.doc.body.len().saturating_sub(1))).rev() {
        let Some(Block::Para(para)) = s.doc.body.get(i).map(|b| &**b) else { continue };
        if i < first
            && let Some(cut) = para.text.rfind(PAGE_BREAK)
        {
            return Ok(Questions { end: i, cut: Some(cut) });
        }
        if i < first && para.section.is_some() {
            return Ok(Questions { end: i + 1, cut: None });
        }
        if i > 0 && para.props.page_break_before == Some(true) {
            return Ok(Questions { end: i, cut: None });
        }
    }
    Err(CmdError::Failed("put the answers on a page of their own: there is no page break between the questions and the first formula".into()))
}

/// The questions' blocks, as the document has them now.
fn question_blocks(doc: &Document, q: &Questions) -> Blocks {
    let mut blocks: Blocks = doc.body.iter().take(q.end).cloned().collect();
    if let Some(cut) = q.cut
        && let Some(Block::Para(para)) = doc.body.get(q.end).map(|b| &**b)
        && cut > 0
    {
        let mut para = para.clone();
        let len = para.len();
        if para.delete(cut, len).is_ok() {
            para.section = None;
            blocks.push(para_block(para));
        }
    }
    blocks
}

/// Turns every value field in `blocks` into the text it shows.
fn freeze(blocks: &mut Blocks, depth: usize) {
    if depth > MAX_DEPTH {
        return;
    }
    for block in blocks {
        match Arc::make_mut(block) {
            Block::Para(para) => {
                let width = OBJ.len_utf8();
                let places: Vec<usize> = para.text.match_indices(OBJ).map(|(at, _)| at).collect();
                for at in places.into_iter().rev() {
                    let text = match para.object_at(at) {
                        Some(InlineObject::Field { instr, result, .. }) if value_field_name(instr).is_some() => result.clone(),
                        _ => continue,
                    };
                    let props = para.props_of_char(at).clone();
                    if para.delete(at, at + width).is_ok() {
                        let _ = para.insert_text(at, &text, &props);
                    }
                }
            }
            Block::Table(table) => {
                for cell in table.rows.iter_mut().flat_map(|row| row.cells.iter_mut()) {
                    freeze(&mut cell.blocks, depth + 1);
                }
            }
        }
    }
}

/// The names the value fields in `blocks` show, in their order, each once.
fn shown_fields(blocks: &[Arc<Block>], depth: usize, out: &mut Vec<String>) {
    if depth > MAX_DEPTH {
        return;
    }
    for block in blocks {
        match &**block {
            Block::Para(para) => {
                for o in &para.objects {
                    if let InlineObject::Field { instr, .. } = o
                        && let Some(name) = value_field_name(instr)
                        && !out.contains(&name)
                        && out.len() < MAX_ANSWERS
                    {
                        out.push(name);
                    }
                }
            }
            Block::Table(table) => {
                for cell in table.rows.iter().flat_map(|row| row.cells.iter()) {
                    shown_fields(&cell.blocks, depth + 1, out);
                }
            }
        }
    }
}

/// Why the numbers the sheet has now make no packet, if they don't.
fn unfit(s: &Session) -> Option<String> {
    if let Some(line) = s.formula_issues.iter().find(|l| l.issue.as_ref().is_some_and(|i| !i.warning)) {
        return Some(format!("{}: {}", line.linear, line.issue.as_ref().map(|i| i.message.as_str()).unwrap_or("")));
    }
    if let Some(input) = s.formula_inputs().into_iter().find(|i| i.issue.is_some()) {
        return Some(format!("{}: {}", input.name, input.issue.unwrap_or_default()));
    }
    s.formula_checks().into_iter().find(|c| c.holds != Some(true)).map(|c| c.spec.in_words())
}

/// One packet: its questions with the values as text, and its answers.
struct Packet {
    blocks: Blocks,
    answers: Vec<String>,
}

/// `seed` draws the order of the packet's options (`None`: the sheet's own, packet A). An
/// answer whose question shows options is its letter in the key.
fn packet_of(one: &mut Session, q: &Questions, answers: &[FormulaAnswer], seed: Option<u64>) -> Packet {
    if let Some(seed) = seed {
        set_seed(&mut one.doc, seed);
    }
    update_value_fields(one);
    let mut blocks = question_blocks(&one.doc, q);
    let lettered = with_options(&blocks);
    freeze(&mut blocks, 0);
    let text = |a: &FormulaAnswer| {
        let letter = lettered.contains(&a.name).then(|| one.formula_choices(&a.name).map(|c| letter(c.correct).to_string())).flatten();
        letter.or_else(|| variable_text(one, &a.name)).unwrap_or_else(|| format!("[{}?]", a.name))
    };
    let answers = answers.iter().map(text).collect();
    Packet { blocks, answers }
}

/// The letter of packet `k` (from 0).
fn letter(k: usize) -> char {
    char::from(b'A'.saturating_add(k.min(25) as u8))
}

/// Points every header and footer slot of `sp` that shows a footer at `footer`.
fn with_footer(sp: &mut SectionProps, footer: u32) {
    sp.footers.default = Some(footer);
    sp.footers.first = Some(footer);
    sp.footers.even = Some(footer);
}

/// `formula.packets`: make `count` packets of the sheet (see the module) and open them as a
/// new document, or save them to `path`. The sheet itself is not changed.
pub(super) fn packets(s: &mut Session, v: &Value) -> CmdResult {
    let count = p::u64(v, "count").unwrap_or(3) as usize;
    if !(MIN_PACKETS..=MAX_PACKETS).contains(&count) {
        return Err(CmdError::Params(format!("count: {MIN_PACKETS} to {MAX_PACKETS}")));
    }
    let indonesian = s.prefs.region.as_deref().is_some_and(|r| r.to_ascii_lowercase().starts_with("id"));
    let text = |key: &str, english: &str, local: &str| -> String {
        let given = p::str(v, key).map(clean).unwrap_or_default();
        if !given.is_empty() {
            given
        } else if indonesian {
            local.to_string()
        } else {
            english.to_string()
        }
    };
    let (label, key_title) = (text("label", "Packet", "Paket"), text("keyTitle", "Answer key", "Kunci Jawaban"));

    // A copy to change the numbers in: the open document stays as it is.
    let mut one = Session::new(s.doc.clone());
    one.prefs.region = s.prefs.region.clone();
    // Calculated as the region writes numbers, which a sheet just opened may not be yet.
    recalculate(&mut one);
    let inputs = one.formula_inputs();
    if inputs.is_empty() {
        return Err(CmdError::Failed("the document has no inputs (Formula pane, Inputs)".into()));
    }
    if let Some(why) = unfit(&one) {
        return Err(CmdError::Failed(format!("the sheet's own numbers do not work: {why}")));
    }
    let q = questions(&one)?;
    let mut answers = one.formula_answers();
    if answers.is_empty() {
        // Every variable the answer pages show that is not an input, numbered by its place.
        let mut names = Vec::new();
        shown_fields(one.doc.body.get(q.end..).unwrap_or(&[]), 0, &mut names);
        names.retain(|n| !n.contains(':') && !inputs.iter().any(|i| &i.name == n));
        answers = names.into_iter().enumerate().map(|(i, name)| FormulaAnswer { name, label: (i + 1).to_string(), wrong: Vec::new() }).collect();
    }
    if answers.is_empty() {
        return Err(CmdError::Failed("the document names no answers (formula.answers)".into()));
    }

    let drawn: Vec<(String, Option<(f64, f64, u64)>)> = inputs.iter().map(|i| (i.name.clone(), drawable(&i.spec))).collect();
    if drawn.iter().all(|(_, d)| d.is_none_or(|(_, _, steps)| steps == 0)) {
        return Err(CmdError::Failed("no input has a range to draw from: give the inputs a least and a most value".into()));
    }
    let mut draw = Draw(p::u64(v, "seed").unwrap_or(1));
    // Packet A: the sheet's own numbers.
    let mut seen: Vec<Vec<Option<f64>>> = vec![inputs.iter().map(|i| i.value).collect()];
    let mut made = vec![packet_of(&mut one, &q, &answers, None)];
    for k in 1..count {
        let mut found = false;
        for _ in 0..MAX_TRIES {
            let values: Vec<Option<f64>> = drawn
                .iter()
                .zip(&inputs)
                .map(|((_, d), input)| match d {
                    Some((first, step, steps)) => Some(stepped(*first, *step, draw.upto(*steps))),
                    None => input.value,
                })
                .collect();
            if seen.contains(&values) {
                continue;
            }
            let set = drawn.iter().zip(&values).all(|((name, d), value)| match (d, value) {
                (Some(_), Some(value)) => super::inputs::set_input(&mut one, &json!({"name": name, "value": value})).is_ok(),
                _ => true,
            });
            if set && unfit(&one).is_none() {
                seen.push(values);
                let order = draw.next();
                made.push(packet_of(&mut one, &q, &answers, Some(order)));
                found = true;
                break;
            }
        }
        if !found {
            return Err(CmdError::Failed(format!(
                "no numbers were found for {label} {} that the inputs' limits and the checks accept ({MAX_TRIES} sets tried): widen a limit or make fewer packets",
                letter(k)
            )));
        }
    }

    // The section the questions end in, and the footer the packets' footers start from.
    let end_section = s.doc.body.iter().skip(q.end.saturating_sub(usize::from(q.cut.is_none()))).find_map(|b| match &**b {
        Block::Para(para) => para.section.as_deref().cloned(),
        Block::Table(_) => None,
    });
    let end_section = end_section.unwrap_or_else(|| s.doc.last_section.clone());
    let footer_blocks = end_section.footers.default.and_then(|id| s.doc.parts.get(&id)).map(|part| part.blocks.clone()).unwrap_or_default();
    let mut out = s.doc.clone();
    out.body.clear();
    out.custom_props.retain(|prop| {
        !(prop.name.starts_with(INPUT_PROPERTY)
            || prop.name.starts_with(CHECK_PROPERTY)
            || prop.name.starts_with(ANSWER_PROPERTY)
            || prop.name == SEED_PROPERTY)
    });
    let mut next_id = out.parts.keys().next_back().map_or(1, |k| k.saturating_add(1));
    let footer_style = out.styles.get("Footer").is_some();
    for (k, packet) in made.iter().enumerate() {
        let name = format!("{label} {}", letter(k));
        if next_id == u32::MAX {
            return Err(CmdError::Failed("too many headers and footers".into()));
        }
        let mut mark = Paragraph::with_text(&name, CharProps::default());
        if footer_style {
            mark = mark.styled("Footer");
        }
        mark.props.align = Some(Align::Right);
        let mut blocks = footer_blocks.clone();
        blocks.push(para_block(mark));
        out.parts.insert(next_id, Part { kind: PartKind::Footer, blocks, body: Default::default() });
        let footer = next_id;
        next_id += 1;

        let mut body = packet.blocks.clone();
        // The packet's letter after the title, or on a line of its own above the questions.
        let title = body.iter_mut().find_map(|b| match Arc::make_mut(b) {
            Block::Para(para) if para.props.style.as_deref() == Some("Title") => Some(para),
            _ => None,
        });
        match title {
            Some(para) => {
                let end = para.len();
                let props = para.props_at(end).clone();
                let _ = para.insert_text(end, &format!(" – {name}"), &props);
            }
            None => body.insert(0, para_block(Paragraph::with_text(&name, CharProps { bold: Some(true), ..Default::default() }))),
        }
        for b in &mut body {
            if let Block::Para(para) = Arc::make_mut(b)
                && let Some(sp) = para.section.as_deref_mut()
            {
                with_footer(sp, footer);
            }
        }
        // The packet is a section that starts on a new page.
        if !matches!(body.last().map(|b| &**b), Some(Block::Para(_))) {
            body.push(para_block(Paragraph::new()));
        }
        let mut sp = end_section.clone();
        with_footer(&mut sp, footer);
        sp.start = SectionStart::NextPage;
        if let Some(Block::Para(para)) = body.last_mut().map(Arc::make_mut) {
            para.section = Some(Box::new(sp));
        }
        out.body.extend(body);
    }

    // The key: a row for each answer, a column for each packet.
    let heading = if out.styles.get("Heading1").is_some() {
        Paragraph::with_text(&key_title, CharProps::default()).styled("Heading1")
    } else {
        Paragraph::with_text(&key_title, CharProps { bold: Some(true), ..Default::default() })
    };
    out.body.push(para_block(heading));
    let last = &s.doc.last_section;
    let width = (last.page_w - last.margin_left - last.margin_right).max(72.0);
    let mut table = Table::new(answers.len() + 1, count + 1, width);
    let bold = CharProps { bold: Some(true), ..Default::default() };
    let mut put = |row: usize, col: usize, text: &str, props: &CharProps| {
        if let Some(cell) = table.rows.get_mut(row).and_then(|r| r.cells.get_mut(col)) {
            let width = cell.props.width;
            *cell = Cell::with_text(text);
            cell.props.width = width;
            if let Some(Block::Para(para)) = cell.blocks.first_mut().map(Arc::make_mut) {
                *para = Paragraph::with_text(text, props.clone());
                para.props.align = Some(Align::Center);
            }
        }
    };
    put(0, 0, "No.", &bold);
    for k in 0..count {
        put(0, k + 1, &format!("{label} {}", letter(k)), &bold);
    }
    for (row, answer) in answers.iter().enumerate() {
        put(row + 1, 0, &answer.label, &CharProps::default());
        for (k, packet) in made.iter().enumerate() {
            put(row + 1, k + 1, packet.answers.get(row).map(String::as_str).unwrap_or(""), &CharProps::default());
        }
    }
    out.body.push(Arc::new(Block::Table(table)));
    out.body.push(para_block(Paragraph::new()));
    out.last_section.start = SectionStart::NextPage;
    // The key's own footer: without one its page would carry the last packet's.
    if next_id == u32::MAX {
        return Err(CmdError::Failed("too many headers and footers".into()));
    }
    let mut mark = Paragraph::with_text(&key_title, CharProps::default());
    if footer_style {
        mark = mark.styled("Footer");
    }
    mark.props.align = Some(Align::Right);
    let key_footer = s.doc.last_section.footers.default.and_then(|id| s.doc.parts.get(&id)).map(|part| part.blocks.clone()).unwrap_or_default();
    let blocks = key_footer.into_iter().chain(std::iter::once(para_block(mark))).collect();
    out.parts.insert(next_id, Part { kind: PartKind::Footer, blocks, body: Default::default() });
    with_footer(&mut out.last_section, next_id);
    out.ensure_nonempty();

    let result = json!({"packets": count, "answers": answers.len()});
    if let Some(path) = p::str(v, "path") {
        crate::io::save_path(std::path::Path::new(path), &out).map_err(CmdError::Failed)?;
        return Ok(result);
    }
    s.add_document(out);
    s.dirty = true;
    Ok(result)
}
