use std::sync::atomic::AtomicUsize;

use serde_json::json;
use warkah_engine::Session;
use warkah_minutes::{Engine, Facts, State};

use super::{Arc, AtomicBool, Doing, Ordering, PartState, Shared, Step, spoken, stamp};
use crate::WordApp;
use crate::dialogs::Dialog;

/// What stands in for the engine: installing takes a moment and says how far it is; it hears
/// the same sentence in every piece and drafts the same notes for every stretch.
#[derive(Default)]
struct Fake {
    installed: AtomicBool,
    sessions: AtomicUsize,
}

struct FakeSession(Arc<Fake>);

impl Drop for FakeSession {
    fn drop(&mut self) {
        // Letting a real engine go takes a moment (its process is stopped). The work is said to
        // be done only after that, or what follows it could find the engine still in use.
        std::thread::sleep(std::time::Duration::from_millis(40));
        self.0.sessions.fetch_sub(1, Ordering::Relaxed);
    }
}

impl warkah_minutes::Session for FakeSession {
    fn hear(&mut self, samples: &[f32], language: &str) -> Result<String, String> {
        assert!(samples.len() <= 30 * warkah_transcribe::RATE && language == "id");
        Ok(" Anggaran CSA satu juta lima puluh ribu. Only output the transcription, with no newlines.".into())
    }

    fn write(&mut self, prompt: &str, max: u32, _cancel: &AtomicBool) -> Result<String, String> {
        assert!(prompt.contains("dipimpin oleh Bu Rina") && prompt.contains("Anggaran E-Cesa 1.050.000.") && !prompt.contains("[00:"));
        assert_eq!(max, warkah_minutes::notes::ANSWER);
        Ok("## Pokok bahasan\n- Anggaran E-Cesa\n\nKeputusan:\n- Anggaran disetujui\n\nTindak lanjut:\n- Pak Aldi - menyusun rincian - Jumat\n\nAngka penting:\n- 1.050.000 rupiah".into())
    }
}

struct FakeEngine(Arc<Fake>);

impl Engine for FakeEngine {
    fn state(&self) -> State {
        let on = self.0.installed.load(Ordering::Relaxed);
        State { available: true, engine: on, model: on, current: on, used: 6_100_000_000 }
    }

    fn facts(&self) -> Facts {
        Facts { engine_size: 1_800_000_000, model_size: 4_800_000_000, free_disk: Some(52 << 30), memory: Some(16 << 30) }
    }

    fn install(&self, cancel: &AtomicBool, tell: &mut dyn FnMut(Step)) -> Result<(), String> {
        tell(Step::Engine { done: 900_000_000, total: 1_800_000_000 });
        tell(Step::Model { done: 2_100_000_000, total: 4_800_000_000 });
        if cancel.load(Ordering::Relaxed) {
            return Err(warkah_minutes::STOPPED.into());
        }
        tell(Step::Verify);
        self.0.installed.store(true, Ordering::Relaxed);
        Ok(())
    }

    fn remove(&self) -> Result<(), String> {
        self.0.installed.store(false, Ordering::Relaxed);
        Ok(())
    }

    fn open(&self) -> Result<Box<dyn warkah_minutes::Session>, String> {
        self.0.sessions.fetch_add(1, Ordering::Relaxed);
        Ok(Box::new(FakeSession(self.0.clone())))
    }
}

/// The wait is a minute at most: heavy work takes turns in one queue for the whole process,
/// and another test's (a window's transcription) may hold the turn meanwhile.
fn until(app: &mut WordApp, ctx: &egui::Context, what: &str, mut done: impl FnMut(&WordApp) -> bool) {
    for _ in 0..12_000 {
        crate::agent::drain(app, ctx);
        if done(app) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("did not get there in time: {what} ({:?})", app.agent.offline.error());
}

fn text(app: &WordApp) -> String {
    app.session.doc.plain_text(warkah_doc::StoryRef::Body)
}

/// The whole of it with a stand-in engine: the ribbon's button asks to install first, then
/// shows the pages; a recording is written out in pieces, tidied by the fixed rules; minutes
/// are drafted a stretch at a time, put together by rule and land in the document; the engine
/// is in use only while there is work.
#[test]
fn a_recording_becomes_minutes_on_this_computer() {
    let dir = std::env::temp_dir().join(format!("warkah-offline-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // 65 seconds of a tone: three pieces.
    let tone: Vec<f32> = (0..65 * warkah_transcribe::RATE).map(|i| (i as f32 * 0.05).sin() * 0.3).collect();
    let audio = dir.join("Rapat anggaran.wav");
    std::fs::write(&audio, warkah_minutes::wav::encode(&tone)).unwrap();

    let fake = Arc::new(Fake::default());
    let shared = Shared::new(Arc::new(FakeEngine(fake.clone())));
    let services = crate::Services { minutes: Some(shared.clone()), ..Default::default() };
    let mut app = WordApp::new(Session::new(warkah_doc::Document::new()), services);
    let ctx = egui::Context::default();
    app.ui.speech.glossary = "ECSA, CSA => E-Cesa".into();

    // Not installed: nothing starts, and the button shows installing.
    app.run("ui.agentMinutesFile", json!({"path": audio.to_string_lossy()})).unwrap();
    app.run("ui.agentMinutesStart", json!({})).unwrap();
    crate::agent::drain(&mut app, &ctx);
    assert!(app.agent.offline.error().is_some_and(|e| e.contains("not installed")) && !app.agent.offline.running());
    assert_eq!(app.run("ui.agentMinutes", json!({})).unwrap()["setup"], true);
    assert!(matches!(app.dialog, Some(Dialog::Minutes { setup: true, .. })));
    assert!(app.run("ui.agentMinutesPage", json!({"page": "nowhere"})).is_err());

    // Install: it says how far it is, ends ready, and Continue shows the pages.
    app.run("ui.agentMinutesInstall", json!({})).unwrap();
    until(&mut app, &ctx, "installed", |_| shared.setup().done);
    assert!(!shared.setup().running && shared.setup().step == Some(Step::Verify) && shared.setup().error.is_none());
    assert_eq!(app.run("ui.agentMinutesContinue", json!({})).unwrap()["ready"], true);
    assert!(matches!(&app.dialog, Some(Dialog::Minutes { setup: false, page }) if page == "upload"));
    assert!(!shared.setup().done, "gone on from there");
    app.run("ui.agentMinutesPage", json!({"page": "engine"})).unwrap();
    assert!(matches!(&app.dialog, Some(Dialog::Minutes { page, .. }) if page == "engine"));

    // The recording is written out, a piece at a time.
    assert_eq!(app.agent.offline.seconds().map(f32::round), Some(65.0));
    app.run("ui.agentMinutesStart", json!({})).unwrap();
    until(&mut app, &ctx, "heard", |a| a.agent.offline.heard());
    let lines: Vec<String> = app.agent.offline.text.lines().map(str::to_string).collect();
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert_eq!(lines[0], "[00:00] Anggaran E-Cesa 1.050.000.", "the glossary's spelling, the figure in digits, the leaked line gone");
    assert!(lines[1].starts_with("[00:2") && lines[2].starts_with("[00:5"), "cut near half a minute, where it is quiet: {lines:?}");
    assert!(app.agent.offline.parts().iter().all(|p| p.state == PartState::Done) && app.agent.offline.doing().is_none());
    assert_eq!(fake.sessions.load(Ordering::Relaxed), 0, "the engine is let go when the work is done");

    // The user corrects it; minutes are drafted from the corrected text and the dialog closes.
    app.run("ui.agentMinutesLeader", json!({"text": "Bu Rina"})).unwrap();
    app.run("ui.agentMinutesWrite", json!({"minutes": true})).unwrap();
    assert!(app.dialog.is_none(), "the draft arrives in the document");
    crate::agent::drain(&mut app, &ctx);
    assert!(app.agent.offline.running() && app.agent.offline.doing() != Some(Doing::Hearing));
    until(&mut app, &ctx, "drafted", |a| !a.agent.offline.running());
    assert!(app.agent.offline.error().is_none(), "{:?}", app.agent.offline.error());
    let doc = text(&app);
    let expected = [
        "Notulen (draf)",
        "Rekaman: Rapat anggaran.wav",
        "Jenis acara: Rapat",
        "Pemimpin rapat: Bu Rina",
        "Pokok bahasan",
        "Anggaran disetujui",
        "Pak Aldi - menyusun rincian - Jumat",
        "1.050.000 rupiah",
    ];
    let missing: Vec<&str> = expected.into_iter().filter(|e| !doc.contains(e)).collect();
    assert!(missing.is_empty(), "{missing:?} missing from:\n{doc}");
    assert_eq!(doc.matches("Anggaran disetujui").count(), 1);
    assert_eq!(fake.sessions.load(Ordering::Relaxed), 0);

    kept_and_removed(&mut app, &ctx, &dir);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The transcript goes into the document and out as a Word document; once the engine is
/// removed, the next open asks to install again.
fn kept_and_removed(app: &mut WordApp, ctx: &egui::Context, dir: &std::path::Path) {
    // The transcript goes into the document, and out as a Word document.
    app.run("ui.agentMinutesInsert", json!({})).unwrap();
    let saved = dir.join("transkrip");
    app.run("ui.agentMinutesSave", json!({"path": saved.to_string_lossy()})).unwrap();
    crate::agent::drain(app, ctx);
    assert!(app.agent.offline.error().is_none(), "{:?}", app.agent.offline.error());
    assert!(text(app).contains("[00:00] Anggaran E-Cesa 1.050.000."));
    assert!(std::fs::metadata(dir.join("transkrip.docx")).unwrap().len() > 1000);

    // Removed: the next open asks to install again.
    app.run("ui.agentMinutesRemove", json!({})).unwrap();
    assert_eq!(app.run("ui.agentMinutes", json!({})).unwrap()["setup"], true);
}

/// Stopping gives the work up without calling it a failure, and what does not fit is said.
#[test]
fn stopping_and_what_cannot_be_done() {
    let dir = std::env::temp_dir().join(format!("warkah-offline-stop-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let fake = Arc::new(Fake::default());
    fake.installed.store(true, Ordering::Relaxed);
    let shared = Shared::new(Arc::new(FakeEngine(fake.clone())));
    let mut app = WordApp::new(Session::new(warkah_doc::Document::new()), crate::Services { minutes: Some(shared), ..Default::default() });
    let ctx = egui::Context::default();
    assert_eq!(app.run("ui.agentMinutes", json!({})).unwrap()["setup"], false);

    std::fs::write(dir.join("notes.txt"), "x").unwrap();
    assert!(app.run("ui.agentMinutesFile", json!({"path": dir.join("notes.txt").to_string_lossy()})).is_err());
    assert!(app.run("ui.agentMinutesKind", json!({"kind": "party"})).is_err());
    app.run("ui.agentMinutesStart", json!({})).unwrap();
    crate::agent::drain(&mut app, &ctx);
    assert!(app.agent.offline.error().is_some_and(|e| e.contains("Choose an audio file")));
    app.run("ui.agentMinutesWrite", json!({})).unwrap();
    crate::agent::drain(&mut app, &ctx);
    assert!(app.agent.offline.error().is_some_and(|e| e.contains("no transcript")));

    // A file that is not sound, whatever its name says.
    let broken = dir.join("broken.wav");
    std::fs::write(&broken, "not sound").unwrap();
    app.run("ui.agentMinutesFile", json!({"path": broken.to_string_lossy()})).unwrap();
    app.run("ui.agentMinutesStart", json!({})).unwrap();
    until(&mut app, &ctx, "refused", |a| !a.agent.offline.has_work());
    assert!(app.agent.offline.error().is_some() && !app.agent.offline.heard());

    // Stopped while it runs: no error, and the window is free again.
    let tone: Vec<f32> = (0..600 * warkah_transcribe::RATE).map(|i| (i as f32 * 0.05).sin() * 0.3).collect();
    let long = dir.join("long.wav");
    std::fs::write(&long, warkah_minutes::wav::encode(&tone)).unwrap();
    app.run("ui.agentMinutesFile", json!({"path": long.to_string_lossy()})).unwrap();
    app.run("ui.agentMinutesStart", json!({})).unwrap();
    crate::agent::drain(&mut app, &ctx);
    assert!(app.agent.offline.running());
    assert!(app.run("ui.agentMinutesFile", json!({"path": long.to_string_lossy()})).is_err(), "not while it works");
    app.run("ui.agentMinutesStop", json!({})).unwrap();
    crate::agent::drain(&mut app, &ctx);
    assert!(!app.agent.offline.running() && app.agent.offline.error().is_none() && !app.agent.offline.heard());
    for _ in 0..400 {
        if fake.sessions.load(Ordering::Relaxed) == 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(fake.sessions.load(Ordering::Relaxed), 0, "the engine is let go");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn times_as_the_transcript_shows_them() {
    assert_eq!([stamp(0.0), stamp(125.4), stamp(3723.0), stamp(f32::NAN)], ["00:00", "02:05", "1:02:03", "00:00"]);
    assert_eq!(
        [spoken("[00:30] Rencana kita"), spoken("[1:02:03]  tiga"), spoken("[catatan] ya"), spoken(" biasa ")],
        ["Rencana kita", "tiga", "[catatan] ya", "biasa"]
    );
}

/// The dialog's own buttons, pressed as a user does: Continue after installing shows the
/// pages, and a finished recording shows Upload Audio with its file. (While the dialog is
/// drawn it is not in `app.dialog`: what a button changes in it has to be changed where it is
/// drawn. Both stayed where they were on the owner's computer on 29 December 2026.)
#[test]
fn the_dialogs_buttons_move_it_on() {
    use egui_kittest::kittest::Queryable;
    struct Second(std::path::PathBuf);
    impl warkah_minutes::mic::Capture for Second {
        fn pause(&mut self, _paused: bool) {}
        fn seconds(&self) -> f32 {
            1.0
        }
        fn finish(self: Box<Self>) -> Result<(), String> {
            let tone: Vec<f32> = (0..warkah_transcribe::RATE).map(|i| (i as f32 * 0.05).sin() * 0.3).collect();
            std::fs::write(&self.0, warkah_minutes::wav::encode(&tone)).map_err(|e| e.to_string())
        }
    }
    let dir = std::env::temp_dir().join(format!("warkah-offline-click-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let fake = Arc::new(Fake::default());
    let shared = Shared::new(Arc::new(FakeEngine(fake)));
    let microphone: crate::agent::record::Microphone =
        Arc::new(|path: &std::path::Path| Ok(Box::new(Second(path.to_path_buf())) as Box<dyn warkah_minutes::mic::Capture>));
    let services =
        crate::Services { minutes: Some(shared.clone()), microphone: Some(microphone), recordings: Some(dir.clone()), ..Default::default() };
    let mut app = WordApp::new(Session::new(warkah_doc::Document::new()), services);
    app.run("ui.agentMinutes", json!({})).unwrap();
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
        |ui, app: &mut WordApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        app,
    );
    h.run_steps(3);
    h.get_by_label("Install").click();
    for _ in 0..200 {
        h.run_steps(2);
        if shared.setup().done {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    h.run_steps(2);
    h.get_by_label("Continue").click();
    h.run_steps(3);
    assert!(matches!(&h.state().dialog, Some(Dialog::Minutes { setup: false, page }) if page == "upload"), "Continue shows the pages");

    h.get_by_label("Recording").click();
    h.run_steps(3);
    assert!(matches!(&h.state().dialog, Some(Dialog::Minutes { page, .. }) if page == "record"));
    h.get_by_label("Record").click();
    h.run_steps(3);
    assert!(h.state().agent.recorder.running());
    h.get_by_label("Finish").click();
    h.run_steps(3);
    assert!(matches!(&h.state().dialog, Some(Dialog::Minutes { page, .. }) if page == "upload"), "the finished recording shows in Upload Audio");
    assert!(h.state().agent.offline.file().is_some_and(|f| f.starts_with(&dir) && f.is_file()));
    let _ = std::fs::remove_dir_all(&dir);
}
