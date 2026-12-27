//! Two problem sheets built only from commands, the way a template's author (or the agent)
//! builds one: questions whose numbers are formula values, the numbers marked as inputs with
//! what each allows, checks between them, and the answers on a page of their own at the end.
//!
//! They are the test of the pieces together (values in text, inputs, checks, a formula's own
//! number format, units), and the source of the two sample templates in warkah-support
//! (`templates/`): run with `WARKAH_WRITE_TEMPLATES=<folder>` to write the .docx files there.
//! The wording and the numbers are our own.

use serde_json::{Value, json};
use warkah_doc::{InlineObject, StoryRef};
use warkah_engine::Session;

fn run(s: &mut Session, command: &str, params: Value) {
    s.run(command, &params).unwrap_or_else(|e| panic!("{command} {params}: {e}"));
}

/// A paragraph: text, with `{name}` for the value of the formula variable `name`.
fn para(s: &mut Session, text: &str) {
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let close = rest[open..].find('}').expect("a closing brace") + open;
        if open > 0 {
            run(s, "text.insert", json!({"text": &rest[..open]}));
        }
        run(s, "formula.insertValue", json!({"name": &rest[open + 1..close]}));
        rest = &rest[close + 1..];
    }
    if !rest.is_empty() {
        run(s, "text.insert", json!({"text": rest}));
    }
    run(s, "text.newParagraph", json!({}));
}

fn heading(s: &mut Session, style: &str, text: &str) {
    run(s, "para.style", json!({"style": style}));
    run(s, "text.insert", json!({"text": text}));
    run(s, "text.newParagraph", json!({}));
    run(s, "para.style", json!({"style": "Normal"}));
}

/// A formula block: each line as typed, with the unit to put after it, and whether the line
/// writes its number without grouped thousands.
fn formulas(s: &mut Session, lines: &[(&str, Option<&str>, bool)]) {
    run(s, "insert.formula", json!({}));
    for (text, unit, ungrouped) in lines {
        run(s, "equation.type", json!({"text": text}));
        if let Some(unit) = unit {
            run(s, "formula.insertUnit", json!({"unit": unit}));
        }
        if *ungrouped {
            run(s, "formula.format", json!({"thousands": false}));
        }
        run(s, "equation.enter", json!({}));
    }
    run(s, "equation.enter", json!({}));
}

/// The results of the document's value fields, in order.
fn values(s: &Session) -> Vec<String> {
    let paras = s.doc.paras_with_objects(StoryRef::Body);
    paras.iter().flat_map(|(_, p)| p.objects.iter()).filter_map(InlineObject::doc_variable).map(|(_, result)| result.to_string()).collect()
}

/// What the value fields of the variable `name` show (all the same, or the test fails).
fn shown(s: &Session, name: &str) -> String {
    let paras = s.doc.paras_with_objects(StoryRef::Body);
    let mut of_name =
        paras.iter().flat_map(|(_, p)| p.objects.iter()).filter_map(InlineObject::doc_variable).filter(|(n, _)| *n == name).map(|(_, r)| r);
    let first = of_name.next().unwrap_or_else(|| panic!("no value field for {name}")).to_string();
    assert!(of_name.all(|r| r == first), "{name} shows one value everywhere");
    first
}

fn failing(s: &Session) -> Vec<String> {
    s.formula_checks().into_iter().filter(|c| c.holds != Some(true)).map(|c| c.spec.in_words()).collect()
}

fn write(s: &Session, name: &str) {
    if let Some(dir) = std::env::var_os("WARKAH_WRITE_TEMPLATES") {
        let bytes = warkah_docx::write(&s.doc).unwrap();
        std::fs::write(std::path::Path::new(&dir).join(name), bytes).unwrap();
    }
}

/// Mathematics: a score, a linear model worked backwards from its answer, an infinite
/// geometric path, an arithmetic series.
fn mathematics() -> Session {
    let mut s = Session::new(warkah_doc::Document::new());
    heading(&mut s, "Title", "Latihan TKA Matematika");
    para(
        &mut s,
        "1. Pada sebuah lomba cerdas cermat, jawaban benar bernilai 4, jawaban salah bernilai −2, dan soal yang dilewati bernilai −1. Dari {n} soal, Rani menjawab {d} soal dan {b} di antaranya benar. Berapakah nilai Rani?",
    );
    para(
        &mut s,
        "2. Volume sampah sebuah kota dimodelkan dengan V = {c} + {k}(x − 2020), dengan x menyatakan tahun dan V dalam ton per hari. Pada tahun berapakah volume sampah diperkirakan mencapai {V} ton per hari?",
    );
    para(
        &mut s,
        "3. Sebuah bola dijatuhkan dari ketinggian {h}. Setiap kali memantul, bola mencapai {p}/{q} dari ketinggian sebelumnya. Berapakah panjang seluruh lintasan bola sampai berhenti?",
    );
    para(
        &mut s,
        "4. Umur {z} orang bersaudara membentuk barisan aritmetika. Yang termuda berumur {u} tahun dan yang tertua {w} tahun. Berapakah jumlah umur mereka?",
    );
    run(&mut s, "text.pageBreak", json!({}));
    heading(&mut s, "Heading 1", "Kunci dan Pembahasan");
    para(&mut s, "1. Nilai = benar × 4 + salah × (−2) + dilewati × (−1). Nilai Rani adalah {N}.");
    formulas(&mut s, &[("n:=40", None, false), ("d:=32", None, false), ("b:=25", None, false), ("N:=b·4+(d-b)·(-2)+(n-d)·(-1)", None, false)]);
    para(&mut s, "2. Dari V = c + k(x − 2020) diperoleh x = 2020 + (V − c)/k. Volume itu tercapai pada tahun {X}.");
    formulas(
        &mut s,
        &[
            ("c:=120", None, false),
            ("k:=15", None, false),
            ("T:=2032", None, true),
            ("V:=c+k·(T-2020)", None, false),
            ("X:=2020+(V-c)/k", None, true),
        ],
    );
    para(&mut s, "3. Panjang lintasan = h × (q + p)/(q − p) = {S}.");
    formulas(&mut s, &[("h:=12", Some("m"), false), ("p:=3", None, false), ("q:=5", None, false), ("S:=h·(q+p)/(q-p)", None, false)]);
    para(&mut s, "4. Jumlah = banyak suku/2 × (suku pertama + suku terakhir) = {J} tahun, dengan beda umur {f} tahun.");
    formulas(
        &mut s,
        &[("z:=6", None, false), ("u:=14", None, false), ("w:=34", None, false), ("J:=z/2·(u+w)", None, false), ("f:=(w-u)/(z-1)", None, false)],
    );
    // The empty paragraph a block leaves behind would start a third page.
    run(&mut s, "text.backspace", json!({}));
    for (name, label, min, max, step) in [
        ("n", "Soal 1: jumlah soal", 10.0, 100.0, Some(5.0)),
        ("d", "Soal 1: soal yang dijawab", 0.0, 100.0, None),
        ("b", "Soal 1: jawaban benar", 0.0, 100.0, None),
        ("c", "Soal 2: volume pada 2020 (ton)", 50.0, 500.0, Some(10.0)),
        ("k", "Soal 2: kenaikan per tahun (ton)", 5.0, 50.0, Some(5.0)),
        ("T", "Soal 2: tahun jawaban", 2025.0, 2060.0, None),
        ("h", "Soal 3: ketinggian awal", 2.0, 60.0, None),
        ("p", "Soal 3: pembilang rasio", 1.0, 9.0, None),
        ("q", "Soal 3: penyebut rasio", 2.0, 10.0, None),
        ("z", "Soal 4: banyak bersaudara", 3.0, 9.0, None),
        ("u", "Soal 4: umur termuda", 1.0, 40.0, None),
        ("w", "Soal 4: umur tertua", 5.0, 70.0, None),
    ] {
        run(&mut s, "formula.input", json!({"name": name, "label": label, "min": min, "max": max, "step": step, "integer": true}));
    }
    run(
        &mut s,
        "formula.checks",
        json!({"checks": [
            {"left": "b", "op": "<=", "right": "d", "message": "Soal 1: jawaban benar melebihi soal yang dijawab"},
            {"left": "d", "op": "<=", "right": "n", "message": "Soal 1: soal yang dijawab melebihi jumlah soal"},
            {"left": "p", "op": "<", "right": "q", "message": "Soal 3: rasio pantulan harus kurang dari 1"},
            {"left": "S", "op": "whole", "message": "Soal 3: panjang lintasan tidak bulat"},
            {"left": "u", "op": "<", "right": "w", "message": "Soal 4: umur termuda harus kurang dari umur tertua"},
            {"left": "f", "op": "whole", "message": "Soal 4: beda umur tidak bulat"}
        ]}),
    );
    run(&mut s, "formula.answers", json!({"answers": [{"name": "N"}, {"name": "X"}, {"name": "S"}, {"name": "J"}]}));
    s
}

/// Physics: heat exchanged between two masses of water, a resultant displacement, uniform
/// circular motion with the time given in minutes.
fn physics() -> Session {
    let mut s = Session::new(warkah_doc::Document::new());
    heading(&mut s, "Title", "Latihan TKA Fisika");
    para(
        &mut s,
        "1. Air panas bersuhu {A} °C dituangkan ke dalam {G} air bersuhu {D} °C. Setelah setimbang, suhu campuran menjadi {E} °C. Berapakah massa air panas yang dituangkan?",
    );
    para(
        &mut s,
        "2. Sebuah robot bergerak {a} ke barat, lalu {b} ke utara, kemudian {c} pada arah {g}° dari barat ke utara. Berapakah besar perpindahan robot dari titik awalnya?",
    );
    para(
        &mut s,
        "3. Sebuah benda bergerak melingkar beraturan dengan jari-jari {r}. Dalam {t} menit benda itu menempuh {k} putaran. Berapakah kelajuan linear benda itu?",
    );
    run(&mut s, "text.pageBreak", json!({}));
    heading(&mut s, "Heading 1", "Kunci dan Pembahasan");
    para(
        &mut s,
        "1. Kalor yang dilepas air panas sama dengan kalor yang diterima air dingin, sehingga massa air panas = massa air dingin × (suhu akhir − suhu dingin)/(suhu panas − suhu akhir) = {M}.",
    );
    formulas(
        &mut s,
        &[("A:=90", None, false), ("G:=400", Some("g"), false), ("D:=20", None, false), ("E:=40", None, false), ("M:=G·(E-D)/(A-E)", None, false)],
    );
    para(&mut s, "2. Komponen ke barat {x} dan ke utara {y}. Besar perpindahan = akar dari jumlah kuadrat keduanya = {R}.");
    formulas(
        &mut s,
        &[
            ("a:=4", Some("m"), false),
            ("b:=2", Some("m"), false),
            ("c:=10", Some("m"), false),
            ("g:=37", None, false),
            ("x:=a+c·cos(g)", None, false),
            ("y:=b+c·sin(g)", None, false),
            ("R:=√(x^2+y^2)", None, false),
        ],
    );
    para(&mut s, "3. Waktu tempuh {w}. Kelajuan linear = 2π × jari-jari × banyak putaran / waktu = {v}.");
    formulas(
        &mut s,
        &[("r:=14", Some("m"), false), ("t:=2", None, false), ("k:=30", None, false), ("w:=t·60", Some("s"), false), ("v:=2·π·r·k/w", None, false)],
    );
    for (name, label, min, max, step) in [
        ("A", "Soal 1: suhu air panas (°C)", 50.0, 100.0, Some(5.0)),
        ("G", "Soal 1: massa air dingin", 100.0, 1000.0, Some(50.0)),
        ("D", "Soal 1: suhu air dingin (°C)", 5.0, 30.0, Some(5.0)),
        ("E", "Soal 1: suhu campuran (°C)", 20.0, 80.0, Some(5.0)),
        ("a", "Soal 2: ke barat", 1.0, 20.0, None),
        ("b", "Soal 2: ke utara", 1.0, 20.0, None),
        ("c", "Soal 2: lintasan ketiga", 1.0, 20.0, None),
        ("g", "Soal 2: sudut (°)", 10.0, 80.0, None),
        ("r", "Soal 3: jari-jari", 1.0, 50.0, None),
        ("t", "Soal 3: waktu (menit)", 1.0, 10.0, None),
        ("k", "Soal 3: banyak putaran", 5.0, 120.0, Some(5.0)),
    ] {
        run(&mut s, "formula.input", json!({"name": name, "label": label, "min": min, "max": max, "step": step, "integer": true}));
    }
    run(
        &mut s,
        "formula.checks",
        json!({"checks": [
            {"left": "D", "op": "<", "right": "E", "message": "Soal 1: suhu campuran harus di atas suhu air dingin"},
            {"left": "E", "op": "<", "right": "A", "message": "Soal 1: suhu campuran harus di bawah suhu air panas"},
            {"left": "M", "op": "whole", "message": "Soal 1: massa air panas tidak bulat"}
        ]}),
    );
    run(&mut s, "formula.answers", json!({"answers": [{"name": "M"}, {"name": "R"}, {"name": "v"}]}));
    s
}

#[test]
fn the_mathematics_sheet_follows_its_inputs() {
    let mut s = mathematics();
    assert!(s.formula_issues.iter().all(|l| l.issue.is_none()), "{:?}", s.formula_issues.iter().filter(|l| l.issue.is_some()).collect::<Vec<_>>());
    assert!(!values(&s).iter().any(|v| v.contains('?')), "{:?}", values(&s));
    assert_eq!(s.layout().pages.len(), 2, "the questions on one page, the answers on the next");
    let keys = |s: &Session| ["N", "V", "X", "S", "J", "f"].map(|n| shown(s, n));
    assert_eq!(keys(&s), ["78", "300", "2032", "48 m", "144", "4"]);
    assert_eq!((shown(&s, "h"), shown(&s, "c")), ("12 m".to_string(), "120".to_string()));
    assert_eq!(s.formula_inputs().len(), 12);
    assert!(s.formula_inputs().iter().all(|i| i.issue.is_none()), "{:?}", s.formula_inputs());
    assert_eq!(failing(&s), Vec::<String>::new());
    // Other numbers: the questions and the answers follow, and a year stays a year.
    for (name, value) in [("b", 30), ("k", 20), ("T", 2041), ("h", 20), ("p", 2), ("q", 3), ("z", 5), ("w", 30)] {
        run(&mut s, "formula.setInput", json!({"name": name, "value": value}));
    }
    assert_eq!(keys(&s), ["108", "540", "2041", "100 m", "110", "4"]);
    assert_eq!(failing(&s), Vec::<String>::new());
    // Numbers that make no sense together are named.
    run(&mut s, "formula.setInput", json!({"name": "d", "value": 20}));
    run(&mut s, "formula.setInput", json!({"name": "w", "value": 33}));
    assert_eq!(failing(&s), ["b <= d", "f is a whole number"]);
    assert!(s.run("formula.setInput", &json!({"name": "n", "value": 42})).is_err(), "a multiple of 5");
    write(&mathematics(), "Latihan TKA Matematika.docx");
}

#[test]
fn the_physics_sheet_follows_its_inputs() {
    let mut s = physics();
    assert!(s.formula_issues.iter().all(|l| l.issue.is_none()), "{:?}", s.formula_issues.iter().filter(|l| l.issue.is_some()).collect::<Vec<_>>());
    assert!(!values(&s).iter().any(|v| v.contains('?')), "{:?}", values(&s));
    assert_eq!(s.layout().pages.len(), 2, "the questions on one page, the answers on the next");
    let keys = |s: &Session| ["M", "R", "w", "v"].map(|n| shown(s, n));
    assert_eq!(keys(&s), ["160 g", "14.421 m", "120 s", "21.991 m/s"]);
    assert_eq!(s.formula_inputs().len(), 11);
    assert!(s.formula_inputs().iter().all(|i| i.issue.is_none()), "{:?}", s.formula_inputs());
    assert_eq!(failing(&s), Vec::<String>::new());
    for (name, value) in [("G", 600), ("E", 45), ("c", 5), ("g", 53), ("t", 4), ("k", 60)] {
        run(&mut s, "formula.setInput", json!({"name": name, "value": value}));
    }
    assert_eq!(keys(&s), ["333.333 g", "9.222 m", "240 s", "21.991 m/s"]);
    run(&mut s, "formula.setInput", json!({"name": "E", "value": 20}));
    assert_eq!(failing(&s), ["D < E"]);
    write(&physics(), "Latihan TKA Fisika.docx");
}

/// A sheet opened where numbers are written with a comma shows its numbers that way and still
/// calculates, and keeps its inputs and checks.
#[test]
fn the_sheets_open_in_a_region_with_a_decimal_comma() {
    for sheet in [mathematics(), physics()] {
        let bytes = warkah_docx::write(&sheet.doc).unwrap();
        let mut s = Session::new(warkah_doc::Document::new());
        s.prefs.region = Some("id-ID".into());
        s.set_document(warkah_docx::read(&bytes).unwrap());
        s.run("references.updateFields", &json!({})).unwrap();
        assert!(
            s.formula_issues.iter().all(|l| l.issue.is_none()),
            "{:?}",
            s.formula_issues.iter().filter(|l| l.issue.is_some()).collect::<Vec<_>>()
        );
        assert!(!values(&s).iter().any(|v| v.contains('?') || v.contains('.')), "{:?}", values(&s));
        assert_eq!(s.formula_inputs().len(), sheet.formula_inputs().len());
        assert_eq!(failing(&s), Vec::<String>::new());
    }
}

/// The answer key of a packets document: its rows, each a list of cell texts.
fn key_rows(s: &Session) -> Vec<Vec<String>> {
    let table = s.doc.body.iter().find_map(|b| match &**b {
        warkah_doc::Block::Table(t) => Some(t),
        _ => None,
    });
    let cell = |c: &warkah_doc::Cell| c.blocks.iter().filter_map(|b| b.as_para()).map(|p| p.text.clone()).collect::<Vec<_>>().join(" ");
    table.expect("an answer key").rows.iter().map(|r| r.cells.iter().map(cell).collect()).collect()
}

/// The whole numbers in `text`, in their order.
fn numbers(text: &str) -> Vec<i64> {
    text.split(|c: char| !c.is_ascii_digit()).filter(|n| !n.is_empty()).map(|n| n.parse().unwrap()).collect()
}

/// Packets of the mathematics sheet: three sets of the same questions with other numbers, each
/// a section with its letter in the title and the footer, the numbers plain text, and one key
/// whose answers are the ones the packet's own numbers give.
#[test]
fn packets_of_the_mathematics_sheet() {
    let sheet = mathematics();
    let mut s = mathematics();
    let id = s.document_id();
    let made = s.run("formula.packets", &json!({"count": 3, "seed": 7})).unwrap();
    assert_eq!(made, json!({"packets": 3, "answers": 4}));
    assert_ne!(s.document_id(), id, "the packets are a new document");
    assert_eq!(s.undo_depth(), 0);

    // Nothing in it follows a formula any more.
    assert!(values(&s).is_empty(), "no value fields");
    assert!(s.formula_inputs().is_empty() && s.formula_checks().is_empty() && s.formula_answers().is_empty());
    let text = s.doc.plain_text(StoryRef::Body);
    assert!(!text.contains("Kunci dan Pembahasan"), "the worked answers stay in the sheet");
    for packet in ["Packet A", "Packet B", "Packet C"] {
        assert_eq!(text.matches(&format!("Latihan TKA Matematika – {packet}")).count(), 1, "{packet} in a title");
    }
    // Each packet is a section with its own footer; the key is the last section.
    let sections: Vec<u32> = s.doc.body.iter().filter_map(|b| b.as_para()?.section.as_ref()?.footers.default).collect();
    assert_eq!(sections.len(), 3);
    let footers: Vec<String> = sections.iter().map(|id| s.doc.plain_text(StoryRef::Part(*id))).collect();
    assert_eq!(footers, ["Packet A", "Packet B", "Packet C"]);
    let key_footer = s.doc.last_section.footers.default.expect("the key's own footer");
    assert_eq!(s.doc.plain_text(StoryRef::Part(key_footer)), "Answer key");
    assert_eq!(s.layout().pages.len(), 4, "a page for each packet and one for the key");

    let key = key_rows(&s);
    assert_eq!(key[0], ["No.", "Packet A", "Packet B", "Packet C"]);
    assert_eq!(key.iter().map(|r| r[0].as_str()).collect::<Vec<_>>(), ["No.", "1", "2", "3", "4"]);
    // Packet A has the sheet's own numbers.
    assert_eq!(key.iter().skip(1).map(|r| r[1].as_str()).collect::<Vec<_>>(), ["78", "2032", "48 m", "144"]);
    // The packets differ, and each answer is the one its packet's numbers give: question 4 is
    // z people aged from u to w, and their ages add up to z/2 × (u + w).
    let fourth: Vec<&str> = text.split('\n').filter(|l| l.starts_with("4. Umur")).collect();
    assert_eq!(fourth.len(), 3);
    assert!(fourth[0] != fourth[1] && fourth[1] != fourth[2] && fourth[0] != fourth[2], "{fourth:?}");
    for (k, question) in fourth.iter().enumerate() {
        let n = numbers(question);
        let (z, u, w) = (n[1], n[2], n[3]);
        assert_eq!(key[4][k + 1], (z * (u + w) / 2).to_string(), "{question}");
        assert!(u < w && (w - u) % (z - 1) == 0, "the sheet's checks hold: {question}");
    }

    // The same seed makes the same packets; another seed, other ones.
    let again = |seed: u64| {
        let mut s = mathematics();
        s.run("formula.packets", &json!({"count": 3, "seed": seed})).unwrap();
        s.doc.plain_text(StoryRef::Body)
    };
    assert_eq!(again(7), text);
    assert_ne!(again(8), text);

    // Saved to a file, the sheet stays the open document, unchanged.
    let dir = std::env::temp_dir().join(format!("warkah-packets-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("packets.docx");
    let mut s = mathematics();
    let id = s.document_id();
    s.run("formula.packets", &json!({"count": 2, "path": path.to_str().unwrap()})).unwrap();
    assert_eq!(s.document_id(), id);
    assert!(s.doc == sheet.doc, "the sheet is as it was");
    let saved = warkah_docx::read(&std::fs::read(&path).unwrap()).unwrap();
    assert!(saved.plain_text(StoryRef::Body).contains("Packet B"));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The physics sheet in a region that writes Indonesian: the packets and the key are named in
/// it, and the numbers carry their units and a decimal comma.
#[test]
fn packets_of_the_physics_sheet_where_indonesian_is_written() {
    let mut s = physics();
    s.prefs.region = Some("id-ID".into());
    s.run("references.updateFields", &json!({})).unwrap();
    s.run("formula.packets", &json!({"count": 2, "seed": 3})).unwrap();
    let text = s.doc.plain_text(StoryRef::Body);
    assert!(text.contains("Latihan TKA Fisika – Paket B") && text.contains("Kunci Jawaban"), "{text}");
    let key = key_rows(&s);
    assert_eq!(key[0], ["No.", "Paket A", "Paket B"]);
    assert_eq!(key.iter().skip(1).map(|r| r[1].as_str()).collect::<Vec<_>>(), ["160 g", "14,421 m", "21,991 m/s"]);
    assert!(key.iter().skip(1).all(|r| r[2].contains(' ') && !r[2].contains('?')), "{key:?}");
    assert!(!key[1][2].contains(','), "the sheet's check keeps the mass a whole number: {key:?}");
    // The labels can be given.
    let mut s = physics();
    s.run("formula.packets", &json!({"count": 2, "label": "Set", "keyTitle": "Answers"})).unwrap();
    assert_eq!(key_rows(&s)[0], ["No.", "Set A", "Set B"]);
    assert!(s.doc.plain_text(StoryRef::Body).contains("Answers"));
}

/// What a sheet needs before packets are made of it, and the key of a sheet that names no
/// answers.
#[test]
fn packets_need_inputs_a_page_break_and_room_to_draw() {
    let mut s = mathematics();
    assert!(s.run("formula.packets", &json!({"count": 1})).is_err());
    assert!(s.run("formula.packets", &json!({"count": 11})).is_err());
    // No answers named: every variable the answer pages show that is not an input.
    s.run("formula.answers", &json!({"answers": []})).unwrap();
    s.run("formula.packets", &json!({"count": 2})).unwrap();
    let key = key_rows(&s);
    assert_eq!(key.iter().skip(1).map(|r| r[1].as_str()).collect::<Vec<_>>(), ["78", "2032", "48 m", "144", "4"]);

    // Numbers that break a check make no packet A.
    let mut s = mathematics();
    run(&mut s, "formula.setInput", json!({"name": "w", "value": 33}));
    let err = s.run("formula.packets", &json!({})).unwrap_err().to_string();
    assert!(err.contains("f is a whole number"), "{err}");

    // No inputs; and formulas with no page break before them.
    let mut s = Session::new(warkah_doc::Document::new());
    para(&mut s, "Berapakah {y}?");
    formulas(&mut s, &[("x:=2", None, false), ("y:=x·3", None, false)]);
    assert!(s.run("formula.packets", &json!({})).unwrap_err().to_string().contains("no inputs"));
    run(&mut s, "formula.input", json!({"name": "x", "min": 1, "max": 9, "integer": true}));
    assert!(s.run("formula.packets", &json!({})).unwrap_err().to_string().contains("page of their own"));
    // An input with one value only has nothing to draw.
    let mut s = Session::new(warkah_doc::Document::new());
    para(&mut s, "Berapakah {y}?");
    run(&mut s, "text.pageBreak", json!({}));
    para(&mut s, "Jawab: {y}");
    formulas(&mut s, &[("x:=2", None, false), ("y:=x·3", None, false)]);
    run(&mut s, "formula.input", json!({"name": "x", "min": 2, "max": 2, "integer": true}));
    assert!(s.run("formula.packets", &json!({})).unwrap_err().to_string().contains("range to draw from"));
    run(&mut s, "formula.input", json!({"name": "x", "min": 2, "max": 3, "integer": true}));
    // Two values make two packets, not three.
    assert!(s.run("formula.packets", &json!({"count": 3})).unwrap_err().to_string().contains("Packet C"));
    s.run("formula.packets", &json!({"count": 2})).unwrap();
    assert_eq!(key_rows(&s), [["No.", "Packet A", "Packet B"], ["1", "6", "9"]]);
    assert!(s.doc.plain_text(StoryRef::Body).starts_with("Packet A\nBerapakah 6?"), "{:?}", s.doc.plain_text(StoryRef::Body));
}

/// Mathematics with options: two questions of the sheet above, each with five options. The
/// first has two wrong answers of its own (the penalties forgotten; the skipped questions
/// forgotten), the second one (the halving forgotten); the rest are numbers around the answer.
fn multiple_choice() -> Session {
    let mut s = Session::new(warkah_doc::Document::new());
    heading(&mut s, "Title", "Latihan TKA Matematika Pilihan Ganda");
    para(
        &mut s,
        "1. Pada sebuah lomba cerdas cermat, jawaban benar bernilai 4, jawaban salah bernilai −2, dan soal yang dilewati bernilai −1. Dari {n} soal, Rani menjawab {d} soal dan {b} di antaranya benar. Nilai Rani adalah ….",
    );
    run(&mut s, "formula.insertChoices", json!({"name": "N"}));
    para(
        &mut s,
        "2. Umur {z} orang bersaudara membentuk barisan aritmetika. Yang termuda berumur {u} tahun dan yang tertua {w} tahun. Jumlah umur mereka adalah … tahun.",
    );
    run(&mut s, "formula.insertChoices", json!({"name": "J"}));
    run(&mut s, "text.pageBreak", json!({}));
    heading(&mut s, "Heading 1", "Kunci dan Pembahasan");
    run(&mut s, "text.insert", json!({"text": "1. Jawaban: "}));
    run(&mut s, "formula.insertKey", json!({"name": "N"}));
    para(&mut s, ". Nilai = benar × 4 + salah × (−2) + dilewati × (−1) = {N}. Pengecoh: tanpa pengurangan {p}, tanpa soal yang dilewati {q}.");
    formulas(
        &mut s,
        &[
            ("n:=40", None, false),
            ("d:=32", None, false),
            ("b:=25", None, false),
            ("N:=b·4+(d-b)·(-2)+(n-d)·(-1)", None, false),
            ("p:=b·4", None, false),
            ("q:=b·4+(d-b)·(-2)", None, false),
        ],
    );
    run(&mut s, "text.insert", json!({"text": "2. Jawaban: "}));
    run(&mut s, "formula.insertKey", json!({"name": "J"}));
    para(&mut s, ". Jumlah = banyak suku/2 × (suku pertama + suku terakhir) = {J}, dengan beda umur {f} tahun. Pengecoh: lupa membagi dua {k}.");
    formulas(
        &mut s,
        &[
            ("z:=6", None, false),
            ("u:=14", None, false),
            ("w:=34", None, false),
            ("J:=z/2·(u+w)", None, false),
            ("f:=(w-u)/(z-1)", None, false),
            ("k:=z·(u+w)", None, false),
        ],
    );
    run(&mut s, "text.backspace", json!({}));
    for (name, label, min, max, step) in [
        ("n", "Soal 1: jumlah soal", 10.0, 100.0, Some(5.0)),
        ("d", "Soal 1: soal yang dijawab", 0.0, 100.0, None),
        ("b", "Soal 1: jawaban benar", 0.0, 100.0, None),
        ("z", "Soal 2: banyak bersaudara", 3.0, 9.0, None),
        ("u", "Soal 2: umur termuda", 1.0, 40.0, None),
        ("w", "Soal 2: umur tertua", 5.0, 70.0, None),
    ] {
        run(&mut s, "formula.input", json!({"name": name, "label": label, "min": min, "max": max, "step": step, "integer": true}));
    }
    run(
        &mut s,
        "formula.checks",
        json!({"checks": [
            {"left": "b", "op": "<", "right": "d", "message": "Soal 1: harus ada jawaban yang salah"},
            {"left": "d", "op": "<", "right": "n", "message": "Soal 1: harus ada soal yang dilewati"},
            {"left": "u", "op": "<", "right": "w", "message": "Soal 2: umur termuda harus kurang dari umur tertua"},
            {"left": "f", "op": "whole", "message": "Soal 2: beda umur tidak bulat"}
        ]}),
    );
    run(&mut s, "formula.answers", json!({"answers": [{"name": "N", "wrong": ["p", "q"]}, {"name": "J", "wrong": ["k"]}]}));
    s
}

/// The lines of options under the questions of a sheet or of its packets: `A. …` to `E. …`,
/// five to a question.
fn option_lines(s: &Session) -> Vec<Vec<String>> {
    let text = s.doc.plain_text(StoryRef::Body);
    let lines: Vec<String> =
        text.split('\n').filter(|l| l.len() > 3 && l.as_bytes()[1] == b'.' && (b'A'..=b'E').contains(&l.as_bytes()[0])).map(str::to_string).collect();
    lines.chunks(5).map(<[String]>::to_vec).collect()
}

/// A question's options: the right answer once, the author's wrong answers, numbers around
/// it; the key names the letter the right one stands at; and the options follow the inputs.
#[test]
fn a_question_has_five_options_and_the_key_its_letter() {
    let mut s = multiple_choice();
    assert!(s.formula_issues.iter().all(|l| l.issue.is_none()), "{:?}", s.formula_issues.iter().filter(|l| l.issue.is_some()).collect::<Vec<_>>());
    assert!(!values(&s).iter().any(|v| v.contains('?')), "{:?}", values(&s));
    assert_eq!(failing(&s), Vec::<String>::new());
    let check = |s: &Session, answer: &str, right: &str, wrong: &[&str]| {
        let c = s.formula_choices(answer).unwrap();
        assert_eq!(c.options.len(), 5, "{c:?}");
        assert_eq!(c.options[c.correct], right, "{c:?}");
        assert_eq!(c.options.iter().filter(|o| *o == right).count(), 1, "the right answer once: {c:?}");
        let mut sorted = c.options.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), 5, "five different options: {c:?}");
        assert!(wrong.iter().all(|w| c.options.contains(&w.to_string())), "the author's wrong answers: {c:?}");
        c
    };
    // 25 right, 7 wrong, 8 skipped: 78; without the penalties 100, without the skipped 86.
    let n = check(&s, "N", "78", &["100", "86"]);
    let j = check(&s, "J", "144", &["288"]);
    // What the text shows is those options in that order, and the key their letters.
    let shown = option_lines(&s);
    assert_eq!(shown.len(), 2);
    for (lines, c) in shown.iter().zip([&n, &j]) {
        let expected: Vec<String> = c.options.iter().zip('A'..='E').map(|(o, l)| format!("{l}. {o}")).collect();
        assert_eq!(lines, &expected);
    }
    let letter = |c: &warkah_engine::cmd::equation::packets::Choices| char::from(b'A' + c.correct as u8).to_string();
    let text = s.doc.plain_text(StoryRef::Body);
    assert!(text.contains(&format!("1. Jawaban: {}.", letter(&n))) && text.contains(&format!("2. Jawaban: {}.", letter(&j))), "{text}");
    // The numbers around an answer are whole and above zero, at an even step.
    let around: Vec<i64> = n.options.iter().filter(|o| !["78", "100", "86"].contains(&o.as_str())).map(|o| o.parse().unwrap()).collect();
    assert!(around.iter().all(|a| *a > 0 && (a - 78) % 4 == 0), "{around:?}");

    // Other numbers: the options follow.
    run(&mut s, "formula.setInput", json!({"name": "b", "value": 30}));
    check(&s, "N", "108", &["120", "116"]);
    assert!(option_lines(&s)[0].iter().any(|l| l.ends_with(" 108")), "{:?}", option_lines(&s));
    // Another seed moves the right answer of at least one of twenty draws, and never loses it.
    let before = s.formula_choices("N").unwrap().correct;
    let mut moved = false;
    for seed in 1..=20 {
        run(&mut s, "formula.answers", json!({"answers": [{"name": "N", "wrong": ["p", "q"]}, {"name": "J", "wrong": ["k"]}], "seed": seed}));
        moved |= check(&s, "N", "108", &["120", "116"]).correct != before;
    }
    assert!(moved);

    // It is written to a file and read back with its options, and Update Fields keeps them.
    let sheet = multiple_choice();
    let bytes = warkah_docx::write(&sheet.doc).unwrap();
    let mut s = Session::new(warkah_doc::Document::new());
    s.set_document(warkah_docx::read(&bytes).unwrap());
    assert_eq!(option_lines(&s), option_lines(&sheet));
    s.run("references.updateFields", &json!({})).unwrap();
    assert_eq!(option_lines(&s), option_lines(&sheet));
    assert_eq!(s.formula_answers(), sheet.formula_answers());
    write(&sheet, "Latihan TKA Matematika Pilihan Ganda.docx");
}

/// A wrong answer that comes out the same as the right one, or as another, is left out, and a
/// number takes its place; an answer near zero gets no option at or below zero; a year's
/// neighbours are years; an answer with a unit and decimals keeps both in every option.
#[test]
fn options_are_five_different_ones_written_like_the_answer() {
    let mut s = Session::new(warkah_doc::Document::new());
    formulas(
        &mut s,
        &[
            ("a:=2", None, false),
            ("S:=a·2", None, false),
            ("T:=a+2", None, false),
            ("U:=a^2", None, false),
            ("Y:=2030+a", None, true),
            ("L:=7.25·a", Some("m"), false),
            ("o:=a-2", None, false),
        ],
    );
    run(&mut s, "formula.answers", json!({"answers": [{"name": "S", "wrong": ["T", "U", "a", "nothing"]}]}));
    let s_options = s.formula_choices("S").unwrap();
    assert_eq!(s_options.options.len(), 5);
    assert_eq!(s_options.options.iter().filter(|o| *o == "4").count(), 1, "{s_options:?}");
    assert!(s_options.options.contains(&"2".to_string()), "{s_options:?}");
    assert!(s_options.options.iter().all(|o| o.parse::<i64>().unwrap() > 0), "{s_options:?}");
    let years = s.formula_choices("Y").unwrap();
    let mut y: Vec<i64> = years.options.iter().map(|o| o.parse().unwrap()).collect();
    y.sort();
    assert!(y.windows(2).all(|w| w[1] - w[0] == 1) && y.contains(&2032), "{y:?}");
    let lengths = s.formula_choices("L").unwrap();
    assert_eq!(lengths.options[lengths.correct], "14.5 m");
    assert!(lengths.options.iter().all(|o| o.ends_with(" m")), "{lengths:?}");
    let zero = s.formula_choices("o").unwrap();
    assert!(zero.options.iter().all(|o| o.parse::<i64>().unwrap() >= 0) && zero.options.len() == 5, "{zero:?}");
    assert_eq!(s.formula_choices("nothing"), None);
    // A name that is no answer's, and a place that is no option's.
    assert!(s.run("formula.insertChoices", &json!({"name": "a|b"})).is_err());
    assert!(s.run("formula.insertKey", &json!({"name": ""})).is_err());
    run(&mut s, "formula.insertValue", json!({"name": "choice:S:9"}));
    run(&mut s, "formula.insertValue", json!({"name": "key:nothing"}));
    assert_eq!(values(&s), ["[S?]", "[nothing?]"]);
}

/// Packets of a sheet with options: every packet has its own numbers and its own order of
/// options, the right answer is among each question's five, and the key holds its letter.
#[test]
fn packets_of_a_sheet_with_options_have_letters_in_the_key() {
    let mut s = multiple_choice();
    s.run("formula.packets", &json!({"count": 4, "seed": 11})).unwrap();
    let key = key_rows(&s);
    assert_eq!(key[0], ["No.", "Packet A", "Packet B", "Packet C", "Packet D"]);
    let text = s.doc.plain_text(StoryRef::Body);
    let first: Vec<&str> = text.split('\n').filter(|l| l.starts_with("1. Pada")).collect();
    let second: Vec<&str> = text.split('\n').filter(|l| l.starts_with("2. Umur")).collect();
    let options = option_lines(&s);
    assert_eq!((first.len(), second.len(), options.len()), (4, 4, 8));
    let mut letters = Vec::new();
    for k in 0..4 {
        // Question 1: n questions, d answered, b right. Question 2: z people aged u to w.
        let n1 = numbers(first[k]);
        let (n, d, b) = (n1[4], n1[5], n1[6]);
        let right1 = b * 4 - (d - b) * 2 - (n - d);
        let n2 = numbers(second[k]);
        let right2 = n2[1] * (n2[2] + n2[3]) / 2;
        for (row, right, lines) in [(1, right1, &options[2 * k]), (2, right2, &options[2 * k + 1])] {
            let letter = &key[row][k + 1];
            assert!(["A", "B", "C", "D", "E"].contains(&letter.as_str()), "{key:?}");
            let line = lines.iter().find(|l| l.starts_with(&format!("{letter}. "))).unwrap();
            assert_eq!(line[3..].replace('−', "-"), right.to_string(), "packet {k}, question {row}: {lines:?}");
            assert_eq!(lines.iter().filter(|l| l[3..].replace('−', "-") == right.to_string()).count(), 1, "{lines:?}");
            letters.push(letter.clone());
        }
    }
    letters.sort();
    letters.dedup();
    assert!(letters.len() > 1, "the right answer does not stand at one letter in every packet");
    assert!(values(&s).is_empty(), "the options are plain text in a packet");
}
