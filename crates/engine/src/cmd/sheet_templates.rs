//! Problem-sheet templates (File › New): documents made to be filled in, whose numbers are
//! inputs of the Formula pane ([`super::equation::inputs`]). They are embedded when the app is
//! built, from the `templates/` folder of the support repository (`build.rs`); a build without
//! that folder has none.
//!
//! `file.listSheets` names them; `file.newSheet` makes a new document from one. A sheet is an
//! ordinary .docx, read the way any file is, so nothing here trusts it more than a file opened
//! from disk.

use serde_json::{Value, json};
use warkah_doc::Document;

use super::sel_result;
use crate::{CmdError, CmdResult, CommandSpec, Session, p};

include!(concat!(env!("OUT_DIR"), "/sheet_templates.rs"));

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("file.listSheets", "Problem Sheets", "File › New", |_, _| Ok(json!({"sheets": names()}))).params(r#"{} → {"sheets": [name]}"#).pure(),
        CommandSpec::new("file.newSheet", "New Problem Sheet", "File › New", new_sheet).params(
            r#"{"name": string (one of file.listSheets), "replaceBlank"?: bool (take the place of an untouched blank document instead of opening beside it)}"#,
        ),
    ]
}

/// The sheets' names, in their order.
pub fn names() -> Vec<&'static str> {
    SHEET_TEMPLATES.iter().map(|(name, _)| *name).collect()
}

/// The document of the sheet named `name` (exactly, or but for letter case) among `sheets`.
pub fn sheet(sheets: &[(&str, &[u8])], name: &str) -> Result<Document, CmdError> {
    let name = name.trim();
    let found = sheets.iter().find(|(n, _)| *n == name).or_else(|| sheets.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)));
    let (_, bytes) = found.ok_or_else(|| CmdError::Params(format!("no problem sheet is named {name:?} (file.listSheets names them)")))?;
    warkah_docx::read(bytes).map_err(|e| CmdError::Failed(format!("the problem sheet {name:?} can't be read: {e}")))
}

/// Opens `doc` as a new document, as a template does: beside the open one, or in its place when
/// that one is an untouched blank and `replace_blank` says so.
pub fn open(s: &mut Session, doc: Document, replace_blank: bool) {
    if replace_blank && s.used_because().is_none() {
        s.set_document(doc);
    } else {
        s.add_document(doc);
    }
    // The values in its text as its formulas give them here (the region's decimal separator).
    super::equation::formula::refresh_value_fields(s);
    s.dirty = true;
}

fn new_sheet(s: &mut Session, v: &Value) -> CmdResult {
    let doc = sheet(SHEET_TEMPLATES, p::req_str(v, "name")?)?;
    open(s, doc, p::bool(v, "replaceBlank") == Some(true));
    sel_result(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use warkah_doc::StoryRef;

    /// A sheet with one input, as a file.
    fn sample() -> Vec<u8> {
        let mut s = Session::new(Document::new());
        s.run("text.insert", &json!({"text": "How much is it? "})).unwrap();
        s.run("formula.insertValue", &json!({"name": "y"})).unwrap();
        s.run("text.newParagraph", &json!({})).unwrap();
        s.run("insert.formula", &json!({})).unwrap();
        for line in ["x:=2", "y:=x·3"] {
            s.run("equation.type", &json!({"text": line})).unwrap();
            s.run("equation.enter", &json!({})).unwrap();
        }
        s.run("equation.enter", &json!({})).unwrap();
        s.run("formula.input", &json!({"name": "x", "min": 1, "max": 9})).unwrap();
        warkah_docx::write(&s.doc).unwrap()
    }

    /// A sheet is found by its name, opens as a new document with its inputs, takes the place
    /// of an untouched blank document only when asked, and a name that is none is refused.
    #[test]
    fn a_sheet_opens_as_a_new_document_with_its_inputs() {
        let bytes = sample();
        let sheets: [(&str, &[u8]); 2] = [("Latihan Satu", &bytes), ("Rusak", b"not a document")];
        assert!(sheet(&sheets, "Tidak Ada").unwrap_err().to_string().contains("no problem sheet"));
        assert!(sheet(&sheets, "Rusak").unwrap_err().to_string().contains("can't be read"));
        let doc = sheet(&sheets, " latihan satu ").unwrap();

        let mut s = Session::new(Document::new());
        open(&mut s, doc.clone(), true);
        assert_eq!(s.documents().len(), 1, "in the blank document's place");
        assert_eq!(s.formula_inputs().iter().map(|i| (i.name.as_str(), i.value)).collect::<Vec<_>>(), [("x", Some(2.0))]);
        assert!(s.doc.plain_text(StoryRef::Body).starts_with("How much is it? 6"));
        s.run("formula.setInput", &json!({"name": "x", "value": 4})).unwrap();
        assert!(s.doc.plain_text(StoryRef::Body).starts_with("How much is it? 12"));
        // Beside a document in use, and beside a blank one when not asked to replace it.
        open(&mut s, doc.clone(), true);
        assert_eq!(s.documents().len(), 2);
        let mut s = Session::new(Document::new());
        open(&mut s, doc, false);
        assert_eq!(s.documents().len(), 2);
    }

    /// Every sheet this build embeds reads, has inputs, and passes its own checks; the
    /// commands list them and open them. A build without the support folder embeds none.
    #[test]
    fn the_embedded_sheets_open_and_pass_their_checks() {
        let mut s = Session::new(Document::new());
        let listed = s.run("file.listSheets", &json!({})).unwrap();
        assert_eq!(listed["sheets"].as_array().unwrap().len(), SHEET_TEMPLATES.len());
        assert!(s.run("file.newSheet", &json!({"name": "no such sheet"})).is_err());
        assert!(s.run("file.newSheet", &json!({})).is_err());
        for name in names() {
            let mut s = Session::new(Document::new());
            s.run("file.newSheet", &json!({"name": name, "replaceBlank": true})).unwrap();
            assert!(!s.formula_inputs().is_empty(), "{name} has inputs");
            assert!(s.formula_inputs().iter().all(|i| i.issue.is_none()), "{name}: {:?}", s.formula_inputs());
            assert!(s.formula_checks().iter().all(|c| c.holds == Some(true)), "{name}: {:?}", s.formula_checks());
            assert!(!s.doc.plain_text(StoryRef::Body).contains("?]"), "{name}: a value nothing defines");
        }
    }
}
