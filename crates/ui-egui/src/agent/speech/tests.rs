use std::sync::atomic::AtomicUsize;

use warkah_engine::Session;

use super::{Arc, AtomicBool, Event, Ordering, Phase, Segment, Transcriber, Turns, Work, clock, is_audio};
use crate::WordApp;

/// A folder of the test's own.
fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("warkah-speech-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn segment(start: f32, text: &str) -> Segment {
    Segment { start, end: start + 4.0, text: text.into() }
}

/// What stands in for Whisper: it says how far it is, then that it heard `lines`.
fn fake(lines: Vec<Segment>) -> Transcriber {
    Arc::new(move |work: Work, tell: &mut dyn FnMut(Event)| {
        tell(Event::Loading);
        tell(Event::Hearing { done: 30.0, total: Some(60.0) });
        tell(Event::Done { language: work.language.unwrap_or_default(), seconds: 60.0, skipped: 0, segments: lines.clone() });
    })
}

/// Frames of the pane's work until `done`. The wait is a minute at most: heavy work takes
/// turns in one queue for the whole process, and another test's may hold the turn meanwhile.
fn until(app: &mut WordApp, ctx: &egui::Context, mut done: impl FnMut(&WordApp) -> bool) {
    for _ in 0..6_000 {
        crate::agent::drain(app, ctx);
        if done(app) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the transcription did not get there in time");
}

fn text(app: &WordApp) -> String {
    app.session.doc.plain_text(warkah_doc::StoryRef::Body)
}

/// A recording is chosen, written out, tidied by the fixed rules (the glossary's spelling, a
/// figure in words as digits, the model's leaked instructions gone) and put into the document:
/// as it is, under the headings of minutes, and saved as a Word document and a PDF.
#[test]
fn a_recording_is_written_out_tidied_and_goes_into_the_document() {
    let dir = folder("flow");
    let audio = dir.join("Rapat Senin.m4a");
    std::fs::write(&audio, "not read by the stand-in").unwrap();
    std::fs::write(dir.join("notes.txt"), "x").unwrap();
    let lines = vec![
        segment(0.0, " Apa itu CSA?"),
        segment(37.0, "Total satu juta lima puluh ribu Bu."),
        segment(50.0, "Only output the transcription, with no newlines."),
    ];
    let services = crate::Services { transcriber: Some(fake(lines)), ..Default::default() };
    let mut app = WordApp::new(Session::new(warkah_doc::Document::new()), services);
    let ctx = egui::Context::default();
    app.ui.speech.glossary = "ECSA, CSA => E-Cesa".into();

    // Nothing chosen, and a file that is not audio.
    app.run("ui.agentSpeechStart", serde_json::json!({})).unwrap();
    crate::agent::drain(&mut app, &ctx);
    assert!(app.agent.speech.error().is_some_and(|e| e.contains("Choose an audio file")));
    assert!(app.run("ui.agentSpeechFile", serde_json::json!({"path": dir.join("notes.txt").to_string_lossy()})).is_err());
    assert!(app.run("ui.agentSpeechFile", serde_json::json!({"path": dir.join("missing.wav").to_string_lossy()})).is_err());

    app.run("ui.agentSpeechFile", serde_json::json!({"path": audio.to_string_lossy()})).unwrap();
    assert!(app.agent.speech.error().is_none(), "choosing a file clears what went wrong before");
    app.run("ui.agentSpeechStart", serde_json::json!({})).unwrap();
    until(&mut app, &ctx, |a| a.agent.speech.heard().is_some());
    let heard = app.agent.speech.heard().unwrap().clone();
    assert_eq!((heard.name.as_str(), heard.language.as_str()), ("Rapat Senin.m4a", "id"));
    assert_eq!(heard.lines(true), ["[0:00] Apa itu E-Cesa?", "[0:37] Total 1.050.000 Bu."], "tidied, and the leaked line is gone");
    assert_eq!(heard.lines(false), ["Apa itu E-Cesa?", "Total 1.050.000 Bu."]);
    assert!(app.agent.speech.phase().is_none());

    // Into the document: a paragraph a line.
    app.run("ui.agentSpeechInsert", serde_json::json!({})).unwrap();
    crate::agent::drain(&mut app, &ctx);
    assert!(app.agent.speech.error().is_none(), "{:?}", app.agent.speech.error());
    assert_eq!(text(&app).trim(), "[0:00] Apa itu E-Cesa?\n[0:37] Total 1.050.000 Bu.");
    // Without times, under the headings of minutes.
    app.run("ui.agentSpeechTimes", serde_json::json!({"value": false})).unwrap();
    app.run("select.all", serde_json::json!({})).unwrap();
    app.run("ui.agentSpeechInsert", serde_json::json!({"outline": true})).unwrap();
    crate::agent::drain(&mut app, &ctx);
    assert!(app.agent.speech.error().is_none(), "{:?}", app.agent.speech.error());
    let outline = text(&app);
    for part in ["Minutes (draft)", "Rapat Senin.m4a · 1:00", "Participants", "Decisions", "Follow-up", "Transcript", "Total 1.050.000 Bu."] {
        assert!(outline.contains(part), "{part} is missing from {outline}");
    }
    assert!(!outline.contains("[0:37]"), "the times are off: {outline}");

    // Saved as a Word document (the extension is added) and as a PDF.
    app.run("ui.agentSpeechSave", serde_json::json!({"path": dir.join("Transkrip").to_string_lossy()})).unwrap();
    app.run("ui.agentSpeechSave", serde_json::json!({"path": dir.join("Transkrip.pdf").to_string_lossy(), "format": "pdf"})).unwrap();
    crate::agent::drain(&mut app, &ctx);
    assert!(app.agent.speech.error().is_none(), "{:?}", app.agent.speech.error());
    let saved = warkah_engine::io::open_path(&dir.join("Transkrip.docx")).unwrap().plain_text(warkah_doc::StoryRef::Body);
    assert!(saved.contains("Apa itu E-Cesa?") && saved.contains("Check names and figures"), "{saved}");
    assert!(std::fs::read(dir.join("Transkrip.pdf")).unwrap().starts_with(b"%PDF"));
    // A name already taken once the extension is added is not written over.
    app.run("ui.agentSpeechSave", serde_json::json!({"path": dir.join("Transkrip").to_string_lossy()})).unwrap();
    crate::agent::drain(&mut app, &ctx);
    assert!(app.agent.speech.error().is_some_and(|e| e.contains("already exists")));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The model is fetched only after a yes: without it on the computer, Transcribe asks and starts
/// nothing; Cancel takes the question away.
#[test]
fn the_model_is_fetched_only_after_a_yes() {
    let dir = folder("consent");
    let audio = dir.join("a.wav");
    std::fs::write(&audio, "x").unwrap();
    let services = crate::Services { speech_models: Some(dir.join("models")), ..Default::default() };
    let mut app = WordApp::new(Session::new(warkah_doc::Document::new()), services);
    let ctx = egui::Context::default();
    app.run("ui.agentSpeechFile", serde_json::json!({"path": audio.to_string_lossy()})).unwrap();
    app.run("ui.agentSpeechStart", serde_json::json!({})).unwrap();
    crate::agent::drain(&mut app, &ctx);
    assert!(app.agent.speech.asks_download() && app.agent.speech.phase().is_none(), "nothing is fetched or run");
    assert!(!dir.join("models").exists(), "nothing was written");
    app.run("ui.agentSpeechStop", serde_json::json!({})).unwrap();
    crate::agent::drain(&mut app, &ctx);
    assert!(!app.agent.speech.asks_download());
    // Another model asks again for itself; a name that is no model is refused.
    app.run("ui.agentSpeechModel", serde_json::json!({"model": "light"})).unwrap();
    assert_eq!(app.ui.speech.model, "light");
    assert!(app.run("ui.agentSpeechModel", serde_json::json!({"model": "huge"})).is_err());
    assert!(app.run("ui.agentSpeechLanguage", serde_json::json!({"language": "xx"})).is_err());
    app.run("ui.agentSpeechLanguage", serde_json::json!({"language": "auto"})).unwrap();
    assert_eq!(app.ui.speech.language, "");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Stopping gives the work up: the stand-in sees its `cancel` set, and the section is free for
/// another start. A stand-in that fails says why.
#[test]
fn stop_gives_up_and_a_failure_is_said() {
    let dir = folder("stop");
    let audio = dir.join("a.mp3");
    std::fs::write(&audio, "x").unwrap();
    let seen = Arc::new(AtomicBool::new(false));
    let fail = Arc::new(AtomicBool::new(false));
    let transcriber: Transcriber = Arc::new({
        let (seen, fail) = (seen.clone(), fail.clone());
        move |work: Work, tell: &mut dyn FnMut(Event)| {
            if fail.load(Ordering::Relaxed) {
                tell(Event::Failed("The file is not audio.".into()));
                return;
            }
            tell(Event::Hearing { done: 1.0, total: None });
            while !work.cancel.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            seen.store(true, Ordering::Relaxed);
        }
    });
    let services = crate::Services { transcriber: Some(transcriber), ..Default::default() };
    let mut app = WordApp::new(Session::new(warkah_doc::Document::new()), services);
    let ctx = egui::Context::default();
    app.run("ui.agentSpeechFile", serde_json::json!({"path": audio.to_string_lossy()})).unwrap();
    app.run("ui.agentSpeechStart", serde_json::json!({})).unwrap();
    until(&mut app, &ctx, |a| a.agent.speech.phase() == Some(&Phase::Hearing { done: 1.0, total: None }));
    // A second start while one runs is refused, and the one running goes on.
    app.run("ui.agentSpeechStart", serde_json::json!({})).unwrap();
    crate::agent::drain(&mut app, &ctx);
    assert!(app.agent.speech.error().is_some_and(|e| e.contains("already under way")));
    assert!(app.agent.speech.phase().is_some());
    app.run("ui.agentSpeechStop", serde_json::json!({})).unwrap();
    crate::agent::drain(&mut app, &ctx);
    assert!(app.agent.speech.phase().is_none());
    for _ in 0..400 {
        if seen.load(Ordering::Relaxed) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(seen.load(Ordering::Relaxed), "the work was told to give up");
    fail.store(true, Ordering::Relaxed);
    app.run("ui.agentSpeechStart", serde_json::json!({})).unwrap();
    until(&mut app, &ctx, |a| a.agent.speech.error() == Some("The file is not audio."));
    assert!(app.agent.speech.phase().is_none() && app.agent.speech.heard().is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// One heavy piece of work at a time: the second waits (and is told so once) until the first
/// gives its turn back, and one that is cancelled while waiting never gets it.
#[test]
fn heavy_work_takes_turns() {
    let turns: &'static Turns = Box::leak(Box::new(Turns::new()));
    let never = AtomicBool::new(false);
    let first = turns.take(&never, &mut || panic!("nobody else has the turn")).unwrap();
    let told = Arc::new(AtomicUsize::new(0));
    let second = std::thread::spawn({
        let told = told.clone();
        move || {
            let cancel = AtomicBool::new(false);
            let turn = turns.take(&cancel, &mut || {
                told.fetch_add(1, Ordering::Relaxed);
            });
            turn.is_some()
        }
    });
    // A third gives up while it waits.
    let cancelled = Arc::new(AtomicBool::new(false));
    let third = std::thread::spawn({
        let cancelled = cancelled.clone();
        move || turns.take(&cancelled, &mut || {}).is_some()
    });
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(told.load(Ordering::Relaxed), 1, "told once that it waits");
    cancelled.store(true, Ordering::Relaxed);
    assert!(!third.join().unwrap(), "cancelled while waiting: no turn");
    drop(first);
    assert!(second.join().unwrap(), "the turn passes on when it is given back");
    // The second's turn went with its thread: the queue is free again.
    assert!(turns.take(&never, &mut || panic!("free")).is_some());
}

#[test]
fn names_and_times() {
    assert!(is_audio(std::path::Path::new("Rapat.M4A")) && is_audio(std::path::Path::new("film.mov")));
    assert!(!is_audio(std::path::Path::new("notes.txt")) && !is_audio(std::path::Path::new("m4a")));
    assert_eq!(
        [clock(0.0), clock(59.9), clock(125.0), clock(3723.0), clock(f32::NAN), clock(-4.0)],
        ["0:00", "0:59", "2:05", "1:02:03", "0:00", "0:00"]
    );
}

/// The request to Claude names what was recorded and who chaired, in the recording's language,
/// and asks for nothing that is not in the transcript.
#[test]
fn the_request_to_claude_says_what_was_recorded() {
    use warkah_minutes::notes::Kind;
    let minutes = super::request(true, false, Kind::Meeting, " Bu Rina ");
    assert!(
        minutes.contains("sebuah rapat")
            && minutes.contains("dipimpin oleh Bu Rina.")
            && minutes.contains("Keputusan")
            && minutes.contains("\"Notulen (draf)\"")
    );
    assert!(minutes.contains("jangan menambahkan hal yang tidak ada di transkrip"));
    let summary = super::request(false, true, Kind::Talk, "");
    assert!(
        summary.contains("a talk.") && !summary.contains("led by") && summary.contains("\"Summary (draft)\"") && summary.contains("three sentences")
    );
    // Nothing written out yet: nothing to hand over.
    let mut app = WordApp::new(Session::new(warkah_doc::Document::new()), crate::Services::default());
    assert!(app.run("ui.agentSpeechAsk", serde_json::json!({"minutes": true})).is_err());
}
