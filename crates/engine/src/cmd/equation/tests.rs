use super::*;
use crate::Session;
use warkah_doc::Document;

fn session() -> Session {
    let mut s = Session::new(Document::new());
    s.run("document.setText", &json!({"text": ""})).unwrap();
    s
}

fn linear(s: &Session) -> String {
    s.math.as_ref().and_then(|m| s.doc.para_at(&m.at).and_then(|p| p.object_at(m.at.off))).map(|o| o.plain_text().to_string()).unwrap_or_default()
}

#[test]
fn type_an_equation_like_word() {
    let mut s = session();
    s.run("insert.equation", &json!({})).unwrap();
    assert!(s.math.is_some(), "editing the new equation");
    // An empty line gives a display equation.
    assert!(matches!(s.doc.para_at(&s.math.as_ref().unwrap().at).unwrap().object_at(0), Some(InlineObject::Equation { display: true, .. })));
    for t in ["x", "=", "(-b\\pm", " ", "\\sqrt", " ", "(b^2-4ac))/2a", " "] {
        s.run("equation.type", &json!({"text": t})).unwrap();
    }
    assert_eq!(linear(&s), "x=(-b±√(b^2-4ac))/2a");
    let nodes = nodes_of(&s, &s.math.as_ref().unwrap().at).unwrap();
    assert!(matches!(nodes.get(1), Some(MNode::Frac { .. })), "{nodes:#?}");
    // One undo step for the typing.
    s.run("equation.exit", &json!({})).unwrap();
    s.run("edit.undo", &json!({})).unwrap();
    assert!(linear(&s).is_empty());
}

#[test]
fn structures_symbols_and_navigation() {
    let mut s = session();
    s.run("equation.insertStructure", &json!({"id": "frac.stacked"})).unwrap();
    s.run("equation.type", &json!({"text": "1"})).unwrap();
    s.run("equation.move", &json!({"dir": "down"})).unwrap();
    s.run("equation.insertSymbol", &json!({"char": "π"})).unwrap();
    assert_eq!(linear(&s), "1/π");
    s.run("equation.move", &json!({"dir": "right"})).unwrap();
    s.run("equation.insertStructure", &json!({"id": "nary.sumLimits"})).unwrap();
    s.run("equation.type", &json!({"text": "k=1"})).unwrap();
    s.run("equation.move", &json!({"dir": "next"})).unwrap();
    s.run("equation.type", &json!({"text": "n"})).unwrap();
    s.run("equation.move", &json!({"dir": "next"})).unwrap();
    s.run("equation.type", &json!({"text": "k"})).unwrap();
    assert_eq!(linear(&s), "1/π∑_(k=1)^n▒k");
    let r = s.run("equation.get", &json!({})).unwrap();
    assert!(r["latex"].as_str().unwrap().contains("\\sum"));
    // Moving right past the end leaves the equation.
    for _ in 0..20 {
        if s.math.is_none() {
            break;
        }
        let _ = s.run("equation.move", &json!({"dir": "right"}));
    }
    assert!(s.math.is_none());
}

#[test]
fn numbering_conversion_and_display() {
    let mut s = session();
    s.run("insert.equation", &json!({"linear": "E=mc^2"})).unwrap();
    s.run("equation.type", &json!({"text": "#(1)"})).unwrap();
    s.run("equation.enter", &json!({})).unwrap();
    assert_eq!(linear(&s), "E=mc^2#(1)");
    s.run("equation.number", &json!({"value": false})).unwrap();
    assert_eq!(linear(&s), "E=mc^2");
    s.run("equation.number", &json!({})).unwrap();
    assert_eq!(linear(&s), "E=mc^2#");
    s.run("equation.convert", &json!({"to": "linear"})).unwrap();
    s.run("equation.convert", &json!({"to": "professional"})).unwrap();
    assert_eq!(linear(&s), "E=mc^2#");
    s.run("equation.display", &json!({"value": false})).unwrap();
    let r = s.run("equation.get", &json!({})).unwrap();
    assert_eq!(r["display"], false);
    // LaTeX input.
    s.run("equation.set", &json!({"latex": "\\frac{a}{b}"})).unwrap();
    assert_eq!(linear(&s), "a/b");
    // Backspacing an equation empty, then once more, removes it.
    let mut n = 0;
    while s.math.is_some() && n < 50 {
        s.run("equation.backspace", &json!({})).unwrap();
        n += 1;
    }
    assert!(s.math.is_none());
    assert_eq!(s.doc.para_at(&s.sel.focus).unwrap().objects.len(), 0);
}

#[test]
fn gallery_lists_everything() {
    let mut s = session();
    let g = s.run("equation.gallery", &json!({})).unwrap();
    assert_eq!(g["structures"].as_array().unwrap().len(), 11);
    assert!(g["symbols"].as_array().unwrap().len() >= 8);
    for b in crate::math_gallery::BUILT_INS {
        let mut s = session();
        s.run("insert.equation", &json!({"builtin": b.0, "edit": false})).unwrap();
    }
}

/// A session on a DOCX whose only paragraph is `<m:oMath>{math}</m:oMath>`.
fn imported(math: &str) -> Session {
    use std::io::Write;
    let w = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    let m = "http://schemas.openxmlformats.org/officeDocument/2006/math";
    let parts = [
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.to_string(),
        ),
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#.to_string(),
        ),
        ("word/document.xml", format!(r#"<w:document xmlns:w="{w}" xmlns:m="{m}"><w:body><w:p><m:oMath>{math}</m:oMath></w:p><w:sectPr/></w:body></w:document>"#)),
    ];
    let mut zw = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, xml) in parts {
        zw.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zw.write_all(xml.as_bytes()).unwrap();
    }
    let bytes = zw.finish().unwrap().into_inner();
    let mut s = Session::new(warkah_docx::read(&bytes).unwrap());
    s.run("equation.edit", &json!({})).unwrap();
    s
}

fn document_xml(s: &Session) -> String {
    use std::io::Read;
    let bytes = warkah_docx::write(&s.doc).unwrap();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    z.by_name("word/document.xml").unwrap().read_to_string(&mut xml).unwrap();
    xml
}

#[test]
fn removing_numbers_keeps_every_row() {
    // #444: a numbered two-row array lost its second row when its numbers were removed.
    for numbered in ["█(a#(1)@b#(2))", "█(a@b#(2))"] {
        let mut s = session();
        s.run("insert.equation", &json!({"linear": numbered})).unwrap();
        s.run("equation.number", &json!({"value": false})).unwrap();
        assert_eq!(linear(&s), "█(a@b)", "{numbered}");
        let mut back = Session::new(warkah_docx::read(&warkah_docx::write(&s.doc).unwrap()).unwrap());
        assert_eq!(back.run("equation.get", &json!({})).unwrap()["linear"], "█(a@b)", "{numbered} after save and reopen");
        s.run("edit.undo", &json!({})).unwrap();
        assert_eq!(linear(&s), numbered, "Undo restores the numbers");
    }
    // A single numbered row stands alone again.
    let mut s = session();
    s.run("insert.equation", &json!({"linear": "a#(1)"})).unwrap();
    s.run("equation.number", &json!({"value": false})).unwrap();
    assert_eq!(linear(&s), "a");
}

#[test]
fn colour_survives_save_and_reopen() {
    // #1467: a coloured equation came back black after saving and reopening.
    let mut s = session();
    s.run("insert.equation", &json!({"linear": "(a+b)/c"})).unwrap();
    s.run("equation.exit", &json!({})).unwrap();
    s.run("select.all", &json!({})).unwrap();
    s.run("format.color", &json!({"color": "C00000"})).unwrap();
    assert!(document_xml(&s).contains(r#"<w:color w:val="C00000"/></w:rPr><m:t"#), "the math runs carry the colour");
    let mut back = Session::new(warkah_docx::read(&warkah_docx::write(&s.doc).unwrap()).unwrap());
    back.run("equation.edit", &json!({})).unwrap();
    let at = back.math.as_ref().unwrap().at.clone();
    let p = back.doc.para_at(&at).unwrap();
    let (_, props) = p.run_ranges().find(|(r, _)| r.contains(&at.off)).unwrap();
    assert_eq!(props.color, Some(warkah_doc::props::TextColor::Rgb(warkah_doc::props::Rgb(0xC0, 0, 0))), "the equation's colour is back");
    let Some(InlineObject::Equation { math, .. }) = p.object_at(at.off) else { panic!() };
    let mut nodes = math.nodes.clone();
    let mut runs = 0;
    warkah_doc::math_edit::each_run_mut(&mut nodes, &mut |r| {
        runs += 1;
        assert_eq!(r.color, None, "the colour is the equation's, not stuck on each run");
    });
    assert!(runs > 0);
    // Automatic again: no colour written.
    back.run("select.all", &json!({})).unwrap();
    back.run("format.color", &json!({"color": "auto"})).unwrap();
    assert!(!document_xml(&back).contains("C00000"));
}

#[test]
fn imported_colour_keeps_source_omml_until_recoloured() {
    // #1467: lifting a Word equation's colour must not drop the OMML the model can't hold.
    let r = r#"<w:rPr><w:color w:val="FF0000"/></w:rPr>"#;
    let ctrl = r#"<m:ctrlPr><w:rPr><w:color w:val="00FF00"/></w:rPr></m:ctrlPr>"#;
    let mut s =
        imported(&format!("<m:f><m:fPr>{ctrl}</m:fPr><m:num><m:r>{r}<m:t>a</m:t></m:r></m:num><m:den><m:r>{r}<m:t>b</m:t></m:r></m:den></m:f>"));
    assert!(document_xml(&s).contains("00FF00"), "untouched: source OMML written back");
    s.run("select.all", &json!({})).unwrap();
    s.run("format.color", &json!({"color": "0000FF"})).unwrap();
    let xml = document_xml(&s);
    assert!(xml.contains("0000FF") && !xml.contains("FF0000"), "recoloured: runs rewritten");
}

#[test]
fn navigation_keeps_imported_omml() {
    // #446: a Left move without any change dropped the fraction's imported control colour.
    let red = r#"<m:f><m:fPr><m:ctrlPr><w:rPr><w:color w:val="FF0000"/></w:rPr></m:ctrlPr></m:fPr><m:num><m:r><m:t>a</m:t></m:r></m:num><m:den><m:r><m:t>b</m:t></m:r></m:den></m:f>"#;
    let mut s = imported(red);
    s.run("equation.move", &json!({"dir": "left"})).unwrap();
    assert!(document_xml(&s).contains(r#"w:val="FF0000""#), "the control colour survives navigation");
    // A genuine edit still writes the new content.
    s.run("equation.type", &json!({"text": "x"})).unwrap();
    assert_eq!(linear(&s), "a/bx");
    assert!(document_xml(&s).contains(">bx<"));
}

/// A Left move that builds up `a/b` makes the document dirty, advances layout and IME revisions,
/// reports a classified transformed change, and Undo restores the literal run; plain navigation
/// leaves no undo step.
#[test]
fn navigation_build_up_is_an_undoable_edit() {
    // #447: building `a/b` up on a Left move left the document clean and Undo did nothing.
    let mut s = imported("<m:r><m:t>a/b</m:t></m:r>");
    assert!(!s.dirty);
    let layout_rev = s.rev();
    let ime_rev = revision(&mut s);
    s.run("equation.move", &json!({"dir": "left"})).unwrap();
    // Every command replaces the last outcome; sample the edit before the read-only query.
    let outcome = s.ime_edit_outcome();
    assert_eq!(s.run("equation.get", &json!({})).unwrap()["latex"], "\\frac{a}{b}");
    assert!(s.dirty, "build-up marks the document dirty");
    assert!(s.rev() > layout_rev, "build-up refreshes the layout revision");
    assert!(outcome.classified && outcome.content_changed && outcome.state_changed && outcome.transformed, "{outcome:?}");
    assert!(revision(&mut s) > ime_rev, "build-up advances the unavailable IME revision");
    s.run("edit.undo", &json!({})).unwrap();
    s.run("equation.edit", &json!({})).unwrap();
    assert_eq!(s.run("equation.get", &json!({})).unwrap()["latex"], "a/b", "Undo restores the plain run");
    // Plain navigation is no edit.
    let mut s = imported("<m:r><m:t>abc</m:t></m:r>");
    s.run("equation.move", &json!({"dir": "left"})).unwrap();
    assert!(!s.dirty);
    assert_eq!(s.undo_depth(), 0);
}

#[test]
fn latex_text_keeps_its_spaces() {
    // #448: `\text{for all x}` came out as `forallx`.
    for (tex, want) in
        [("\\text{for all x}", "\\text{for all x}"), ("\\text{a b}", "\\text{a b}"), ("\\text{ab}", "\\text{ab}"), ("x + y", "x+y"), ("x+y", "x+y")]
    {
        let mut s = session();
        s.run("insert.equation", &json!({"latex": tex})).unwrap();
        assert_eq!(s.run("equation.get", &json!({})).unwrap()["latex"], want, "{tex}");
    }
}

#[test]
fn typed_multi_letter_scripts_stay_whole() {
    // #1609, Word for Mac 16.113.4: `V_dd` + Space leaves "dd" entirely in the subscript.
    for typed in ["V_dd", "V_(dd)"] {
        let mut s = session();
        s.run("insert.equation", &json!({})).unwrap();
        s.run("equation.type", &json!({"text": typed})).unwrap();
        s.run("equation.type", &json!({"text": " "})).unwrap();
        let nodes = nodes_of(&s, &s.math.as_ref().unwrap().at).unwrap();
        assert_eq!(nodes.len(), 1, "{typed}: {nodes:#?}");
        assert!(matches!(&nodes[0], MNode::Script { sub, .. } if matches!(sub.as_slice(), [MNode::Run(r)] if r.text == "dd")), "{typed}: {nodes:#?}");
    }
    let mut s = session();
    s.run("insert.equation", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "x^ab "})).unwrap();
    let nodes = nodes_of(&s, &s.math.as_ref().unwrap().at).unwrap();
    assert!(matches!(&nodes[0], MNode::Script { sup, .. } if matches!(sup.as_slice(), [MNode::Run(r)] if r.text == "ab")), "{nodes:#?}");
}

#[test]
fn a_built_script_keeps_the_letter_typed_after_it() {
    // #1609 review: `x_i y ` built x_{iy}: the letter after a script is its own item.
    let mut s = session();
    s.run("insert.equation", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "x_i y "})).unwrap();
    let nodes = nodes_of(&s, &s.math.as_ref().unwrap().at).unwrap();
    assert_eq!(nodes.len(), 2, "{nodes:#?}");
    assert!(matches!(&nodes[0], MNode::Script { sub, .. } if matches!(sub.as_slice(), [MNode::Run(r)] if r.text == "i")), "{nodes:#?}");
    assert!(matches!(&nodes[1], MNode::Run(r) if r.text.trim() == "y"), "{nodes:#?}");
    let mut s = session();
    s.run("insert.equation", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "a_i b_j "})).unwrap();
    let nodes = nodes_of(&s, &s.math.as_ref().unwrap().at).unwrap();
    let subs: Vec<&str> = nodes
        .iter()
        .filter_map(|n| match n {
            MNode::Script { sub, .. } => match sub.as_slice() {
                [MNode::Run(r)] => Some(r.text.as_str()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(subs, ["i", "j"], "{nodes:#?}");
    assert!(nodes.iter().all(|n| matches!(n, MNode::Script { .. }) || matches!(n, MNode::Run(r) if r.text.trim().is_empty())), "{nodes:#?}");
}

/// Returns the session's current IME state revision, allocating a new one when the caret state changed.
fn revision(s: &mut Session) -> u64 {
    s.ime_state_revision().expect("an IME state revision")
}

/// Clears the stored node tree of the equation currently being edited, leaving its linear text
/// and lazy state in place.
fn clear_nodes(s: &mut Session) {
    let at = s.math.as_ref().expect("editing").at.clone();
    if let Some(InlineObject::Equation { math, .. }) = s.doc.para_mut(at.story, &at.path).expect("paragraph").object_at_mut(at.off) {
        math.nodes.clear();
    }
}

/// Backspace at the start of an equation is classified with no content or state change,
/// allocates no revision and leaves the linear text intact.
#[test]
fn equation_backspace_at_start_is_a_classified_noop() {
    let mut s = session();
    s.run("insert.equation", &json!({"linear": "x+y"})).unwrap();
    s.run("equation.move", &json!({"dir": "home"})).unwrap();
    let before = revision(&mut s);
    s.run("equation.backspace", &json!({})).unwrap();
    let outcome = s.ime_edit_outcome();
    assert!(outcome.classified);
    assert!(!outcome.content_changed && !outcome.state_changed, "{outcome:?}");
    assert_eq!(revision(&mut s), before, "a no-op allocates no revision");
    assert_eq!(linear(&s), "x+y");
}

/// Materializing an imported equation's lazy nodes is a state change only: the outcome is
/// classified, content is unchanged, and the revision advances.
#[test]
fn lazy_normalization_is_state_not_content() {
    let mut s = session();
    s.run("insert.equation", &json!({"linear": "x+1"})).unwrap();
    clear_nodes(&mut s);
    // Editing parses the local tree but leaves the stored equation lazy.
    s.run("equation.edit", &json!({})).unwrap();
    s.run("equation.move", &json!({"dir": "home"})).unwrap();
    let before = revision(&mut s);
    s.run("equation.backspace", &json!({})).unwrap();
    let outcome = s.ime_edit_outcome();
    assert!(outcome.classified);
    assert!(!outcome.content_changed, "the normalized tree was already logical content");
    assert!(outcome.state_changed, "materializing the cached nodes is a state change");
    assert!(revision(&mut s) > before, "state changes advance the revision");
}

/// Empty typing is a classified no-op in built-up and linear form, without a new revision.
#[test]
fn empty_equation_type_is_a_classified_noop_in_both_modes() {
    let mut s = session();
    s.run("insert.equation", &json!({"linear": "x"})).unwrap();
    let before = revision(&mut s);
    s.run("equation.type", &json!({"text": ""})).unwrap();
    assert!(s.ime_edit_outcome().classified);
    assert!(!s.ime_edit_outcome().content_changed && !s.ime_edit_outcome().state_changed);
    assert_eq!(revision(&mut s), before, "built-up empty type is a no-op");
    s.run("equation.convert", &json!({"to": "linear"})).unwrap();
    let before = revision(&mut s);
    s.run("equation.type", &json!({"text": ""})).unwrap();
    assert!(!s.ime_edit_outcome().content_changed && !s.ime_edit_outcome().state_changed);
    assert_eq!(revision(&mut s), before, "linear empty type is a no-op");
}

/// Typing `a/b ` or `\alpha ` reports both a content change and a transformed automatic rewrite.
#[test]
fn automatic_equation_rewrites_are_transformed() {
    for text in ["a/b ", "\\alpha "] {
        let mut s = session();
        s.run("insert.equation", &json!({})).unwrap();
        s.run("equation.type", &json!({"text": text})).unwrap();
        let outcome = s.ime_edit_outcome();
        assert!(outcome.content_changed, "{text}: {outcome:?}");
        assert!(outcome.transformed, "{text}: {outcome:?}");
    }
}

/// Justification and display changes advance the revision and report a state, not content,
/// change.
#[test]
fn equation_style_changes_are_state_changes_without_content() {
    let mut s = session();
    s.run("insert.equation", &json!({"linear": "x"})).unwrap();
    let before = revision(&mut s);
    s.run("equation.justify", &json!({"jc": "left"})).unwrap();
    let outcome = s.ime_edit_outcome();
    assert!(outcome.classified && outcome.state_changed && !outcome.content_changed, "{outcome:?}");
    assert!(revision(&mut s) > before);
    let before = revision(&mut s);
    s.run("equation.display", &json!({"value": false})).unwrap();
    assert!(s.ime_edit_outcome().state_changed && !s.ime_edit_outcome().content_changed);
    assert!(revision(&mut s) > before);
}

/// Converting every equation reports one classified effect that merges their content and state
/// changes.
#[test]
fn convert_all_merges_every_equations_effect() {
    let mut s = session();
    s.run("document.setText", &json!({"text": "\r"})).unwrap();
    s.run("insert.equation", &json!({"linear": "a/b"})).unwrap();
    s.run("equation.convert", &json!({"to": "linear"})).unwrap();
    s.run("equation.exit", &json!({})).unwrap();
    s.run("caret.docEnd", &json!({})).unwrap();
    s.run("insert.equation", &json!({"linear": "c/d"})).unwrap();
    s.run("equation.exit", &json!({})).unwrap();
    s.run("equation.convert", &json!({"to": "professional", "all": true})).unwrap();
    let outcome = s.ime_edit_outcome();
    assert!(outcome.classified && outcome.content_changed && outcome.state_changed, "{outcome:?}");
}

/// A bounded deletion around the caret removes the requested units in one undo step and reports
/// a content change.
#[test]
fn equation_delete_surrounding_is_one_transaction_and_one_undo_step() {
    let mut s = session();
    s.run("insert.equation", &json!({"linear": "abcd"})).unwrap();
    let depth = s.undo_depth();
    s.run("equation.deleteSurrounding", &json!({"before": 2, "after": 0})).unwrap();
    assert_eq!(linear(&s), "ab");
    assert_eq!(s.undo_depth(), depth + 1, "one undo step, not one per unit");
    assert!(s.ime_edit_outcome().classified && s.ime_edit_outcome().content_changed);
}

/// An impossible bounded deletion applies no prefix, adds no undo step, keeps the session and
/// caret, and leaves no classified outcome.
#[test]
fn equation_delete_surrounding_refuses_partial_progress() {
    let mut s = session();
    s.run("insert.equation", &json!({"linear": "ab"})).unwrap();
    let session_token = s.math.as_ref().unwrap().session;
    let at = s.math.as_ref().unwrap().at.clone();
    let depth = s.undo_depth();
    let err = s.run("equation.deleteSurrounding", &json!({"before": 3, "after": 0})).unwrap_err();
    assert!(err.to_string().contains("cannot delete"), "{err}");
    assert_eq!(linear(&s), "ab", "the whole request is refused, no prefix applied");
    assert_eq!(s.undo_depth(), depth, "no undo step for a refused transaction");
    let m = s.math.as_ref().expect("still editing");
    assert_eq!(m.session, session_token);
    assert_eq!(m.at, at);
    assert!(!s.ime_edit_outcome().classified, "a refusal has no outcome");
    assert_eq!(s.last_command.as_ref().map(|(id, _)| id.as_str()), Some("equation.deleteSurrounding"), "only the pre-dispatch Repeat record remains");
}

/// Zero or oversized counts and deletions from an empty equation are refused without mutation;
/// exactly deleting all text leaves the empty equation object.
#[test]
fn equation_delete_surrounding_bounds_and_empty_equations() {
    let mut s = session();
    s.run("insert.equation", &json!({})).unwrap();
    assert!(s.run("equation.deleteSurrounding", &json!({"before": 0, "after": 0})).is_err(), "zero counts are refused");
    assert!(s.run("equation.deleteSurrounding", &json!({"before": 1, "after": 0})).is_err(), "an empty equation refuses");
    assert!(s.math.is_some(), "the empty equation object stays");
    s.run("equation.type", &json!({"text": "a"})).unwrap();
    let depth = s.undo_depth();
    assert!(s.run("equation.deleteSurrounding", &json!({"before": 65, "after": 0})).is_err());
    assert!(s.run("equation.deleteSurrounding", &json!({"before": 0, "after": 65})).is_err());
    assert_eq!(linear(&s), "a");
    assert_eq!(s.undo_depth(), depth);
    s.run("equation.deleteSurrounding", &json!({"before": 1, "after": 0})).unwrap();
    assert_eq!(linear(&s), "", "exactly deleting the last unit leaves the equation object");
    assert!(s.math.is_some());
}

/// A forward deletion that would only step into another argument is refused whole, leaving the
/// text and undo depth unchanged (the caret is not asserted here).
#[test]
fn equation_delete_surrounding_refuses_a_caret_only_step() {
    let mut s = session();
    s.run("insert.equation", &json!({"latex": "\\frac{a}{b}"})).unwrap();
    // At the end of the numerator a forward delete only steps into the denominator: the
    // tree does not change, so a request that would report progress is refused whole.
    s.math.as_mut().expect("editing").pos = MathPos { path: vec![(0, 0)], off: 1 };
    let before = linear(&s);
    let depth = s.undo_depth();
    let err = s.run("equation.deleteSurrounding", &json!({"before": 0, "after": 1})).unwrap_err();
    assert!(err.to_string().contains("no progress"), "{err}");
    assert_eq!(linear(&s), before);
    assert_eq!(s.undo_depth(), depth);
}

/// A deletion that really erases on one side cannot buy a caret-only step on the other:
/// the mixed request is refused whole, so a following IME commit cannot land in the
/// argument the platform never asked about.
#[test]
fn equation_delete_surrounding_refuses_a_mixed_caret_only_step() {
    let mut s = session();
    s.run("insert.equation", &json!({"latex": "\\frac{a}{b}"})).unwrap();
    // At the end of the numerator. `before: 1` erases `a`, but `after: 1` would only step
    // into the denominator (the report's mixed-direction reproducer).
    s.math.as_mut().expect("editing").pos = MathPos { path: vec![(0, 0)], off: 1 };
    let before = linear(&s);
    let pos = s.math.as_ref().expect("editing").pos.clone();
    let depth = s.undo_depth();
    let err = s.run("equation.deleteSurrounding", &json!({"before": 1, "after": 1})).unwrap_err();
    assert!(err.to_string().contains("no progress"), "{err}");
    assert_eq!(linear(&s), before, "the successful-looking prefix is not applied");
    assert_eq!(s.undo_depth(), depth, "no undo step for a refused mixed request");
    assert_eq!(s.math.as_ref().expect("editing").pos, pos, "the caret stays where the request found it");
}

/// Typing more than the cap inserts exactly `MAX_EQUATION_TYPE_CHARS` characters in both linear
/// and built-up form.
#[test]
fn equation_type_caps_linear_and_built_up_input() {
    for linear_mode in [false, true] {
        let mut s = session();
        s.run("insert.equation", &json!({})).unwrap();
        if linear_mode {
            s.run("equation.convert", &json!({"to": "linear"})).unwrap();
        }
        let text = "a".repeat(crate::MAX_EQUATION_TYPE_CHARS + 5);
        s.run("equation.type", &json!({"text": text})).unwrap();
        assert_eq!(linear(&s).chars().count(), crate::MAX_EQUATION_TYPE_CHARS, "linear={linear_mode}");
    }
}

/// Deleting one character forward removes it and moves the math caret to the start of the
/// remaining text.
#[test]
fn equation_delete_surrounding_moves_the_caret_for_a_one_step_delete() {
    let mut s = session();
    s.run("insert.equation", &json!({"linear": "abc"})).unwrap();
    s.run("equation.move", &json!({"dir": "home"})).unwrap();
    s.run("equation.deleteSurrounding", &json!({"after": 1, "before": 0})).unwrap();
    assert_eq!(linear(&s), "bc");
    assert_eq!(s.math.as_ref().unwrap().pos, MathPos::new(Vec::new(), 0));
}

/// The n-ary operator in the equation, with its limits (shown or not) and operand as text.
fn nary_of(s: &Session) -> Option<(char, Option<String>, Option<String>, String)> {
    nodes_of(s, &s.math.as_ref()?.at)?.iter().find_map(|n| match n {
        MNode::Nary { chr, sub_hide, sup_hide, sub, sup, e, .. } => {
            Some((*chr, (!sub_hide).then(|| to_linear(sub)), (!sup_hide).then(|| to_linear(sup)), to_linear(e)))
        }
        _ => None,
    })
}

#[test]
fn an_autocorrected_operator_waits_for_its_limits() {
    // #4917: as in Word, `\int` + Space gives a ∫ that `_x^y` then Space decorates; the
    // operand typed next goes inside the operator.
    let typed = |keys: &[&str]| {
        let mut s = session();
        s.run("insert.equation", &json!({})).unwrap();
        for t in keys {
            s.run("equation.type", &json!({"text": t})).unwrap();
        }
        s
    };
    let s = typed(&[r"\int", " "]);
    assert_eq!(linear(&s), "∫", "the operator waits, not yet built");
    assert!(nary_of(&s).is_none());
    let s = typed(&[r"\int", " ", "_x^y", " ", "f"]);
    assert_eq!(nary_of(&s), Some(('∫', Some("x".into()), Some("y".into()), "f".into())));
    let s = typed(&[r"\sum", " ", "_(k=1)^n", " ", "k"]);
    assert_eq!(nary_of(&s), Some(('∑', Some("k=1".into()), Some("n".into()), "k".into())));
    // Only a lower limit.
    let s = typed(&[r"\prod", " ", "_i", " ", "a"]);
    assert_eq!(nary_of(&s), Some(('∏', Some("i".into()), None, "a".into())));
    // Space alone builds it without limits, the caret in its operand.
    let s = typed(&[r"\int", " ", " ", "x"]);
    assert_eq!(nary_of(&s), Some(('∫', None, None, "x".into())));
    // Typing the operand straight after it, as before.
    let s = typed(&[r"\int", " ", "x", " "]);
    assert_eq!(nary_of(&s), Some(('∫', None, None, "x".into())));
    // Enter builds the operator and leaves the caret after it; Right builds it and, at the
    // equation's end, leaves the equation, both as before.
    let mut s = typed(&[r"\int", " ", "_0^1"]);
    s.run("equation.enter", &json!({})).unwrap();
    assert_eq!(nary_of(&s), Some(('∫', Some("0".into()), Some("1".into()), String::new())));
    assert_eq!(s.math.as_ref().unwrap().pos, MathPos::new(Vec::new(), 1));
    let mut s = typed(&[r"\int", " ", "_0^1"]);
    let at = s.math.as_ref().unwrap().at.clone();
    s.run("equation.move", &json!({"dir": "right"})).unwrap();
    assert!(s.math.is_none(), "Right at the end leaves the equation");
    assert!(matches!(nodes_of(&s, &at).as_deref(), Some([MNode::Nary { e, .. }]) if e.is_empty()));
    // One undo step takes the whole typing away, leaving the empty equation.
    let mut s = typed(&[r"\int", " ", "_0^1", " ", "t"]);
    let at = s.math.as_ref().unwrap().at.clone();
    s.run("equation.exit", &json!({})).unwrap();
    s.run("edit.undo", &json!({})).unwrap();
    let left = s.doc.para_at(&at).and_then(|p| p.object_at(at.off)).map(|o| o.plain_text().to_string());
    assert_eq!(left.as_deref(), Some(""), "the equation is there, empty");
    // An operator ending another one's operand (`∫∫`) takes what is typed next.
    let s = typed(&[r"\int", " ", r"\int", " ", " ", "f"]);
    let inner = nary_of(&s).and_then(|_| {
        nodes_of(&s, &s.math.as_ref()?.at)?.iter().find_map(|n| match n {
            MNode::Nary { e, .. } => match e.as_slice() {
                [MNode::Nary { e, .. }] => Some(to_linear(e)),
                _ => None,
            },
            _ => None,
        })
    });
    assert_eq!(inner.as_deref(), Some("f"), "f is the inner operator's operand");
    // Space after an operator that was already there (from the gallery, its operand left empty)
    // doesn't send the caret back into it: what is typed next follows the operator.
    let mut s = session();
    s.run("insert.equation", &json!({})).unwrap();
    s.run("equation.insertStructure", &json!({"id": "nary.sumLimits"})).unwrap();
    s.run("equation.type", &json!({"text": "k"})).unwrap();
    if let Some(m) = s.math.as_mut() {
        m.pos = MathPos::new(Vec::new(), 1);
    }
    s.run("equation.type", &json!({"text": " x"})).unwrap();
    assert_eq!(nary_of(&s).map(|n| n.3), Some(String::new()), "the operand stays empty");
    assert_eq!(s.math.as_ref().unwrap().pos.path, Vec::new(), "the caret stays after the operator");
}

#[test]
fn a_math_name_is_corrected_by_any_character_that_cannot_continue_it() {
    // Observed in Word for Windows (#4938): `\int_0^1` typed in one go gives ∫ as soon as `_` is
    // typed, so Space then builds the integral with its limits; `\alpha` + `+` gives α+, and a
    // letter or digit leaves the name as typed.
    let typed = |keys: &[&str]| {
        let mut s = session();
        s.run("insert.equation", &json!({})).unwrap();
        for t in keys {
            s.run("equation.type", &json!({"text": t})).unwrap();
        }
        s
    };
    let s = typed(&[r"\int_0^1", " ", "x"]);
    assert_eq!(nary_of(&s), Some(('∫', Some("0".into()), Some("1".into()), "x".into())));
    let s = typed(&[r"\alpha+\beta\gamma1"]);
    assert_eq!(linear(&s), r"α+β\gamma1");
    let s = typed(&[r"\alpha(x)"]);
    assert_eq!(linear(&s), "α(x)");
    // LaTeX input keeps its commands until they are built up.
    let mut s = session();
    s.run("equation.inputFormat", &json!({"format": "latex"})).unwrap();
    s.run("insert.equation", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": r"\alpha+"})).unwrap();
    assert_eq!(linear(&s), r"\alpha+");
}

/// The formula paragraphs of the body, as their linear text, in order; other paragraphs as `¶`
/// plus their text.
fn formula_lines(s: &Session) -> Vec<String> {
    s.doc
        .para_paths(warkah_doc::StoryRef::Body)
        .iter()
        .map(|path| match formula::formula_in(s, path) {
            Some(at) => s.doc.para_at(&at).and_then(|p| p.object_at(0)).map(|o| o.plain_text().to_string()).unwrap_or_default(),
            None => format!("¶{}", s.doc.para(warkah_doc::StoryRef::Body, path).map(|p| p.text.clone()).unwrap_or_default()),
        })
        .collect()
}

#[test]
fn insert_formula_makes_a_formula_paragraph_of_its_own() {
    let mut s = session();
    s.run("text.insert", &json!({"text": "Beban dan bentang"})).unwrap();
    // The caret between "Beban" and " dan": the text around it stays in paragraphs of its own.
    s.sel = Selection::caret(Pos::body(0, "Beban".len()));
    s.run("insert.formula", &json!({})).unwrap();
    let m = s.math.clone().expect("editing the new formula");
    assert!(formula::is_formula(&s, &m.at));
    assert!(matches!(s.doc.para_at(&m.at).unwrap().object_at(0), Some(InlineObject::Equation { display: true, .. })));
    s.run("equation.type", &json!({"text": "L:=6"})).unwrap();
    assert_eq!(formula_lines(&s), ["¶Beban", "L≔6", "¶ dan bentang"]);
    // An equation is not a formula.
    s.run("equation.exit", &json!({})).unwrap();
    s.sel = Selection::caret(Pos::body(2, 0));
    s.run("insert.equation", &json!({})).unwrap();
    assert!(!formula::is_formula(&s, &s.math.clone().unwrap().at));
}

#[test]
fn enter_starts_the_next_line_and_twice_leaves_the_block() {
    let mut s = session();
    s.run("insert.formula", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "L:=6"})).unwrap();
    s.run("equation.enter", &json!({})).unwrap();
    assert!(s.math.as_ref().is_some_and(|m| formula::is_formula(&s, &m.at)), "still in the block, on a new line");
    s.run("equation.type", &json!({"text": "q:=2"})).unwrap();
    s.run("equation.enter", &json!({})).unwrap();
    assert_eq!(formula_lines(&s), ["L≔6", "q≔2", ""]);
    // Enter on the empty last line: out of the block, the empty line gone.
    s.run("equation.enter", &json!({})).unwrap();
    assert!(s.math.is_none(), "out of the block");
    assert_eq!(formula_lines(&s), ["L≔6", "q≔2", "¶"]);
    assert_eq!(s.sel.focus, Pos::body(2, 0));
    s.run("text.insert", &json!({"text": "Teks"})).unwrap();
    assert_eq!(formula_lines(&s), ["L≔6", "q≔2", "¶Teks"]);
}

#[test]
fn enter_in_a_middle_line_adds_a_line_below_it() {
    let mut s = session();
    s.run("insert.formula", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "a:=1"})).unwrap();
    s.run("equation.enter", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "c:=3"})).unwrap();
    s.run("equation.move", &json!({"dir": "up"})).unwrap();
    s.run("equation.enter", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "b:=2"})).unwrap();
    assert_eq!(formula_lines(&s), ["a≔1", "b≔2", "c≔3"]);
    // An empty line with a line below it stays: only the last line's Enter leaves.
    s.run("equation.move", &json!({"dir": "up"})).unwrap();
    s.run("equation.enter", &json!({})).unwrap();
    s.run("equation.enter", &json!({})).unwrap();
    assert!(s.math.is_some(), "still in the block");
}

#[test]
fn up_and_down_move_between_lines_and_down_leaves_the_block() {
    let mut s = session();
    s.run("insert.formula", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "x:=1"})).unwrap();
    s.run("equation.enter", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "y:=2"})).unwrap();
    s.run("equation.move", &json!({"dir": "up"})).unwrap();
    assert_eq!(s.math.as_ref().unwrap().at.path, warkah_doc::Path::top(0));
    // Up from the first line stays.
    s.run("equation.move", &json!({"dir": "up"})).unwrap();
    assert_eq!(s.math.as_ref().unwrap().at.path, warkah_doc::Path::top(0));
    s.run("equation.move", &json!({"dir": "down"})).unwrap();
    assert_eq!(s.math.as_ref().unwrap().at.path, warkah_doc::Path::top(1));
    // Down from the last line: a new paragraph below the block, undoable on its own.
    s.run("equation.move", &json!({"dir": "down"})).unwrap();
    assert!(s.math.is_none());
    assert_eq!(formula_lines(&s), ["x≔1", "y≔2", "¶"]);
    assert_eq!(s.sel.focus, Pos::body(2, 0));
    s.run("edit.undo", &json!({})).unwrap();
    assert_eq!(formula_lines(&s), ["x≔1", "y≔2"]);
    // With a paragraph below, Down goes to its start.
    let mut s = session();
    s.run("text.insert", &json!({"text": "Akhir"})).unwrap();
    s.sel = Selection::caret(Pos::body(0, 0));
    s.run("insert.formula", &json!({})).unwrap();
    s.run("equation.move", &json!({"dir": "down"})).unwrap();
    assert_eq!(s.sel.focus, Pos::body(1, 0));
    assert_eq!(formula_lines(&s), ["", "¶Akhir"]);
}

#[test]
fn formulas_stay_out_of_headers_and_text_boxes() {
    let mut s = session();
    s.sel = Selection::caret(Pos::new(warkah_doc::StoryRef::Part(1), warkah_doc::Path::top(0), 0));
    assert!(matches!(s.run("insert.formula", &json!({})), Err(CmdError::Disabled(_))));
}

#[test]
fn colon_equals_becomes_the_definition_sign_only_in_formulas() {
    let mut s = session();
    s.run("insert.equation", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "a:=b"})).unwrap();
    assert_eq!(linear(&s), "a:=b");
}

#[test]
fn the_block_being_edited_is_its_formula_lines() {
    let mut s = session();
    s.run("text.insert", &json!({"text": "Teks"})).unwrap();
    s.run("text.newParagraph", &json!({})).unwrap();
    s.run("insert.formula", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "a:=1"})).unwrap();
    s.run("equation.enter", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "b:=2"})).unwrap();
    let lines: Vec<_> = s.formula_block().iter().map(|p| p.path.last()).collect();
    assert_eq!(lines, [1, 2]);
    // Out of the block, or in an equation, there is none.
    s.run("equation.exit", &json!({})).unwrap();
    assert!(s.formula_block().is_empty());
    s.sel = Selection::caret(Pos::body(0, 0));
    s.run("insert.equation", &json!({})).unwrap();
    assert!(s.formula_block().is_empty());
}

/// Where the formula at the caret's paragraph starts on its line, in points from the page edge.
fn formula_x(s: &mut Session, path: usize) -> f32 {
    let at = Pos::body(path, 0);
    let layout = s.layout();
    layout.equation_box(&at, 0).map(|b| b.x).unwrap()
}

#[test]
fn a_formula_aligns_with_its_paragraph_and_starts_at_the_left() {
    let mut s = session();
    s.run("text.insert", &json!({"text": "Judul"})).unwrap();
    s.run("para.alignCenter", &json!({})).unwrap();
    s.run("text.newParagraph", &json!({})).unwrap();
    // Split from a centred paragraph, the formula still starts at the left.
    s.run("insert.formula", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "L:=6"})).unwrap();
    let at = s.math.clone().unwrap().at;
    assert_eq!(s.doc.para_at(&at).unwrap().props.align, None, "the style's alignment, not the text's");
    let left = formula_x(&mut s, 1);
    // The paragraph's alignment moves it; so does Equation › Justification.
    s.run("para.alignCenter", &json!({})).unwrap();
    let centre = formula_x(&mut s, 1);
    assert!(centre > left + 50.0, "centred: {left} → {centre}");
    s.run("equation.justify", &json!({"jc": "right"})).unwrap();
    assert!(formula_x(&mut s, 1) > centre + 50.0, "right");
    assert_eq!(s.doc.para_at(&at).unwrap().props.align, Some(warkah_doc::props::Align::Right));
    // An equation keeps its own justification: centred by default whatever the paragraph says.
    let mut e = session();
    e.run("insert.equation", &json!({"linear": "L=6", "edit": false})).unwrap();
    let x = formula_x(&mut e, 0);
    assert!(x > left + 50.0, "an equation is centred: {x}");
}

/// Saved as DOCX and opened again, a formula block is still one: Enter in it starts a new line.
#[test]
fn a_formula_block_survives_save_and_open() {
    let mut s = session();
    s.run("insert.formula", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "L:=6"})).unwrap();
    s.run("equation.enter", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "q:=2"})).unwrap();
    s.run("equation.exit", &json!({})).unwrap();
    let bytes = warkah_docx::write(&s.doc).unwrap();
    let mut back = Session::new(warkah_docx::read(&bytes).unwrap());
    assert_eq!(formula_lines(&back), ["L≔6", "q≔2"]);
    back.sel = Selection::caret(Pos::body(1, 0));
    back.run("equation.edit", &json!({})).unwrap();
    assert_eq!(back.formula_block().len(), 2, "the block is whole again");
    back.run("equation.enter", &json!({})).unwrap();
    assert!(back.math.as_ref().is_some_and(|m| formula::is_formula(&back, &m.at)), "Enter starts the block's next line");
    assert_eq!(formula_lines(&back), ["L≔6", "q≔2", ""]);
}

/// Copied into another Warkah, a formula block is still a formula block.
#[test]
fn a_formula_copied_into_another_warkah_is_still_one() {
    let mut a = session();
    a.run("insert.formula", &json!({})).unwrap();
    a.run("equation.type", &json!({"text": "L:=6"})).unwrap();
    a.run("equation.exit", &json!({})).unwrap();
    a.run("select.all", &json!({})).unwrap();
    let copy = a.run("edit.copy", &json!({})).unwrap();
    let warkah = copy["warkah"].as_str().expect("a formula is copied whole").to_string();
    let mut b = session();
    b.run("edit.paste", &json!({"text": "L≔6", "warkah": warkah})).unwrap();
    let at = b.doc.para_paths(warkah_doc::StoryRef::Body).iter().find_map(|p| formula::formula_in(&b, p));
    assert!(at.is_some(), "{:?}", formula_lines(&b));
}

/// Types formula lines into a new block, each finished with Enter, and leaves the block.
fn block(s: &mut Session, lines: &[&str]) {
    s.run("insert.formula", &json!({})).unwrap();
    for l in lines {
        s.run("equation.type", &json!({"text": l})).unwrap();
        s.run("equation.enter", &json!({})).unwrap();
    }
    // Enter on the empty last line: out of the block.
    s.run("equation.enter", &json!({})).unwrap();
}

#[test]
fn an_empty_line_left_in_a_block_is_not_marked() {
    let mut s = session();
    s.run("insert.formula", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "x:=1"})).unwrap();
    s.run("equation.enter", &json!({})).unwrap();
    // Leaving the block from its new, empty line without Enter keeps the line.
    s.run("formula.goto", &json!({"line": 0})).unwrap();
    assert_eq!(s.formula_overview().blocks[0].len(), 2, "the empty line stays");
    assert!(s.formula_issues.iter().all(|l| l.issue.is_none()), "{:?}", s.formula_issues);
    assert!(s.formula_marks().is_empty());
}

#[test]
fn enter_calculates_the_line_and_the_lines_above_it() {
    let mut s = session();
    s.run("insert.formula", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "x:=5"})).unwrap();
    s.run("equation.enter", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "2x+1="})).unwrap();
    // Not while typing.
    assert_eq!(formula_lines(&s), ["x≔5", "2x+1="]);
    s.run("equation.enter", &json!({})).unwrap();
    assert_eq!(formula_lines(&s), ["x≔5", "2x+1=11", ""]);
    // One undo step: the line's Enter and its result.
    s.run("edit.undo", &json!({})).unwrap();
    assert_eq!(formula_lines(&s), ["x≔5", "2x+1="]);
}

#[test]
fn changing_a_definition_updates_every_result_below_once_the_line_is_left() {
    let mut s = session();
    block(&mut s, &["L:=6", "q:=2"]);
    s.run("text.insert", &json!({"text": "Teks di antara"})).unwrap();
    s.run("text.newParagraph", &json!({})).unwrap();
    block(&mut s, &["M:=q·L^2/8=", "M="]);
    assert_eq!(formula::formula_texts(&s.doc), ["L≔6", "q≔2", "M≔q·(L^2)/8=9", "M=9"]);
    // Edit L in the first block: L := 8, then click elsewhere (Escape here).
    s.sel = Selection::caret(Pos::body(0, 0));
    s.run("equation.edit", &json!({})).unwrap();
    s.run("equation.backspace", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "8"})).unwrap();
    assert_eq!(formula::formula_texts(&s.doc)[3], "M=9", "not while editing");
    s.run("equation.exit", &json!({})).unwrap();
    assert_eq!(formula::formula_texts(&s.doc), ["L≔8", "q≔2", "M≔q·(L^2)/8=16", "M=16"]);
    assert!(s.dirty);
    // Its own undo step: undoing it puts the old results back, keeping the edit.
    s.run("edit.undo", &json!({})).unwrap();
    assert_eq!(formula::formula_texts(&s.doc), ["L≔8", "q≔2", "M≔q·(L^2)/8=9", "M=9"]);
}

#[test]
fn leaving_a_line_with_nothing_to_change_is_no_edit() {
    let mut s = session();
    block(&mut s, &["a:=1", "a="]);
    let undo = s.undo_labels().len();
    s.sel = Selection::caret(Pos::body(1, 0));
    s.run("equation.edit", &json!({})).unwrap();
    s.run("equation.exit", &json!({})).unwrap();
    assert_eq!(s.undo_labels().len(), undo, "no undo step");
}

#[test]
fn formulas_use_the_regions_decimal_separator() {
    let mut s = session();
    s.prefs.region = Some("id-ID".into());
    block(&mut s, &["q:=2,5", "q·2="]);
    assert_eq!(formula::formula_texts(&s.doc), ["q≔2,5", "q·2=5"]);
    block(&mut s, &["1/3="]);
    assert_eq!(formula::formula_texts(&s.doc)[2], "1/3=0,333");
}

#[test]
fn formulas_in_tables_are_calculated_in_document_order() {
    let mut s = session();
    block(&mut s, &["a:=2"]);
    s.run("insert.table", &json!({"rows": 1, "cols": 2})).unwrap();
    // In the second cell, a formula using `a`, and one defining `b` in the first cell.
    let cells: Vec<_> = s.doc.para_paths(warkah_doc::StoryRef::Body).into_iter().filter(|p| p.0.len() > 1).collect();
    s.sel = Selection::caret(Pos::new(warkah_doc::StoryRef::Body, cells[1].clone(), 0));
    block(&mut s, &["a+b="]);
    s.sel = Selection::caret(Pos::new(warkah_doc::StoryRef::Body, cells[0].clone(), 0));
    block(&mut s, &["b:=3"]);
    let texts = formula::formula_texts(&s.doc);
    assert_eq!(texts, ["a≔2", "b≔3", "a+b=5"]);
}

#[test]
fn deleting_a_formula_outside_the_editor_calculates_again() {
    let mut s = session();
    block(&mut s, &["x:=1", "x:=2", "x="]);
    assert_eq!(formula_lines(&s)[2], "x=2");
    // Select the second line's paragraph and delete it.
    s.sel = Selection { anchor: Pos::body(1, 0), focus: Pos::body(2, 0) };
    s.run("text.backspace", &json!({})).unwrap();
    assert_eq!(formula::formula_texts(&s.doc), ["x≔1", "x=1"]);
}

#[test]
fn opening_a_document_calculates_its_formulas() {
    let mut s = session();
    block(&mut s, &["a:=2", "a·3="]);
    // A file whose definition was changed elsewhere (in Word): its result is stale.
    let mut doc = s.doc.clone();
    let path = doc.para_paths(warkah_doc::StoryRef::Body)[0].clone();
    if let Some(InlineObject::Equation { math, linear, .. }) = doc.para_mut(warkah_doc::StoryRef::Body, &path).unwrap().object_at_mut(0) {
        math.nodes = parse_linear("a≔5");
        *linear = "a≔5".into();
    }
    let mut opened = Session::new(Document::new());
    opened.set_document(doc);
    assert_eq!(formula::formula_texts(&opened.doc), ["a≔5", "a·3=15"]);
    assert!(!opened.dirty);
}

#[test]
fn changing_the_region_calculates_again_in_its_decimal_separator() {
    let mut s = session();
    block(&mut s, &["1/4="]);
    assert_eq!(formula::formula_texts(&s.doc), ["1/4=0.25"]);
    s.run("file.options", &json!({"region": "id-ID"})).unwrap();
    assert_eq!(formula::formula_texts(&s.doc), ["1/4=0,25"]);
}

/// The marked lines: (index among the formulas, warning?, message).
fn marks(s: &Session) -> Vec<(usize, bool, String)> {
    let lines = formula::formula_lines(s);
    s.formula_marks().into_iter().map(|(at, i)| (lines.iter().position(|p| *p == at).unwrap(), i.warning, i.message)).collect()
}

#[test]
fn wrong_and_ambiguous_lines_are_marked_once_finished() {
    let mut s = session();
    block(&mut s, &["a:=2", "b:=3", "y=", "1/0=", "ab:=6", "ab=", "ab·2+c="]);
    assert_eq!(
        marks(&s),
        [
            (2, false, "y is not defined above this formula".to_string()),
            (3, false, "Division by zero".to_string()),
            (5, true, "ab is read as one variable; for a product, write a·b".to_string()),
            (6, false, "c is not defined above this formula".to_string()),
        ]
    );
    // Editing a marked line: not marked while being edited, nor once changed until finished.
    s.sel = Selection::caret(Pos::body(2, 0));
    s.run("equation.edit", &json!({})).unwrap();
    assert!(marks(&s).iter().all(|m| m.0 != 2), "not the line being edited");
    s.run("equation.move", &json!({"dir": "home"})).unwrap();
    s.run("equation.delete", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "a"})).unwrap();
    assert!(marks(&s).iter().all(|m| m.0 != 2), "not while editing");
    // Finished: `a =` is right, and calculated.
    s.run("equation.exit", &json!({})).unwrap();
    assert!(marks(&s).iter().all(|m| m.0 != 2), "{:?}", marks(&s));
    assert_eq!(formula::formula_texts(&s.doc)[2], "a=2");
}

#[test]
fn formula_info_tells_what_is_wrong_at_the_caret() {
    let mut s = session();
    block(&mut s, &["x="]);
    s.sel = Selection::caret(Pos::body(0, 0));
    let r = s.run("formula.info", &json!({})).unwrap();
    assert_eq!(r["issue"]["message"], "x is not defined above this formula");
    assert_eq!(r["issue"]["warning"], false);
    s.sel = Selection::caret(Pos::body(1, 0));
    assert!(s.run("formula.info", &json!({})).is_err(), "not a formula");
}

#[test]
fn undo_shows_the_marks_of_the_formulas_it_puts_back() {
    let mut s = session();
    block(&mut s, &["x:=1", "x="]);
    assert!(marks(&s).is_empty());
    // Delete the definition: `x =` is now wrong.
    s.sel = Selection { anchor: Pos::body(0, 0), focus: Pos::body(1, 0) };
    s.run("text.backspace", &json!({})).unwrap();
    assert_eq!(marks(&s).len(), 1);
    s.run("edit.undo", &json!({})).unwrap();
    assert!(marks(&s).is_empty(), "{:?}", marks(&s));
}

#[test]
fn functions_typed_in_a_formula_calculate() {
    let mut s = session();
    block(&mut s, &["sin(30)=", "f(x):=x^2+1", "f(3)=", "log(100)=", "5!="]);
    let texts = formula::formula_texts(&s.doc);
    assert!(texts[0].ends_with("=0.5"), "{texts:?}");
    assert!(texts[2].ends_with("=10"), "{texts:?}");
    assert!(texts[3].ends_with("=2"), "{texts:?}");
    assert!(texts[4].ends_with("=120"), "{texts:?}");
    assert!(marks(&s).is_empty(), "{:?}", marks(&s));
}

/// Every template of the function picker, filled in, calculates.
#[test]
fn every_picker_template_calculates() {
    for comma in [false, true] {
        let mut s = session();
        if comma {
            s.prefs.region = Some("id-ID".into());
        }
        let mut lines = vec!["x:=2".to_string()];
        for item in formula::PICKER.iter().filter(|i| i.category != "Your Functions") {
            let t = formula::picker_template(&s, item.template);
            // Typed into a slot a number stays whole; written out here, a comma needs brackets.
            let half = if comma { "(0,5)" } else { "0.5" };
            let filled = match t.matches('⬚').count() {
                1 => t.replace('⬚', half),
                2 => t.replacen('⬚', "4", 1).replacen('⬚', "2", 1),
                _ => t.replacen('⬚', "1", 1).replacen('⬚', "3", 1).replace('⬚', "x"),
            };
            let line = match item.template {
                // In its domain: x ≥ 1.
                "arcosh(⬚)" => "arcosh(2)=".to_string(),
                // A whole number.
                "〖⬚〗!" => "〖5〗!=".to_string(),
                "⬚⩵⬚" => "2⩵2".to_string(),
                "°" => "sin(30°)=".to_string(),
                " rad" => "sin(π/6 rad)=".to_string(),
                _ => format!("{filled}="),
            };
            lines.push(line);
        }
        let formulas: Vec<Arg> = lines.iter().map(|l| parse_linear(l)).collect();
        let options = warkah_doc::math_calc::CalcOptions { decimal: formula::decimal(&s), ..Default::default() };
        for (line, o) in lines.iter().zip(warkah_doc::math_calc::calculate(&formulas, &options)) {
            assert!(o.value.is_ok(), "{line}: {:?}", o.value);
        }
    }
}

#[test]
fn the_documents_functions_are_listed_for_the_picker() {
    let mut s = session();
    block(&mut s, &["f(x):=x+1", "M(q;L):=q·L^2/8", "f(x):=2x"]);
    let got = s.formula_functions();
    assert_eq!(got, [("M".to_string(), vec!["q".to_string(), "L".to_string()]), ("f".to_string(), vec!["x".to_string()])]);
}

#[test]
fn the_overview_lists_blocks_and_variables() {
    let mut s = session();
    block(&mut s, &["L:=6", "q:=2", "M:=q·L^2/8", "M="]);
    s.run("text.insert", &json!({"text": "Then"})).unwrap();
    s.run("text.newParagraph", &json!({})).unwrap();
    block(&mut s, &["x:=k+1", "L:=5", "y:=L·2="]);
    let o = s.formula_overview();
    let texts: Vec<Vec<&str>> = o.blocks.iter().map(|b| b.iter().map(|l| l.text.as_str()).collect()).collect();
    assert_eq!(texts.len(), 2, "{texts:?}");
    assert_eq!(texts[0][0], "L := 6");
    assert_eq!(texts[0][3], "M = 9");
    assert_eq!(o.blocks[1].iter().map(|l| l.line).collect::<Vec<_>>(), [4, 5, 6]);
    // `k` is undefined: its line is marked.
    assert!(o.blocks[1][0].issue.as_ref().is_some_and(|i| !i.warning));
    let names: Vec<&str> = o.variables.iter().map(|v| v.name.as_str()).collect();
    assert_eq!(names, ["L", "M", "q", "x", "y"]);
    let l = &o.variables[0];
    assert_eq!(l.definitions.iter().map(|d| (d.block, d.line, d.value)).collect::<Vec<_>>(), [(0, 0, Some(6.0)), (1, 5, Some(5.0))]);
    assert_eq!(l.uses, 2);
    let m = &o.variables[1];
    assert_eq!((m.uses, m.used_before_defined), (1, false));
    assert_eq!(o.variables[3].definitions[0].value, None, "x's definition has an error");
    assert_eq!(o.variables[4].uses, 0);
}

#[test]
fn a_variable_read_above_its_definition_is_flagged() {
    let mut s = session();
    block(&mut s, &["a:=b+1", "b:=2"]);
    let o = s.formula_overview();
    let b = o.variables.iter().find(|v| v.name == "b").unwrap();
    assert!(b.used_before_defined);
}

#[test]
fn goto_edits_a_formula_line_and_calculates_the_one_left() {
    let mut s = session();
    block(&mut s, &["a:=2", "b:=3"]);
    s.run("text.insert", &json!({"text": "Text"})).unwrap();
    s.run("text.newParagraph", &json!({})).unwrap();
    block(&mut s, &["a·b="]);
    s.run("formula.goto", &json!({"line": 0})).unwrap();
    let m = s.math.clone().unwrap();
    assert_eq!(m.at, s.formula_overview().blocks[0][0].at);
    s.run("equation.type", &json!({"text": "0"})).unwrap();
    s.run("formula.goto", &json!({"line": 2})).unwrap();
    assert_eq!(s.formula_overview().blocks[1][0].text, "a·b = 60");
    assert!(s.run("formula.goto", &json!({"line": 9})).is_err());
    assert!(s.run("formula.goto", &json!({})).is_err());
}

#[test]
fn units_from_the_picker_calculate_and_show_with_the_result() {
    let mut s = session();
    s.run("insert.formula", &json!({})).unwrap();
    for (text, unit) in [("L:=6", Some("m")), ("q:=2.5", Some("kN/m")), ("M:=q·L^2/8", None), ("M=", None)] {
        s.run("equation.type", &json!({"text": text})).unwrap();
        if let Some(u) = unit {
            s.run("formula.insertUnit", &json!({"unit": u})).unwrap();
        }
        s.run("equation.enter", &json!({})).unwrap();
    }
    s.run("equation.enter", &json!({})).unwrap();
    let o = s.formula_overview();
    assert_eq!(o.blocks[0][3].text, "M = 11.25 kN·m");
    let l = o.variables.iter().find(|v| v.name == "q").unwrap();
    assert_eq!((l.definitions[0].value, l.definitions[0].unit.as_str()), (Some(2.5), "kN/m"));
    assert!(s.run("formula.insertUnit", &json!({"unit": "parsec"})).is_err());
}

#[test]
fn the_result_unit_can_be_chosen_and_set_back() {
    let mut s = session();
    s.run("insert.formula", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "L:=6.5"})).unwrap();
    s.run("formula.insertUnit", &json!({"unit": "m"})).unwrap();
    s.run("equation.enter", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "L="})).unwrap();
    s.run("equation.enter", &json!({})).unwrap();
    s.run("formula.goto", &json!({"line": 1})).unwrap();
    let (shown, chosen, choices) = s.formula_result_units().unwrap();
    assert_eq!((shown.as_str(), chosen), ("m", false));
    assert_eq!(choices, ["mm", "cm", "m", "km"]);
    s.run("formula.resultUnit", &json!({"unit": "cm"})).unwrap();
    assert!(s.formula_caret_in_result());
    assert_eq!(s.formula_overview().blocks[0][1].text, "L = 650 cm");
    assert!(s.formula_result_units().unwrap().1);
    s.run("formula.resultUnit", &json!({"unit": "auto"})).unwrap();
    assert_eq!(s.formula_overview().blocks[0][1].text, "L = 6.5 m");
    assert!(s.run("formula.resultUnit", &json!({"unit": "kg"})).is_ok(), "a unit of another kind is the result's error");
    assert!(s.formula_overview().blocks[0][1].issue.is_some() || s.formula_issues[1].issue.is_some());
}

/// A file WordKu wrote keeps the document's formula settings under the old property name: they
/// are read, and a change writes them under the new name and leaves no second copy.
#[test]
fn formula_settings_of_a_wordku_file_are_read_and_rewritten_under_the_new_name() {
    let mut s = session();
    block(&mut s, &["a:=12500/3", "a="]);
    // As WordKu left it: the settings under the old name only.
    s.doc.custom_props.clear();
    s.doc.custom_props.push(warkah_doc::CustomProp {
        name: formula::SETTINGS_PROPERTY_OLD.into(),
        kind: "lpwstr".into(),
        value: "digits=1;notation=auto;thousands=0".into(),
        ..Default::default()
    });
    assert_eq!((s.formula_settings().digits, s.formula_settings().thousands), (1, false), "read under the old name");
    s.run("formula.settings", &json!({"digits": 2})).unwrap();
    let props: Vec<(&str, &str)> = s.doc.custom_props.iter().map(|p| (p.name.as_str(), p.value.as_str())).collect();
    assert_eq!(props, [(formula::SETTINGS_PROPERTY, "digits=2;notation=auto;thousands=0;decimal=point")]);
    assert_eq!(s.formula_overview().blocks[0][1].text, "a = 4166.67");
}

#[test]
fn the_documents_settings_and_a_formulas_own_change_its_result() {
    let mut s = session();
    block(&mut s, &["a:=12500/3", "a=", "a="]);
    let text = |s: &Session, i: usize| s.formula_overview().blocks[0][i].text.clone();
    assert_eq!(text(&s, 1), "a = 4,166.667", "three decimals, thousands grouped by default");
    s.run("formula.settings", &json!({"digits": 1, "thousands": false})).unwrap();
    assert_eq!(text(&s, 1), "a = 4166.7");
    assert_eq!(s.formula_settings().digits, 1);
    assert!(s.doc.custom_props.iter().any(|p| p.name == formula::SETTINGS_PROPERTY && p.value == "digits=1;notation=auto;thousands=0;decimal=point"));
    // The last line writes its own way.
    s.run("formula.goto", &json!({"line": 2})).unwrap();
    s.run("formula.format", &json!({"digits": 2, "notation": "engineering"})).unwrap();
    assert_eq!(text(&s, 2), "a = 4.17·10^3");
    assert_eq!(text(&s, 1), "a = 4166.7", "the others follow the document");
    s.run("formula.format", &json!({"digits": null, "notation": null})).unwrap();
    assert_eq!(text(&s, 2), "a = 4166.7");
    assert!(s.run("formula.settings", &json!({"digits": 16})).is_err());
    assert!(s.run("formula.settings", &json!({"notation": "roman"})).is_err());
    // Undo puts the settings back.
    s.run("edit.undo", &json!({})).unwrap();
    s.run("edit.undo", &json!({})).unwrap();
    s.run("edit.undo", &json!({})).unwrap();
    assert_eq!(
        s.formula_settings(),
        formula::FormulaSettings { decimal: Some('.'), ..Default::default() },
        "the separator it was written with stays"
    );
}

#[test]
fn the_overview_shows_an_integral_without_linear_format_marks() {
    let mut s = session();
    s.run("insert.formula", &json!({})).unwrap();
    s.run("equation.insertStructure", &json!({"linear": "∫_0^2▒〖x^2 dx〗"})).unwrap();
    s.run("equation.type", &json!({"text": "="})).unwrap();
    s.run("equation.enter", &json!({})).unwrap();
    let text = s.formula_overview().blocks[0][0].text.clone();
    assert!(!text.contains(['▒', '〖', '〗']), "{text}");
}

/// The picker's integral, sum and product, filled slot by slot with Tab and `=` typed straight
/// after the last slot (as a user does), calculate.
#[test]
fn calculus_from_the_picker_calculates_as_typed() {
    for (template, fills, want) in
        [("∫_⬚^⬚▒⬚ dx", vec!["0", "2", "x^2"], "2.667"), ("∑_(i=1)^⬚▒⬚", vec!["10", "i"], "55"), ("∏_(k=1)^⬚▒⬚", vec!["5", "k"], "120")]
    {
        let mut s = session();
        s.run("insert.formula", &json!({})).unwrap();
        s.run("equation.insertStructure", &json!({"linear": formula::picker_template(&s, template)})).unwrap();
        for (k, f) in fills.iter().enumerate() {
            if k > 0 {
                s.run("equation.move", &json!({"dir": "next"})).unwrap();
            }
            s.run("equation.type", &json!({"text": f})).unwrap();
        }
        // `=` typed without leaving the last slot.
        s.run("equation.type", &json!({"text": "="})).unwrap();
        s.run("equation.enter", &json!({})).unwrap();
        let line = &s.formula_issues[0];
        assert_eq!(line.issue, None, "{template}: {line:?}");
        assert!(line.linear.ends_with(&format!("={want}")), "{template}: {}", line.linear);
    }
}

/// Every kind of picker template, filled with Tab and finished with `=` either in the last slot
/// or after leaving it, calculates.
#[test]
fn functions_from_the_picker_calculate_as_typed() {
    let cases: [(&str, &[&str], &str); 16] = [
        ("√⬚", &["16"], "4"),
        ("√(⬚&⬚)", &["3", "27"], "3"),
        ("⬚^⬚", &["2", "3"], "8"),
        ("⬚/⬚", &["3", "4"], "0.75"),
        ("exp(⬚)", &["0"], "1"),
        ("log(⬚)", &["1000"], "3"),
        ("log(⬚│⬚)", &["8", "2"], "3"),
        ("sin(⬚)", &["30"], "0.5"),
        ("arctan(⬚│⬚)", &["1", "1"], "45"),
        ("cosh(⬚)", &["0"], "1"),
        ("|⬚|", &["-3"], "3"),
        ("round(⬚│⬚)", &["2.718", "2"], "2.72"),
        ("max(⬚│⬚)", &["4", "8"], "8"),
        ("〖⬚〗!", &["5"], "120"),
        ("C(⬚│⬚)", &["5", "2"], "10"),
        ("d/dx (⬚)", &["x^3"], "12"),
    ];
    for (template, fills, want) in cases {
        assert!(formula::PICKER.iter().any(|i| i.template == template), "{template} is not in the picker");
        for leave in [false, true] {
            let mut s = session();
            s.run("insert.formula", &json!({})).unwrap();
            if template.starts_with("d/dx") {
                s.run("equation.type", &json!({"text": "x:=2"})).unwrap();
                s.run("equation.enter", &json!({})).unwrap();
            }
            s.run("equation.insertStructure", &json!({"linear": formula::picker_template(&s, template)})).unwrap();
            for (k, f) in fills.iter().enumerate() {
                if k > 0 {
                    s.run("equation.move", &json!({"dir": "next"})).unwrap();
                }
                s.run("equation.type", &json!({"text": f})).unwrap();
            }
            if leave {
                s.run("equation.move", &json!({"dir": "end"})).unwrap();
            }
            s.run("equation.type", &json!({"text": "="})).unwrap();
            s.run("equation.enter", &json!({})).unwrap();
            let line = s.formula_issues.iter().rev().find(|l| !l.linear.is_empty()).unwrap();
            assert_eq!(line.issue, None, "{template} leave={leave}: {line:?}");
            assert!(line.linear.ends_with(&format!("={want}")), "{template} leave={leave}: {}", line.linear);
        }
    }
}

/// A function of two arguments from the picker shows the region's argument separator, also after
/// the line is built up again from its linear text.
#[test]
fn picker_arguments_show_the_regions_separator() {
    for (region, sep) in [("id-ID", ';'), ("en-US", ',')] {
        let mut s = session();
        s.prefs.region = Some(region.into());
        s.run("insert.formula", &json!({})).unwrap();
        s.run("equation.insertStructure", &json!({"linear": "max(⬚│⬚)"})).unwrap();
        s.run("equation.type", &json!({"text": "4"})).unwrap();
        s.run("equation.move", &json!({"dir": "next"})).unwrap();
        s.run("equation.type", &json!({"text": "8"})).unwrap();
        s.run("equation.move", &json!({"dir": "end"})).unwrap();
        s.run("equation.type", &json!({"text": "= "})).unwrap();
        let at = s.math.as_ref().unwrap().at.clone();
        let Some(InlineObject::Equation { math, .. }) = s.doc.para_at(&at).unwrap().object_at(at.off) else { panic!() };
        let seps: Vec<Option<char>> = math
            .nodes
            .iter()
            .flat_map(|n| match n {
                MNode::Func { e, .. } => e.iter().filter_map(|m| if let MNode::Delim { sep, .. } = m { Some(*sep) } else { None }).collect(),
                MNode::Delim { sep, .. } => vec![*sep],
                _ => Vec::new(),
            })
            .collect();
        assert_eq!(seps, [Some(sep)], "{region}: {:?}", math.nodes);
    }
}

#[test]
fn an_equation_typed_with_two_equals_signs_is_solved() {
    let mut s = session();
    block(&mut s, &["Va-Vb==0", "Va:=15", "Vb="]);
    assert_eq!(formula::formula_texts(&s.doc), ["Va-Vb⩵0", "Va≔15", "Vb=15"]);
    assert!(marks(&s).is_empty(), "{:?}", marks(&s));
    // Another value for what is known (15 becomes 157): the solution follows.
    s.run("formula.goto", &json!({"line": 1})).unwrap();
    s.run("equation.type", &json!({"text": "7"})).unwrap();
    s.run("equation.exit", &json!({})).unwrap();
    assert_eq!(formula::formula_texts(&s.doc)[2], "Vb=157");
    // The Formula pane: the equation reads as typed, and Vb is a variable with its value.
    let o = s.formula_overview();
    assert_eq!(o.blocks[0][0].text, "Va-Vb == 0");
    let v = |name: &str| o.variables.iter().find(|v| v.name == name).cloned().unwrap();
    assert!(!v("Va").used_before_defined, "an equation can come first");
    let vb = v("Vb");
    assert_eq!((vb.definitions.len(), vb.definitions[0].value, vb.definitions[0].solved, vb.definitions[0].line), (1, Some(157.0), true, 2));
}

#[test]
fn an_equation_builds_up_and_is_kept_in_docx() {
    let mut s = session();
    block(&mut s, &["q:=2", "L:=6", "M/L==q*L/8", "M=", "x^2==9", "x="]);
    let texts = formula::formula_texts(&s.doc);
    assert_eq!((texts[3].as_str(), texts[5].as_str()), ("M=9", "x=3"), "{texts:?}");
    // The other solution is said, as a warning.
    assert!(matches!(marks(&s).as_slice(), [(5, true, m)] if m == "x has more than one solution: 3 is used, −3 fits too"), "{:?}", marks(&s));
    let bytes = warkah_docx::write(&s.doc).unwrap();
    let mut t = Session::new(warkah_docx::read(&bytes).unwrap());
    assert_eq!(formula::formula_texts(&t.doc), texts);
    t.run("formula.goto", &json!({"line": 0})).unwrap();
    t.run("equation.type", &json!({"text": "4"})).unwrap();
    t.run("equation.exit", &json!({})).unwrap();
    assert_eq!(formula::formula_texts(&t.doc)[3], "M=108");
}

#[test]
fn two_equals_signs_stay_in_an_equation_that_is_no_formula() {
    let mut s = session();
    s.run("insert.equation", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "a==b"})).unwrap();
    assert_eq!(linear(&s), "a==b");
}

#[test]
fn a_subtraction_defined_says_how_to_write_an_equation() {
    let mut s = session();
    block(&mut s, &["Va-Vb:=0"]);
    assert!(marks(&s)[0].2.contains("type =="), "{:?}", marks(&s));
}

/// The results of the value fields of the paragraphs of the body, in order.
fn value_fields(s: &Session) -> Vec<String> {
    let mut out = Vec::new();
    for (_, para) in s.doc.paras_with_objects(warkah_doc::StoryRef::Body) {
        for o in &para.objects {
            if let warkah_doc::InlineObject::Field { instr, result, .. } = o
                && formula::value_field_name(instr).is_some()
            {
                out.push(result.clone());
            }
        }
    }
    out
}

/// A formula variable's value in the text follows the formulas: the question of a problem names
/// its numbers once, and changing the formula changes the sentence.
#[test]
fn a_value_named_in_the_text_follows_its_formula() {
    let mut s = session();
    s.run("text.insert", &json!({"text": "A car speeds up at "})).unwrap();
    s.run("formula.insertValue", &json!({"name": "a"})).unwrap();
    s.run("text.insert", &json!({"text": " for "})).unwrap();
    s.run("formula.insertValue", &json!({"name": "t"})).unwrap();
    assert_eq!(value_fields(&s), ["[a?]", "[t?]"], "nothing defines them yet");
    s.run("text.insert", &json!({"text": "."})).unwrap();
    s.run("text.newParagraph", &json!({})).unwrap();
    s.run("insert.formula", &json!({})).unwrap();
    for (text, unit) in [("a:=2.5", Some("m/s²")), ("t:=4", None), ("v:=a·t", None)] {
        s.run("equation.type", &json!({"text": text})).unwrap();
        if let Some(u) = unit {
            s.run("formula.insertUnit", &json!({"unit": u})).unwrap();
        }
        s.run("equation.enter", &json!({})).unwrap();
    }
    s.run("equation.enter", &json!({})).unwrap();
    // The question comes before the formulas that define its numbers.
    assert_eq!(value_fields(&s), ["2.5 m/s²", "4"]);
    s.run("text.insert", &json!({"text": "Its speed is "})).unwrap();
    s.run("formula.insertValue", &json!({"name": "v"})).unwrap();
    assert_eq!(value_fields(&s), ["2.5 m/s²", "4", "10 m/s²"]);
    // Another number in the formula: the sentence and the answer follow, in one undo step.
    s.run("formula.goto", &json!({"line": 1})).unwrap();
    s.run("equation.move", &json!({"dir": "end"})).unwrap();
    s.run("equation.backspace", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "6"})).unwrap();
    s.run("equation.exit", &json!({})).unwrap();
    assert_eq!(value_fields(&s), ["2.5 m/s²", "6", "15 m/s²"]);
    s.run("edit.undo", &json!({})).unwrap();
    assert_eq!(value_fields(&s)[2], "10 m/s²", "undo puts the sentence back with the formula");
}

/// A name used again further down has, at each place in the text, the value of the nearest
/// definition above; before any definition, the first one below.
#[test]
fn a_value_field_reads_the_definition_nearest_above_it() {
    let mut s = session();
    s.run("formula.insertValue", &json!({"name": "m"})).unwrap();
    s.run("text.newParagraph", &json!({})).unwrap();
    block(&mut s, &["m:=2"]);
    s.run("formula.insertValue", &json!({"name": "m"})).unwrap();
    s.run("text.newParagraph", &json!({})).unwrap();
    block(&mut s, &["m:=7"]);
    s.run("formula.insertValue", &json!({"name": "m"})).unwrap();
    assert_eq!(value_fields(&s), ["2", "2", "7"]);
}

/// Update Fields (F9) works the values out again, a locked field keeps its result, and a caret
/// in a formula is no place for a value.
#[test]
fn value_fields_update_with_the_other_fields() {
    let mut s = session();
    block(&mut s, &["k:=3"]);
    s.run("formula.insertValue", &json!({"name": "k"})).unwrap();
    s.run("formula.insertValue", &json!({"name": "k"})).unwrap();
    // Both results go stale, and the first field is locked.
    let paths: Vec<_> = s.doc.paras_with_objects(warkah_doc::StoryRef::Body).into_iter().map(|(path, _)| path).collect();
    let mut first = true;
    for path in paths {
        let para = s.doc.para_mut(warkah_doc::StoryRef::Body, &path).unwrap();
        for o in &mut para.objects {
            if let warkah_doc::InlineObject::Field { result, locked, .. } = o {
                *result = "stale".to_string();
                *locked = std::mem::take(&mut first);
            }
        }
    }
    s.run("references.updateFields", &json!({})).unwrap();
    assert_eq!(value_fields(&s), ["stale", "3"]);
    assert!(s.run("formula.insertValue", &json!({"name": ""})).is_err());
    assert!(s.run("formula.insertValue", &json!({"name": "a\"b"})).is_err());
    s.run("formula.goto", &json!({"line": 0})).unwrap();
    assert!(s.run("formula.insertValue", &json!({"name": "k"})).is_err(), "not inside a formula");
}

/// A value field is an ordinary field in the file, with its value as the result Word shows, and
/// comes back as one.
#[test]
fn a_value_field_is_kept_in_docx_with_its_result() {
    let mut s = session();
    block(&mut s, &["k:=3"]);
    s.run("text.insert", &json!({"text": "k is "})).unwrap();
    s.run("formula.insertValue", &json!({"name": "k"})).unwrap();
    let xml = document_xml(&s);
    assert!(xml.contains("DOCVARIABLE &quot;k&quot;") || xml.contains(r#"DOCVARIABLE "k""#), "{xml}");
    let bytes = warkah_docx::write(&s.doc).unwrap();
    let mut again = Session::new(warkah_docx::read(&bytes).unwrap());
    assert_eq!(value_fields(&again), ["3"], "the result as saved");
    // Opened again and nothing calculated yet: Update Fields works the formulas out first, and
    // does not take the saved value away.
    assert!(again.formula_issues.is_empty());
    again.run("references.updateFields", &json!({})).unwrap();
    assert_eq!(value_fields(&again), ["3"]);
}

/// The file carries a document variable for each value field, so Word finds the value when it
/// updates fields; saved again after a change, the variable has the new value and a variable
/// the file had from elsewhere is still there.
#[test]
fn a_value_field_has_its_document_variable_in_the_file() {
    use std::io::Read;
    fn settings_xml(bytes: &[u8]) -> String {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut xml = String::new();
        z.by_name("word/settings.xml").unwrap().read_to_string(&mut xml).unwrap();
        xml
    }
    let mut s = session();
    block(&mut s, &["k:=3", "j:=k+1"]);
    s.run("formula.insertValue", &json!({"name": "k"})).unwrap();
    s.run("formula.insertValue", &json!({"name": "j"})).unwrap();
    let bytes = warkah_docx::write(&s.doc).unwrap();
    let xml = settings_xml(&bytes);
    assert!(xml.contains(r#"<w:docVars><w:docVar w:name="k" w:val="3"/><w:docVar w:name="j" w:val="4"/></w:docVars>"#), "{xml}");
    // A document without value fields has no list.
    assert!(!settings_xml(&warkah_docx::write(&session().doc).unwrap()).contains("docVar"));
    // The file again, with a variable of someone else's in it.
    let with_other = {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
        let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for i in 0..z.len() {
            let mut f = z.by_index(i).unwrap();
            let name = f.name().unwrap().to_string();
            let mut data = Vec::new();
            f.read_to_end(&mut data).unwrap();
            if name == "word/settings.xml" {
                data =
                    String::from_utf8(data).unwrap().replace("<w:docVars>", r#"<w:docVars><w:docVar w:name="other" w:val="theirs"/>"#).into_bytes();
            }
            out.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            std::io::Write::write_all(&mut out, &data).unwrap();
        }
        out.finish().unwrap().into_inner()
    };
    let mut again = Session::new(warkah_docx::read(&with_other).unwrap());
    again.run("formula.goto", &json!({"line": 0})).unwrap();
    again.run("equation.move", &json!({"dir": "end"})).unwrap();
    again.run("equation.backspace", &json!({})).unwrap();
    again.run("equation.type", &json!({"text": "8"})).unwrap();
    again.run("equation.exit", &json!({})).unwrap();
    assert_eq!(value_fields(&again), ["8", "9"]);
    let xml = settings_xml(&warkah_docx::write(&again.doc).unwrap());
    assert!(xml.contains(r#"<w:docVar w:name="other" w:val="theirs"/>"#), "{xml}");
    assert!(xml.contains(r#"<w:docVar w:name="k" w:val="8"/>"#) && xml.contains(r#"<w:docVar w:name="j" w:val="9"/>"#), "{xml}");
    assert_eq!(xml.matches(r#"w:name="k""#).count(), 1, "{xml}");
}

/// A block for a problem's givens: scored questions answered right `b`, answered `d`, asked `n`.
fn scoring(s: &mut Session) {
    block(s, &["b:=30", "d:=40", "n:=50", "N:=b·4+(d-b)·(-2)+(n-d)·(-1)"]);
    s.run("formula.input", &json!({"name": "b", "label": "Answered right", "min": 0, "max": 100, "integer": true})).unwrap();
    s.run("formula.input", &json!({"name": "d", "label": "Answered", "min": 0, "integer": true})).unwrap();
    s.run("formula.input", &json!({"name": "n", "min": 10, "max": 100, "step": 5})).unwrap();
}

/// An input is a variable its author marked, with what it allows; setting it writes the number
/// into its definition, and everything calculated from it follows.
#[test]
fn an_input_is_set_within_what_it_allows() {
    use super::inputs::InputSpec;
    let mut s = session();
    scoring(&mut s);
    s.run("formula.insertValue", &json!({"name": "N"})).unwrap();
    let inputs = s.formula_inputs();
    assert_eq!(
        inputs.iter().map(|i| (i.name.as_str(), i.value, i.line)).collect::<Vec<_>>(),
        [("b", Some(30.0), Some(0)), ("d", Some(40.0), Some(1)), ("n", Some(50.0), Some(2))]
    );
    assert_eq!(inputs[0].spec, InputSpec { label: "Answered right".into(), min: Some(0.0), max: Some(100.0), step: None, integer: true });
    assert!(inputs.iter().all(|i| i.issue.is_none()), "{inputs:?}");
    assert_eq!(value_fields(&s), ["90"]);
    s.run("formula.setInput", &json!({"name": "b", "value": 35})).unwrap();
    assert_eq!(s.formula_inputs()[0].value, Some(35.0));
    assert_eq!(value_fields(&s), ["120"], "the answer in the text follows");
    assert_eq!(s.formula_overview().blocks[0][0].text, "b := 35");
    // One undo step puts the number and the answer back.
    s.run("edit.undo", &json!({})).unwrap();
    assert_eq!((s.formula_overview().blocks[0][0].text.as_str(), value_fields(&s)), ("b := 30", vec!["90".to_string()]));
    // Outside what the input allows: refused, and nothing changes.
    for (name, value, why) in
        [("b", json!(30.5), "whole"), ("b", json!(101), "at most 100"), ("d", json!(-1), "at least 0"), ("n", json!(52), "multiple of 5")]
    {
        let e = s.run("formula.setInput", &json!({"name": name, "value": value})).unwrap_err().to_string();
        assert!(e.contains(why), "{name}: {e}");
    }
    assert_eq!(value_fields(&s), ["90"]);
    assert!(s.run("formula.setInput", &json!({"name": "N", "value": 1})).is_err(), "not an input");
    s.run("formula.setInput", &json!({"name": "n", "value": 60})).unwrap();
    assert_eq!(value_fields(&s), ["80"]);
}

/// An input keeps its unit and the region's decimal separator, and a variable defined by a
/// formula can be marked but not filled in.
#[test]
fn an_input_keeps_its_unit_and_must_be_a_plain_number() {
    let mut s = session();
    s.run("insert.formula", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "a:=2.5"})).unwrap();
    s.run("formula.insertUnit", &json!({"unit": "m/s²"})).unwrap();
    s.run("equation.enter", &json!({})).unwrap();
    s.run("equation.type", &json!({"text": "v:=a·4"})).unwrap();
    s.run("equation.enter", &json!({})).unwrap();
    s.run("equation.enter", &json!({})).unwrap();
    for name in ["a", "v", "ghost"] {
        s.run("formula.input", &json!({"name": name})).unwrap();
    }
    s.run("formula.setInput", &json!({"name": "a", "value": 1.25})).unwrap();
    assert_eq!(s.formula_overview().blocks[0][0].text, "a := 1.25 m/s²");
    let inputs = s.formula_inputs();
    assert_eq!((inputs[0].value, inputs[0].unit.as_str()), (Some(1.25), "m/s²"));
    assert_eq!(inputs[1].issue.as_deref(), Some("its definition is not a plain number"));
    assert_eq!(inputs[2].issue.as_deref(), Some("no formula defines it"));
    assert!(s.run("formula.setInput", &json!({"name": "v", "value": 3})).is_err());
    assert!(s.run("formula.setInput", &json!({"name": "ghost", "value": 3})).is_err());
    // Unmarked again, and a marking with limits that cannot be met is refused.
    s.run("formula.input", &json!({"name": "ghost", "remove": true})).unwrap();
    assert_eq!(s.formula_inputs().len(), 2);
    assert!(s.run("formula.input", &json!({"name": "a", "min": 5, "max": 1})).is_err());
    assert!(s.run("formula.input", &json!({"name": "a", "step": 0})).is_err());
    assert!(s.run("formula.input", &json!({"name": "a|b"})).is_err());
    // A limit set later shows what the value now breaks.
    s.run("formula.input", &json!({"name": "a", "min": 2})).unwrap();
    assert_eq!(s.formula_inputs()[0].issue.as_deref(), Some("must be at least 2"));
    s.run("formula.input", &json!({"name": "a", "min": null})).unwrap();
    assert_eq!(s.formula_inputs()[0].issue, None);
}

/// Checks say whether the numbers make sense together: one variable against another or a
/// number, or that a value is whole. They are kept with the document.
#[test]
fn checks_compare_the_documents_values() {
    let mut s = session();
    scoring(&mut s);
    s.run(
        "formula.checks",
        &json!({"checks": [
            {"left": "b", "op": "<=", "right": "d", "message": "More right answers than answers"},
            {"left": "d", "op": "<=", "right": "n"},
            {"left": "N", "op": ">", "right": 100},
            {"left": "N", "op": "whole"},
            {"left": "ghost", "op": "=", "right": 1}
        ]}),
    )
    .unwrap();
    let holds = |s: &Session| s.formula_checks().iter().map(|c| c.holds).collect::<Vec<_>>();
    assert_eq!(holds(&s), [Some(true), Some(true), Some(false), Some(true), None]);
    assert_eq!(s.formula_checks()[1].spec.in_words(), "d <= n");
    s.run("formula.setInput", &json!({"name": "d", "value": 20})).unwrap();
    assert_eq!(holds(&s)[0], Some(false), "30 right of 20 answered");
    assert_eq!(s.formula_checks()[0].spec.message, "More right answers than answers");
    // Saved and opened again: the inputs and the checks are still the document's.
    let again = Session::new(warkah_docx::read(&warkah_docx::write(&s.doc).unwrap()).unwrap());
    assert_eq!(again.formula_checks().len(), 5);
    assert_eq!(again.formula_inputs().iter().map(|i| i.name.clone()).collect::<Vec<_>>().len(), 3);
    assert_eq!(again.formula_input_spec("n").and_then(|spec| spec.step), Some(5.0));
    // Replaced, and bad ones refused.
    s.run("formula.checks", &json!({"checks": []})).unwrap();
    assert!(s.formula_checks().is_empty());
    assert!(s.run("formula.checks", &json!({"checks": [{"left": "b", "op": "~", "right": "d"}]})).is_err());
    assert!(s.run("formula.checks", &json!({"checks": [{"left": "b", "op": "<"}]})).is_err());
}

/// Whole-number helpers for ratios, and a formula that writes its number without grouped
/// thousands (a year), also where the text names its value.
#[test]
fn gcd_lcm_and_a_number_without_grouped_thousands() {
    let mut s = session();
    block(&mut s, &["g:=gcd(12,16)", "g=", "l:=lcm(4,6,10)", "l=", "x:=4060/2", "x=", "e:=gcd(2.5,5)"]);
    let text = |s: &Session, i: usize| s.formula_overview().blocks[0][i].text.clone();
    assert_eq!((text(&s, 1).as_str(), text(&s, 3).as_str(), text(&s, 5).as_str()), ("g = 4", "l = 60", "x = 2,030"));
    assert!(s.formula_issues[6].issue.is_some(), "not whole numbers");
    s.run("formula.insertValue", &json!({"name": "x"})).unwrap();
    assert_eq!(value_fields(&s), ["2,030"]);
    // The result line and the definition each write their own way.
    s.run("formula.goto", &json!({"line": 5})).unwrap();
    s.run("formula.format", &json!({"thousands": false})).unwrap();
    assert_eq!(text(&s, 5), "x = 2030");
    assert_eq!(value_fields(&s), ["2,030"], "the text follows the definition's line");
    s.run("formula.goto", &json!({"line": 4})).unwrap();
    s.run("formula.format", &json!({"thousands": false})).unwrap();
    s.run("equation.exit", &json!({})).unwrap();
    s.run("references.updateFields", &json!({})).unwrap();
    assert_eq!(value_fields(&s), ["2030"]);
    s.run("formula.goto", &json!({"line": 5})).unwrap();
    s.run("formula.format", &json!({"thousands": null})).unwrap();
    assert_eq!(text(&s, 5), "x = 2,030", "the document's again");
    assert!(s.run("formula.format", &json!({"thousands": "no"})).is_err());
}

/// A speed worked out from a time in minutes can be written in m/s: the result's unit is the
/// person's to choose.
#[test]
fn a_result_is_written_in_the_unit_chosen_for_it() {
    let mut s = session();
    s.run("insert.formula", &json!({})).unwrap();
    for (text, unit) in [("r:=12", Some("m")), ("t:=4", Some("min")), ("v:=2·π·r·32/t", None), ("v=", None)] {
        s.run("equation.type", &json!({"text": text})).unwrap();
        if let Some(u) = unit {
            s.run("formula.insertUnit", &json!({"unit": u})).unwrap();
        }
        s.run("equation.enter", &json!({})).unwrap();
    }
    s.run("equation.enter", &json!({})).unwrap();
    assert_eq!(s.formula_overview().blocks[0][3].text, "v = 603.186 m/min");
    s.run("formula.goto", &json!({"line": 3})).unwrap();
    s.run("formula.resultUnit", &json!({"unit": "m/s"})).unwrap();
    assert_eq!(s.formula_overview().blocks[0][3].text, "v = 10.053 m/s");
}

/// A document's formulas are read as they were written and then follow the region: one written
/// with a decimal point, opened where numbers are written with a comma, calculates the same,
/// with its numbers and argument separators rewritten and its results left to the calculation.
#[test]
fn a_document_written_with_the_other_decimal_separator_still_calculates() {
    let mut s = session();
    block(&mut s, &["a:=2.5", "b:=1250.75", "c:=max(a,b)+0.5", "c=", "h:=1/2", "h="]);
    s.run("formula.input", &json!({"name": "a", "min": 0.5, "max": 9.5})).unwrap();
    s.run("formula.insertValue", &json!({"name": "c"})).unwrap();
    assert_eq!(value_fields(&s), ["1,251.25"]);
    assert_eq!(s.formula_settings().decimal, Some('.'));
    let bytes = warkah_docx::write(&s.doc).unwrap();
    let mut t = Session::new(Document::new());
    t.prefs.region = Some("id-ID".into());
    t.set_document(warkah_docx::read(&bytes).unwrap());
    assert_eq!(formula::formula_texts(&t.doc), ["a≔2,5", "b≔1250,75", "c≔max\u{2061}(a;b)+0,5", "c=1.251,25", "h≔1/2", "h=0,5"]);
    assert!(t.formula_issues.iter().all(|l| l.issue.is_none()), "{:?}", t.formula_issues);
    assert_eq!(t.formula_settings().decimal, Some(','));
    t.run("references.updateFields", &json!({})).unwrap();
    assert_eq!(value_fields(&t), ["1.251,25"]);
    // An input is filled in the region's way, within limits that are numbers, not text.
    assert_eq!(t.formula_input_number("3,5"), Some(3.5));
    t.run("formula.setInput", &json!({"name": "a", "value": 3.5})).unwrap();
    assert_eq!(formula::formula_texts(&t.doc)[0], "a≔3,5");
    assert!(t.run("formula.setInput", &json!({"name": "a", "value": 9.75})).is_err());
    // Back where it came from: a point again.
    let mut back = Session::new(Document::new());
    back.set_document(warkah_docx::read(&warkah_docx::write(&t.doc).unwrap()).unwrap());
    assert_eq!(formula::formula_texts(&back.doc), ["a≔3.5", "b≔1250.75", "c≔max\u{2061}(a,b)+0.5", "c=1,251.25", "h≔1/2", "h=0.5"]);
}

/// A document from before it said which separator its formulas are written with is taken to be
/// in the region's, as it always was, and says so from then on. The separator can be named by
/// hand for a document that was in the other one.
#[test]
fn a_document_that_does_not_name_its_decimal_separator_gets_the_regions() {
    let mut s = session();
    block(&mut s, &["a:=2.5", "a="]);
    s.doc.custom_props.clear();
    let mut t = Session::new(Document::new());
    t.prefs.region = Some("id-ID".into());
    t.set_document(s.doc.clone());
    assert_eq!(t.formula_settings().decimal, Some(','), "taken to be the region's");
    assert!(t.formula_issues[0].issue.is_some(), "which this one was not: 2.5 is no number with a comma");
    // Its author says it was written with a point: it is rewritten and calculates.
    let mut u = Session::new(Document::new());
    u.prefs.region = Some("id-ID".into());
    u.doc = s.doc.clone();
    u.run("formula.settings", &json!({"decimal": "point"})).unwrap();
    assert_eq!(formula::formula_texts(&u.doc), ["a≔2,5", "a=2,5"]);
    assert!(u.formula_issues.iter().all(|l| l.issue.is_none()));
    assert!(u.run("formula.settings", &json!({"decimal": "dash"})).is_err());
}
