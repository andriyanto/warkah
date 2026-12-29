//! Recording a meeting from the microphone, for one window: started, paused and finished from
//! the AI Agent pane or from Notulen Offline's Recording page. The file is a WAV the speech
//! models read (`warkah_minutes::mic`), kept in the user's documents, and goes straight on to
//! be written out when the recording ends.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};
use warkah_minutes::mic::Capture;

use crate::WordApp;

/// Opens the microphone and records into the file at the path given. Tests put a stand-in in
/// `Services::microphone`.
pub type Microphone = Arc<dyn Fn(&Path) -> Result<Box<dyn Capture>, String> + Send + Sync>;

/// One recording at a time on the computer: there is one microphone.
static IN_USE: AtomicBool = AtomicBool::new(false);

/// A recording under way. Dropped unfinished (its window closed), the file is still made whole.
struct Now {
    capture: Option<Box<dyn Capture>>,
    path: PathBuf,
    paused: bool,
}

impl Now {
    fn finish(&mut self) -> Result<(), String> {
        IN_USE.store(false, Ordering::Relaxed);
        self.capture.take().map_or(Ok(()), Capture::finish)
    }
}

impl Drop for Now {
    fn drop(&mut self) {
        if self.capture.is_some() {
            let _ = self.finish();
        }
    }
}

/// The recorder of one window.
#[derive(Default)]
pub struct Recorder {
    now: Option<Now>,
    /// The name the next recording is saved under; empty: the date and time.
    pub name: String,
    error: Option<String>,
}

impl Recorder {
    pub(crate) fn beside(&self) -> Recorder {
        Recorder::default()
    }

    /// Whether a recording is under way: what closing the window would end.
    pub(crate) fn running(&self) -> bool {
        self.now.is_some()
    }

    pub fn paused(&self) -> bool {
        self.now.as_ref().is_some_and(|n| n.paused)
    }

    pub fn seconds(&self) -> f32 {
        self.now.as_ref().and_then(|n| n.capture.as_ref()).map_or(0.0, |c| c.seconds())
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Ends the recording under way, keeping its file.
    pub(crate) fn stop_all(&mut self) {
        self.now = None;
    }
}

/// Where recordings are kept: the host's folder (tests), the folder the user chose, or
/// Warkah › Rekaman in the user's own folder. Not in Documents: OneDrive often takes that
/// folder to the cloud, and a recording of a meeting is not sent anywhere unasked.
pub fn folder(app: &WordApp) -> Option<PathBuf> {
    if let Some(own) = &app.services.recordings {
        return Some(own.clone());
    }
    let chosen = app.ui.speech.recordings.trim();
    if !chosen.is_empty() {
        return Some(PathBuf::from(chosen));
    }
    let home = ["USERPROFILE", "HOME"].into_iter().find_map(|v| std::env::var_os(v).filter(|h| !h.is_empty()))?;
    Some(PathBuf::from(home).join("Warkah").join("Rekaman"))
}

/// A recording in the folder.
#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    pub path: PathBuf,
    pub name: String,
    /// How long it is, from its size: Warkah's recordings are 16 kHz, one channel, 16 bits.
    pub seconds: f32,
    /// When it was last written: `YYYY-MM-DD HH:MM`, local time.
    pub when: String,
}

/// The most recordings the page lists.
const LISTED: usize = 100;

/// The WAV files in the recordings folder, the newest first; not the one being recorded now.
pub fn kept(app: &WordApp) -> Vec<Kept> {
    let Some(dir) = folder(app) else { return Vec::new() };
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let now = app.agent.recorder.now.as_ref().map(|n| n.path.clone());
    let mut found: Vec<(std::time::SystemTime, Kept)> = entries
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let meta = e.metadata().ok()?;
            if !meta.is_file() || !path.extension().is_some_and(|x| x.eq_ignore_ascii_case("wav")) || Some(&path) == now.as_ref() {
                return None;
            }
            let at = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
            let when = jiff::Timestamp::try_from(at)
                .map(|t| jiff::tz::TimeZone::system().to_datetime(t).strftime("%Y-%m-%d %H:%M").to_string())
                .unwrap_or_default();
            let seconds = meta.len().saturating_sub(44) as f32 / (2 * warkah_minutes::wav::RATE) as f32;
            Some((at, Kept { name: path.file_name()?.to_string_lossy().into_owned(), path, seconds, when }))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
    found.into_iter().take(LISTED).map(|f| f.1).collect()
}

/// Keeps recordings in `path` from now on (empty: the usual folder again). The folder is
/// made, and tried by writing to it, so a folder that cannot be used is said now and not when
/// a meeting has just been recorded.
fn set_folder(app: &mut WordApp, path: &str) -> Result<Value, String> {
    let path = path.trim().trim_matches('"').trim();
    if app.agent.recorder.running() {
        return Err(tl!("Finish the recording under way before changing the folder.").to_string());
    }
    if path.is_empty() {
        app.ui.speech.recordings.clear();
    } else {
        let dir = PathBuf::from(path);
        if !dir.is_absolute() {
            return Err(tl!("Give the folder's full address, from the drive on.").to_string());
        }
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let probe = dir.join(format!(".warkah-{}.tmp", std::process::id()));
        std::fs::write(&probe, b"").map_err(|e| {
            crate::i18n::fmt(tl!("Warkah cannot write in {folder} ({why})."), &[("folder", &dir.to_string_lossy()), ("why", &e.to_string())])
        })?;
        let _ = std::fs::remove_file(&probe);
        app.ui.speech.recordings = dir.to_string_lossy().into_owned();
    }
    app.agent.recorder.error = None;
    Ok(json!({"folder": folder(app).map(|f| f.to_string_lossy().into_owned())}))
}

/// Shows the recordings folder in the system's file manager.
fn open_folder(app: &WordApp) -> Result<Value, String> {
    let dir = folder(app).ok_or_else(|| tl!("No folder to keep the recording in was found.").to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    // The folder is one argument to the program, never a line for a shell to read.
    let program = if cfg!(windows) {
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program).arg(&dir).spawn().map_err(|e| format!("{program}: {e}"))?;
    Ok(Value::Null)
}

/// A file name of `name`'s letters, or of the date and time when it has none.
fn file_name(name: &str) -> String {
    let plain: String =
        name.trim().chars().filter(|c| !c.is_control() && !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')).take(80).collect();
    let plain = plain.trim().trim_matches('.').to_string();
    if plain.is_empty() {
        {
            let now = jiff::Timestamp::now();
            jiff::tz::TimeZone::system().to_datetime(now).strftime("Rekaman %Y-%m-%d %H.%M").to_string()
        }
    } else {
        plain
    }
}

fn start(app: &mut WordApp, name: Option<&str>) -> Result<Value, String> {
    if app.agent.recorder.running() {
        return Err(tl!("A recording is already under way in this window.").to_string());
    }
    let dir = folder(app).ok_or_else(|| tl!("No folder to keep the recording in was found.").to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let stem = file_name(name.unwrap_or(&app.agent.recorder.name));
    // A name of its own: an earlier recording is never written over.
    let path = (1..1000)
        .map(|n| dir.join(if n == 1 { format!("{stem}.wav") } else { format!("{stem} ({n}).wav") }))
        .find(|p| !p.exists())
        .ok_or_else(|| tl!("Choose another name for the recording.").to_string())?;
    if IN_USE.swap(true, Ordering::Relaxed) {
        return Err(tl!("Another window is recording. Finish that recording first.").to_string());
    }
    let opened = match &app.services.microphone {
        Some(own) => own(&path),
        None => warkah_minutes::mic::open(&path),
    };
    let capture = match opened {
        Ok(capture) => capture,
        Err(e) => {
            IN_USE.store(false, Ordering::Relaxed);
            let _ = std::fs::remove_file(&path);
            return Err(e);
        }
    };
    app.agent.recorder.now = Some(Now { capture: Some(capture), path: path.clone(), paused: false });
    app.agent.recorder.error = None;
    Ok(json!({"path": path.to_string_lossy()}))
}

/// Ends the recording and hands its file on: to Notulen Offline (`offline`), or to the pane's
/// Transcribe Audio.
fn finish(app: &mut WordApp, to: &str) -> Result<Value, String> {
    let mut now = app.agent.recorder.now.take().ok_or_else(|| tl!("No recording is under way.").to_string())?;
    let heard = now.capture.as_ref().is_some_and(|c| c.seconds() > 0.0);
    now.finish()?;
    let path = now.path.clone();
    // Nothing came from the microphone: an empty file is not kept as if it were a recording.
    if !heard {
        let _ = std::fs::remove_file(&path);
        return Err(tl!("The microphone gave no sound, so nothing was saved. Check that it is connected, and that Windows lets desktop apps use it (Settings › Privacy & security › Microphone).").to_string());
    }
    if to == "pane" {
        super::speech::set_file(app, &path)?;
    } else {
        super::offline::set_file(app, &path)?;
        if let Some(crate::dialogs::Dialog::Minutes { page, .. }) = &mut app.dialog {
            *page = "upload".into();
        }
    }
    app.agent.recorder.name.clear();
    app.status(crate::i18n::fmt(tl!("Recording saved as {path}"), &[("path", &path.to_string_lossy())]));
    Ok(json!({"path": path.to_string_lossy()}))
}

/// The recorder's commands (`ui.agentRecord…`).
pub(crate) fn command(app: &mut WordApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    let done = match id {
        "ui.agentRecordStart" => start(app, p.get("name").and_then(Value::as_str)),
        // `path`: the folder recordings are kept in from now on; empty, the usual one.
        "ui.agentRecordFolder" => set_folder(app, p.get("path").and_then(Value::as_str).unwrap_or_default()),
        // A host that names the folder itself (tests) is not shown a file manager.
        "ui.agentRecordOpenFolder" => {
            if app.services.recordings.is_some() {
                Ok(Value::Null)
            } else {
                open_folder(app)
            }
        }
        // A recording kept in the folder, by its file name, goes to Upload Audio.
        "ui.agentRecordUse" => {
            let name = p.get("name").and_then(Value::as_str).unwrap_or_default();
            match kept(app).into_iter().find(|k| k.name == name) {
                Some(k) => super::offline::set_file(app, &k.path).map(|()| json!({"path": k.path.to_string_lossy()})),
                None => Err(tl!("That recording is no longer in the folder.").to_string()),
            }
        }
        "ui.agentRecordName" => {
            app.agent.recorder.name = p.get("text").and_then(Value::as_str).unwrap_or_default().chars().take(80).collect();
            Ok(Value::Null)
        }
        // `value`: paused or not; without it, the other of what it is.
        "ui.agentRecordPause" => match app.agent.recorder.now.as_mut() {
            Some(now) => {
                now.paused = p.get("value").and_then(Value::as_bool).unwrap_or(!now.paused);
                if let Some(capture) = now.capture.as_mut() {
                    capture.pause(now.paused);
                }
                Ok(json!({"paused": now.paused}))
            }
            None => Err(tl!("No recording is under way.").to_string()),
        },
        "ui.agentRecordFinish" => finish(app, p.get("to").and_then(Value::as_str).unwrap_or("offline")),
        // Ends the recording and throws its file away.
        "ui.agentRecordCancel" => match app.agent.recorder.now.take() {
            Some(mut now) => {
                let _ = now.finish();
                let _ = std::fs::remove_file(&now.path);
                Ok(Value::Null)
            }
            None => Ok(Value::Null),
        },
        _ => return None,
    };
    if let Err(e) = &done {
        app.agent.recorder.error = Some(e.clone());
    }
    Some(done)
}

/// The recorder's time, as a clock shows it: `00:12:47`.
pub fn clock(seconds: f32) -> String {
    let s = if seconds.is_finite() && seconds > 0.0 { seconds as u64 } else { 0 };
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use serde_json::json;
    use warkah_engine::Session;

    use super::{Arc, Capture, Microphone, Path, clock, file_name};
    use crate::WordApp;

    /// What stands in for the microphone: it writes a second of a tone and notes what it is
    /// told.
    struct Fake(std::path::PathBuf, Arc<Mutex<Vec<&'static str>>>, bool);

    impl Capture for Fake {
        fn pause(&mut self, paused: bool) {
            self.1.lock().unwrap().push(if paused { "pause" } else { "go on" });
        }

        fn seconds(&self) -> f32 {
            if self.2 { 0.0 } else { 1.0 }
        }

        fn finish(self: Box<Self>) -> Result<(), String> {
            self.1.lock().unwrap().push("finish");
            let tone: Vec<f32> = (0..warkah_transcribe::RATE).map(|i| (i as f32 * 0.05).sin() * 0.3).collect();
            std::fs::write(&self.0, warkah_minutes::wav::encode(&tone)).map_err(|e| e.to_string())
        }
    }

    /// A recording is started, paused, finished and handed to Notulen Offline; the next one of
    /// the same name does not write over it; a cancelled one leaves no file; and a microphone
    /// that cannot be opened is said, with nothing left running.
    #[test]
    fn a_meeting_is_recorded_and_handed_on() {
        let dir = std::env::temp_dir().join(format!("warkah-record-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let told: Arc<Mutex<Vec<&'static str>>> = Arc::default();
        let log = told.clone();
        let mute = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let silent = mute.clone();
        let works = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let on = works.clone();
        let microphone: Microphone = Arc::new(move |path: &Path| {
            if !on.load(std::sync::atomic::Ordering::Relaxed) {
                return Err("no microphone was found on this computer".into());
            }
            Ok(Box::new(Fake(path.to_path_buf(), log.clone(), silent.load(std::sync::atomic::Ordering::Relaxed))) as Box<dyn Capture>)
        });
        let services = crate::Services { microphone: Some(microphone), recordings: Some(dir.clone()), ..Default::default() };
        let mut app = WordApp::new(Session::new(warkah_doc::Document::new()), services);

        assert!(app.run("ui.agentRecordFinish", json!({})).is_err() && app.run("ui.agentRecordPause", json!({})).is_err());
        app.run("ui.agentRecordName", json!({"text": "Rapat: Senin?"})).unwrap();
        app.run("ui.agentRecordStart", json!({})).unwrap();
        assert!(app.agent.recorder.running() && !app.agent.recorder.paused() && app.agent.recorder.seconds() == 1.0);
        assert!(app.run("ui.agentRecordStart", json!({})).is_err(), "one at a time");
        app.run("ui.agentRecordPause", json!({})).unwrap();
        assert!(app.agent.recorder.paused());
        app.run("ui.agentRecordPause", json!({"value": false})).unwrap();
        app.run("ui.agentRecordFinish", json!({})).unwrap();
        assert_eq!(*told.lock().unwrap(), ["pause", "go on", "finish"]);
        let first = dir.join("Rapat Senin.wav");
        assert_eq!(app.agent.offline.file(), Some(first.as_path()), "it goes straight to Upload Audio");
        assert!(!app.agent.recorder.running() && app.agent.recorder.name.is_empty());

        // The same name again, for the pane this time.
        app.run("ui.agentRecordStart", json!({"name": "Rapat Senin"})).unwrap();
        app.run("ui.agentRecordFinish", json!({"to": "pane"})).unwrap();
        assert_eq!(app.agent.speech.file(), Some(dir.join("Rapat Senin (2).wav").as_path()));
        assert!(first.is_file());

        // Cancelled: no file. And closing the window over a recording keeps what was recorded.
        app.run("ui.agentRecordStart", json!({"name": "buang"})).unwrap();
        app.run("ui.agentRecordCancel", json!({})).unwrap();
        assert!(!dir.join("buang.wav").exists() && !app.agent.recorder.running());
        // A microphone that gives nothing: said, and no empty file is kept.
        mute.store(true, std::sync::atomic::Ordering::Relaxed);
        app.run("ui.agentRecordStart", json!({"name": "bisu"})).unwrap();
        assert!(app.run("ui.agentRecordFinish", json!({})).is_err_and(|e| e.contains("gave no sound")));
        assert!(!dir.join("bisu.wav").exists() && !app.agent.recorder.running());
        mute.store(false, std::sync::atomic::Ordering::Relaxed);
        app.run("ui.agentRecordStart", json!({"name": "ditutup"})).unwrap();
        assert_eq!(app.run("file.close", json!({})).unwrap(), json!({"pending": "stopWork"}));
        app.run("ui.agentSpeechClose", json!({"answer": "stop"})).unwrap();
        assert!(dir.join("ditutup.wav").is_file() && !app.agent.recorder.running());

        // What is kept is listed, and one of them is taken up again.
        let listed: Vec<String> = super::kept(&app).into_iter().map(|k| k.name).collect();
        assert_eq!(listed.len(), 3, "{listed:?}");
        assert!(listed.contains(&"Rapat Senin.wav".to_string()) && listed.contains(&"ditutup.wav".to_string()));
        let one = super::kept(&app).into_iter().find(|k| k.name == "Rapat Senin.wav").unwrap();
        assert!((one.seconds - 1.0).abs() < 0.01 && one.when.len() == 16, "{one:?}");
        app.run("ui.agentRecordUse", json!({"name": "ditutup.wav"})).unwrap();
        assert_eq!(app.agent.offline.file(), Some(dir.join("ditutup.wav").as_path()));
        assert!(app.run("ui.agentRecordUse", json!({"name": "../x.wav"})).is_err());
        works.store(false, std::sync::atomic::Ordering::Relaxed);
        assert!(app.run("ui.agentRecordStart", json!({"name": "x"})).is_err());
        assert!(app.agent.recorder.error().is_some_and(|e| e.contains("no microphone")) && !app.agent.recorder.running());
        works.store(true, std::sync::atomic::Ordering::Relaxed);
        app.run("ui.agentRecordStart", json!({"name": "lagi"})).unwrap();
        app.run("ui.agentRecordCancel", json!({})).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The folder is the user's to choose: it is made and tried, a folder that cannot be used
    /// is refused, and an empty choice goes back to Warkah › Rekaman in the user's own folder,
    /// outside Documents.
    #[test]
    fn the_folder_is_the_users_to_choose() {
        let dir = std::env::temp_dir().join(format!("warkah-record-folder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut app = WordApp::new(Session::new(warkah_doc::Document::new()), crate::Services::default());
        let usual = super::folder(&app).unwrap();
        assert!(usual.ends_with("Warkah/Rekaman") && !usual.to_string_lossy().contains("Documents"), "{usual:?}");
        let chosen = dir.join("rapat");
        app.run("ui.agentRecordFolder", json!({"path": format!(" \"{}\" ", chosen.display())})).unwrap();
        assert_eq!(super::folder(&app), Some(chosen.clone()));
        assert!(chosen.is_dir() && std::fs::read_dir(&chosen).unwrap().next().is_none(), "made, tried, and left empty");
        assert!(app.run("ui.agentRecordFolder", json!({"path": "rekaman"})).is_err(), "not a full address");
        std::fs::write(dir.join("berkas"), "x").unwrap();
        assert!(app.run("ui.agentRecordFolder", json!({"path": dir.join("berkas").join("x").to_string_lossy()})).is_err());
        assert_eq!(super::folder(&app), Some(chosen), "a refused folder changes nothing");
        app.run("ui.agentRecordFolder", json!({"path": ""})).unwrap();
        assert_eq!(super::folder(&app), Some(usual));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn names_and_the_clock() {
        assert_eq!(file_name("  ../Rapat: Senin?  "), "Rapat Senin");
        assert!(file_name(" .. ").starts_with("Rekaman 2"));
        assert_eq!([clock(0.0), clock(767.9), clock(3723.0), clock(f32::NAN)], ["00:00:00", "00:12:47", "01:02:03", "00:00:00"]);
    }
}
