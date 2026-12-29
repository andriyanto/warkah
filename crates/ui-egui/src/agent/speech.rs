//! Speech to text in the AI Agent pane: what is said in an audio file, written out on this
//! computer (`warkah-transcribe`: Whisper), with no account and nothing sent anywhere.
//!
//! The section is the window's own, as the rest of the pane is: its file, its transcript and
//! how far it is belong to the window that asked, and what it makes goes into that window's
//! document. Only the work itself is shared: one transcription runs at a time on the computer
//! ([`turns`]), whichever window asked first, because two at once would take the memory of two
//! models and finish no sooner.
//!
//! The pieces: [`Work`] is what a window asks for and [`Event`] what it is told as it goes on;
//! [`whisper`] does it on a thread of its own; [`drain`] takes what it says into the window's
//! [`Speech`]; [`section`] draws it and [`command`] is what scripts and buttons run.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

use egui::Ui;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use warkah_transcribe::models::{self, Tier};
use warkah_transcribe::{Segment, clean};

use crate::WordApp;
use crate::theme::Tokens;

/// The languages offered, as (Whisper's code, name); the empty code lets the model decide from
/// the first speech it hears.
pub const LANGUAGES: [(&str, &str); 4] = [("id", "Indonesian"), ("en", "English"), ("ms", "Malay"), ("", "Automatic")];

/// The files offered when asking for audio: what the audio reader is built to read.
pub const AUDIO: &[&str] = &["wav", "mp3", "m4a", "aac", "flac", "ogg", "oga", "mp4", "m4v", "mov"];

/// Whether `path` is named as audio (or film, whose sound is read) by its extension.
pub fn is_audio(path: &Path) -> bool {
    path.extension().is_some_and(|e| AUDIO.iter().any(|a| e.eq_ignore_ascii_case(a)))
}

/// The model's names in the interface.
pub fn tier_name(tier: Tier) -> &'static str {
    match tier {
        Tier::Light => "Light",
        Tier::Medium => "Medium",
        Tier::Heavy => "Heavy",
    }
}

/// What is kept between runs: the model and language last chosen, and the user's glossary
/// ([`clean::Glossary`], as its text).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Prefs {
    /// `light`, `medium` or `heavy`.
    pub model: String,
    /// Whisper's code; empty: the model decides.
    pub language: String,
    pub glossary: String,
    /// The folder recordings from the microphone are kept in; empty: Warkah › Rekaman in the
    /// user's own folder.
    pub recordings: String,
}

impl Default for Prefs {
    fn default() -> Self {
        // Heavy hears a meeting room far better than the smaller two; Indonesian is what most
        // of Warkah's users speak.
        Prefs { model: Tier::Heavy.id().into(), language: "id".into(), glossary: String::new(), recordings: String::new() }
    }
}

impl Prefs {
    pub fn tier(&self) -> Tier {
        Tier::from_id(&self.model).unwrap_or(Tier::Heavy)
    }

    pub fn glossary(&self) -> clean::Glossary {
        clean::Glossary::parse(&self.glossary)
    }
}

/// One at a time, on the whole computer: a transcription (or anything else as heavy) takes its
/// turn before it starts, and gives it back when it ends.
pub(crate) struct Turns {
    busy: Mutex<bool>,
    freed: Condvar,
}

/// A turn held. It is given back when this goes.
pub(crate) struct Turn(&'static Turns);

impl Drop for Turn {
    fn drop(&mut self) {
        *self.0.busy.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = false;
        self.0.freed.notify_one();
    }
}

impl Turns {
    pub(crate) const fn new() -> Turns {
        Turns { busy: Mutex::new(false), freed: Condvar::new() }
    }

    /// Waits for the turn. `waiting` is told once when another has it; `None` when `cancel`
    /// was set meanwhile.
    pub(crate) fn take(&'static self, cancel: &AtomicBool, waiting: &mut dyn FnMut()) -> Option<Turn> {
        let mut busy = self.busy.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut told = false;
        while *busy {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            if !told {
                told = true;
                waiting();
            }
            // Woken when the turn is free, and every so often to see whether to give up.
            busy = self.freed.wait_timeout(busy, std::time::Duration::from_millis(200)).unwrap_or_else(std::sync::PoisonError::into_inner).0;
        }
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        *busy = true;
        Some(Turn(self))
    }
}

/// The computer's one queue of heavy work.
pub(crate) fn turns() -> &'static Turns {
    static TURNS: OnceLock<Turns> = OnceLock::new();
    TURNS.get_or_init(Turns::new)
}

/// A transcription asked for.
#[derive(Clone)]
pub struct Work {
    pub audio: PathBuf,
    pub tier: Tier,
    /// Whisper's code; `None`: the model decides.
    pub language: Option<String>,
    /// The user agreed to fetch the model if it is not on the computer.
    pub download: bool,
    /// The folder the models are kept in.
    pub models: PathBuf,
    /// Set to give up.
    pub cancel: Arc<AtomicBool>,
    /// Pauses the model's download when giving up (what was fetched is kept for next time).
    pub stop: Arc<warkah_update::http::Stop>,
}

/// What a transcription says as it goes on.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Another window's work has the turn.
    Waiting,
    /// The model is being fetched: bytes so far, of how many.
    Fetching {
        done: u64,
        total: u64,
    },
    /// The model is being read into memory.
    Loading,
    /// Seconds of audio heard, and of how many when the file says its length.
    Hearing {
        done: f32,
        total: Option<f32>,
    },
    Done {
        language: String,
        seconds: f32,
        skipped: u32,
        segments: Vec<Segment>,
    },
    Failed(String),
}

/// What does the transcribing: the built-in [`whisper`], or a test's stand-in.
pub type Transcriber = Arc<dyn Fn(Work, &mut dyn FnMut(Event)) + Send + Sync>;

/// The folder the models are kept in (the host's own in tests), with those an earlier name of
/// the program fetched.
fn models_root(app: &WordApp) -> Result<PathBuf, String> {
    if let Some(root) = &app.services.speech_models {
        return Ok(root.clone());
    }
    let root = models::default_root().ok_or("There is no folder to keep the speech model in.")?;
    if let Some(old) = models::old_default_root() {
        models::adopt_old_models(&root, &old);
    }
    Ok(root)
}

/// Megabytes, for a person.
fn megabytes(bytes: u64) -> String {
    format!("{} MB", bytes.div_ceil(1 << 20))
}

/// Fetches the model with the update crate's download: resumed where it stopped and checked
/// against the pinned SHA-256 before it is kept.
fn fetch(spec: &models::Spec, root: &Path, stop: &warkah_update::http::Stop, tell: &mut dyn FnMut(Event)) -> Result<PathBuf, String> {
    let http = warkah_update::Http::new(&format!("Warkah/{}", env!("CARGO_PKG_VERSION")))?;
    models::install(spec, root, &mut |url, dest, fetching| {
        http.download(url, dest, fetching.file.size, fetching.file.sha256, stop, &mut |t| {
            let (warkah_update::http::Transfer::Bytes { done, .. } | warkah_update::http::Transfer::Reconnecting { done, .. }) = t;
            tell(Event::Fetching { done: fetching.before.saturating_add(done), total: fetching.total });
        })
    })
}

/// The transcription itself, with the Whisper model of `work.tier`: fetched first when it is
/// not on the computer and the user agreed, then run when its turn comes.
pub fn whisper(work: Work, tell: &mut dyn FnMut(Event)) {
    let done = (|| -> Result<Event, String> {
        let root = work.models.clone();
        let spec = work.tier.spec();
        let folder = if spec.installed(&root) {
            spec.folder(&root)
        } else if work.download {
            fetch(spec, &root, &work.stop, tell)?
        } else {
            return Err("The speech model is not on this computer yet.".into());
        };
        let Some(_turn) = turns().take(&work.cancel, &mut || tell(Event::Waiting)) else {
            return Err(warkah_transcribe::Error::Cancelled.to_string());
        };
        tell(Event::Loading);
        let mut model = warkah_transcribe::Model::load(&folder).map_err(|e| format!("The speech model could not be loaded ({e})."))?;
        let options = warkah_transcribe::Options { language: work.language.clone(), cancel: Some(work.cancel.clone()), limit: None };
        let heard = warkah_transcribe::transcribe(&mut model, &work.audio, &options, &mut |p| tell(Event::Hearing { done: p.done, total: p.total }))
            .map_err(|e| e.to_string())?;
        Ok(Event::Done { language: heard.language, seconds: heard.seconds, skipped: heard.skipped_packets, segments: heard.segments })
    })();
    tell(done.unwrap_or_else(Event::Failed));
}

/// How far a transcription under way is.
#[derive(Debug, Clone, PartialEq)]
pub enum Phase {
    Starting,
    Waiting,
    Fetching { done: u64, total: u64 },
    Loading,
    Hearing { done: f32, total: Option<f32> },
}

/// A transcription under way, for one window.
struct Running {
    events: Receiver<Event>,
    cancel: Arc<AtomicBool>,
    stop: Arc<warkah_update::http::Stop>,
    phase: Phase,
    /// The file's name, for the transcript's heading.
    name: String,
    language: String,
}

impl Drop for Running {
    /// Its window closed, or the user stopped it: the thread gives up at its next step, and
    /// what was fetched of the model stays for next time.
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.stop.pause();
    }
}

/// What was said in a file.
#[derive(Debug, Clone, PartialEq)]
pub struct Heard {
    /// The audio file's name.
    pub name: String,
    /// The language it was heard as (Whisper's code).
    pub language: String,
    pub seconds: f32,
    pub segments: Vec<Segment>,
    /// Pieces of the file that could not be read and were left out.
    pub skipped: u32,
}

/// `1:02:03` or `2:03`.
pub fn clock(seconds: f32) -> String {
    let s = if seconds.is_finite() { seconds.max(0.0) as u64 } else { 0 };
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

impl Heard {
    /// The transcript's lines, each with the time it was said when `times` is on.
    pub fn lines(&self, times: bool) -> Vec<String> {
        self.segments.iter().map(|s| if times { format!("[{}] {}", clock(s.start), s.text.trim()) } else { s.text.trim().to_string() }).collect()
    }

    /// The transcript as a document: a heading, what it is of, and its lines. With `outline`,
    /// the headings of minutes come first, left empty for a person to fill in. It is marked as
    /// made by a machine and not yet checked.
    pub fn html(&self, outline: bool, times: bool) -> String {
        let mut out = String::from("<html><body>");
        let of = crate::i18n::fmt(tl!("{name} · {length}"), &[("name", &self.name), ("length", &clock(self.seconds))]);
        if outline {
            out.push_str(&format!("<h1>{}</h1>", escape(tl!("Minutes (draft)"))));
            out.push_str(&format!("<p>{}</p>", escape(&of)));
            for heading in ["Participants", "Matters discussed", "Decisions", "Follow-up"] {
                out.push_str(&format!("<h2>{}</h2><p></p>", escape(tl!(heading))));
            }
            out.push_str(&format!("<h2>{}</h2>", escape(tl!("Transcript"))));
        } else {
            out.push_str(&format!("<h1>{}</h1>", escape(tl!("Transcript"))));
            out.push_str(&format!("<p>{}</p>", escape(&of)));
        }
        out.push_str(&format!(
            "<p><i>{}</i></p>",
            escape(tl!("Written by a speech model on this computer. Check names and figures against the recording."))
        ));
        for line in self.lines(times) {
            out.push_str(&format!("<p>{}</p>", escape(&line)));
        }
        out.push_str("</body></html>");
        out
    }
}

/// The speech section of one window's pane.
#[derive(Default)]
pub struct Speech {
    /// The audio file chosen.
    file: Option<PathBuf>,
    running: Option<Running>,
    heard: Option<Heard>,
    /// Why the last one did not finish.
    error: Option<String>,
    /// The model is not on the computer: its download waits for the user to agree.
    ask_download: bool,
    /// The transcript goes into the document without its times.
    no_times: bool,
    /// What the user asked for since the last frame ([`drain`]).
    actions: Vec<Action>,
}

/// Something asked of the section, done at the next frame, where the window is at hand.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Start { download: bool },
    Stop,
    Insert { outline: bool },
    Save { path: PathBuf, pdf: bool },
}

impl Speech {
    /// The section of a new window: nothing chosen, nothing heard.
    pub(crate) fn beside(&self) -> Speech {
        Speech { no_times: self.no_times, ..Speech::default() }
    }

    /// Whether there is something to do for it while its window is not the active one.
    pub(crate) fn has_work(&self) -> bool {
        self.running.is_some() || !self.actions.is_empty()
    }

    /// Whether a recording is being written out now: what closing the window would give up.
    pub(crate) fn running(&self) -> bool {
        self.running.is_some()
    }

    pub fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    pub fn heard(&self) -> Option<&Heard> {
        self.heard.as_ref()
    }

    pub fn phase(&self) -> Option<&Phase> {
        self.running.as_ref().map(|r| &r.phase)
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn asks_download(&self) -> bool {
        self.ask_download
    }
}

/// Choose the audio file to transcribe. What is not named as audio is refused with the reason.
pub fn set_file(app: &mut WordApp, path: &Path) -> Result<(), String> {
    if !is_audio(path) {
        return Err(tl!("That is not an audio file Warkah reads: WAV, MP3, M4A, AAC, FLAC or OGG, or the sound of an MP4 or MOV film.").to_string());
    }
    if !path.is_file() {
        return Err(crate::i18n::fmt(tl!("{path} is not a file."), &[("path", &path.to_string_lossy())]));
    }
    let s = &mut app.agent.speech;
    s.file = Some(path.to_path_buf());
    s.error = None;
    s.ask_download = false;
    Ok(())
}

fn start(app: &mut WordApp, ctx: &egui::Context, download: bool) -> Result<(), String> {
    if app.agent.speech.running.is_some() {
        return Err(tl!("A transcription is already under way in this window.").to_string());
    }
    let audio = app.agent.speech.file.clone().ok_or_else(|| tl!("Choose an audio file first.").to_string())?;
    let tier = app.ui.speech.tier();
    // The built-in transcriber needs the model: fetching hundreds of megabytes waits for a yes.
    let models = models_root(app)?;
    if app.services.transcriber.is_none() && !download && !tier.spec().installed(&models) {
        app.agent.speech.ask_download = true;
        return Ok(());
    }
    let language = app.ui.speech.language.clone();
    let work = Work {
        audio: audio.clone(),
        tier,
        language: (!language.is_empty()).then(|| language.clone()),
        download,
        models,
        cancel: Arc::new(AtomicBool::new(false)),
        stop: Arc::new(warkah_update::http::Stop::default()),
    };
    let (tx, rx) = channel();
    let transcriber: Transcriber = app.services.transcriber.clone().unwrap_or_else(|| Arc::new(whisper));
    let (wake, job) = (ctx.clone(), work.clone());
    std::thread::Builder::new()
        .name("speech".into())
        .spawn(move || {
            transcriber(job, &mut |event| {
                let _ = tx.send(event);
                wake.request_repaint();
            });
        })
        .map_err(|e| format!("The transcription could not be started ({e})."))?;
    let name = audio.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let s = &mut app.agent.speech;
    s.running = Some(Running { events: rx, cancel: work.cancel, stop: work.stop, phase: Phase::Starting, name, language });
    s.heard = None;
    s.error = None;
    s.ask_download = false;
    Ok(())
}

fn stop(app: &mut WordApp) {
    // Dropping it tells the thread to give up.
    app.agent.speech.running = None;
    app.agent.speech.ask_download = false;
}

/// A temporary file of the window's own to hand a document to the engine through.
fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("warkah-speech-{}-{name}", std::process::id()))
}

fn insert(app: &mut WordApp, outline: bool) -> Result<(), String> {
    let heard = app.agent.speech.heard.clone().ok_or_else(|| tl!("There is no transcript yet.").to_string())?;
    let times = !app.agent.speech.no_times;
    if outline {
        // Headings and all: through a file the engine reads, as Insert › Text from File does.
        let path = scratch("outline.html");
        std::fs::write(&path, heard.html(true, times)).map_err(|e| format!("{}: {e}", path.display()))?;
        let done = app.run("insert.textFromFile", json!({"path": path.to_string_lossy()}));
        let _ = std::fs::remove_file(&path);
        done.map(|_| ())
    } else {
        // A paragraph a line, in one undo step; the command takes ten thousand lines at a time.
        let lines = heard.lines(times);
        for part in lines.chunks(10_000) {
            app.run("text.insert", json!({"text": part.join("\n"), "paragraphs": true}))?;
        }
        Ok(())
    }
}

fn save(app: &mut WordApp, path: &Path, pdf: bool) -> Result<(), String> {
    let heard = app.agent.speech.heard.clone().ok_or_else(|| tl!("There is no transcript yet.").to_string())?;
    let ext = if pdf { "pdf" } else { "docx" };
    let mut path = path.to_path_buf();
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)) {
        let mut name = path.file_name().map(std::ffi::OsStr::to_os_string).ok_or("That is not a file name.")?;
        name.push(format!(".{ext}"));
        path.set_file_name(name);
        // The dialog asked about the name as it was typed, not about this one.
        if path.exists() {
            return Err(crate::i18n::fmt(tl!("{path} already exists. Save under another name."), &[("path", &path.to_string_lossy())]));
        }
    }
    let doc = warkah_engine::io::open_bytes("transcript.html", heard.html(false, !app.agent.speech.no_times).as_bytes())?;
    warkah_engine::io::save_path(&path, &doc)?;
    app.status(crate::i18n::fmt(tl!("Transcript saved as {path}"), &[("path", &path.to_string_lossy())]));
    Ok(())
}

/// The request that goes to Claude with the transcript, in the recording's language.
pub(crate) fn request(minutes: bool, english: bool, kind: warkah_minutes::notes::Kind, leader: &str) -> String {
    use warkah_minutes::notes::Kind;
    let leader = leader.trim();
    if english {
        let what = if kind == Kind::Meeting { "a meeting" } else { "a talk" };
        let led = if leader.is_empty() { String::new() } else { format!(" It was led by {leader}.") };
        let sections = match (minutes, kind) {
            (false, _) => "a short summary of three sentences, then the matters discussed as a list",
            (true, Kind::Meeting) => "these sections: Matters discussed, Decisions, Follow-up (as \"Who - what - when\"), Key figures",
            (true, Kind::Talk) => "these sections: Matters discussed, Key figures, Questions and answers, Follow-up (as \"Who - what - when\")",
        };
        let title = if minutes { "Minutes (draft)" } else { "Summary (draft)" };
        return format!(
            "The attached file is an automatic transcript of {what}.{led} It may hold misheard words and broken sentences: leave out what cannot be understood, and add nothing that is not in the transcript. Write {sections}. Put the result into this document at the cursor, under the heading \"{title}\", and keep every figure and deadline as said."
        );
    }
    let what = if kind == Kind::Meeting { "sebuah rapat" } else { "sebuah acara paparan" };
    let led = if leader.is_empty() { String::new() } else { format!(" Acara dipimpin oleh {leader}.") };
    let sections = match (minutes, kind) {
        (false, _) => "ringkasan singkat tiga kalimat, lalu pokok bahasan sebagai daftar berbutir",
        (true, Kind::Meeting) => "bagian berikut: Pokok bahasan, Keputusan, Tindak lanjut (dengan format \"Siapa - apa - kapan\"), Angka penting",
        (true, Kind::Talk) => "bagian berikut: Pokok bahasan, Angka penting, Tanya jawab, Tindak lanjut (dengan format \"Siapa - apa - kapan\")",
    };
    let title = if minutes { "Notulen (draf)" } else { "Rangkuman (draf)" };
    format!(
        "Berkas terlampir adalah transkrip otomatis {what}.{led} Transkrip bisa mengandung salah dengar dan kalimat terpotong: abaikan yang tidak bisa dipahami, dan jangan menambahkan hal yang tidak ada di transkrip. Susun {sections}. Tulis hasilnya ke dokumen ini pada posisi kursor, dengan judul \"{title}\", dan pertahankan semua angka dan tenggat seperti yang disebut."
    )
}

/// Attaches the transcript to the conversation as a text file and sends the request.
fn ask(app: &mut WordApp, minutes: bool) -> Result<(), String> {
    let heard = app.agent.speech.heard.clone().ok_or_else(|| tl!("There is no transcript yet.").to_string())?;
    if heard.segments.is_empty() {
        return Err(tl!("Nothing was said in the recording.").to_string());
    }
    let stem = Path::new(&heard.name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let path = scratch(&format!("{stem}.txt"));
    std::fs::write(&path, heard.lines(false).join("\n")).map_err(|e| format!("{}: {e}", path.display()))?;
    let attached = super::attach(app, &path);
    let _ = std::fs::remove_file(&path);
    attached?;
    let text = request(minutes, heard.language == "en", app.agent.offline.kind, &app.agent.offline.leader);
    app.agent.act(super::Action::Send(text));
    Ok(())
}

/// What the section's work said, and what the user asked for, since the last frame.
pub(crate) fn drain(app: &mut WordApp, ctx: &egui::Context) {
    for action in std::mem::take(&mut app.agent.speech.actions) {
        let done = match action {
            Action::Start { download } => start(app, ctx, download),
            Action::Stop => {
                stop(app);
                Ok(())
            }
            Action::Insert { outline } => insert(app, outline),
            Action::Save { path, pdf } => save(app, &path, pdf),
        };
        if let Err(e) = done {
            app.agent.speech.error = Some(e);
        }
        ctx.request_repaint();
    }
    let glossary = app.ui.speech.glossary();
    let s = &mut app.agent.speech;
    let Some(running) = &mut s.running else { return };
    let mut ended = None;
    loop {
        match running.events.try_recv() {
            Ok(Event::Waiting) => running.phase = Phase::Waiting,
            Ok(Event::Fetching { done, total }) => running.phase = Phase::Fetching { done, total },
            Ok(Event::Loading) => running.phase = Phase::Loading,
            Ok(Event::Hearing { done, total }) => running.phase = Phase::Hearing { done, total },
            Ok(Event::Done { language, seconds, skipped, mut segments }) => {
                // The figures are written as digits for the language heard, or the one asked for.
                let spoken = if language.is_empty() { running.language.clone() } else { language.clone() };
                for segment in &mut segments {
                    segment.text = clean::clean(&segment.text, &glossary, &spoken);
                }
                segments.retain(|s| !s.text.trim().is_empty());
                ended = Some(Ok(Heard { name: running.name.clone(), language, seconds, segments, skipped }));
                break;
            }
            Ok(Event::Failed(why)) => {
                ended = Some(Err(why));
                break;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => break,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                ended = Some(Err(tl!("The transcription stopped before it finished.").to_string()));
                break;
            }
        }
    }
    match ended {
        Some(Ok(heard)) => {
            s.heard = Some(heard);
            s.running = None;
        }
        Some(Err(why)) => {
            s.error = Some(why);
            s.running = None;
        }
        None => {}
    }
}

/// The section's commands (`ui.agentSpeech…`); `None` for any other id.
pub(crate) fn command(app: &mut WordApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    let done = match id {
        // A path chooses that file; none asks which (the file dialog).
        "ui.agentSpeechFile" => match p.get("path").and_then(Value::as_str) {
            Some(path) => {
                if let Err(e) = set_file(app, Path::new(path)) {
                    return Some(Err(e));
                }
                json!({"file": path})
            }
            None => {
                if let Some(pick_open) = &app.services.pick_open {
                    if let Some(path) = pick_open("audio")
                        && let Err(e) = set_file(app, Path::new(&path))
                    {
                        return Some(Err(e));
                    }
                } else if app.services.file_dialog.is_some() {
                    let _ = app.ask_file(
                        crate::file_dialogs::FileDialogRequest::Open { purpose: "audio".into() },
                        crate::file_dialogs::AfterPick::SpeechFile,
                    );
                }
                Value::Null
            }
        },
        // The answer to "a recording is still being written out": stop (and go on closing) or
        // stay.
        "ui.agentSpeechClose" => {
            let Some(crate::dialogs::Dialog::StopWork { then, params }) = app.dialog.take() else {
                return Some(Err("nothing asked whether to stop".into()));
            };
            match p.get("answer").and_then(Value::as_str) {
                Some("stop") => {
                    stop(app);
                    app.agent.offline.stop_all();
                    app.agent.recorder.stop_all();
                    app.agent.speech.actions.clear();
                    return Some(app.run(&then, params));
                }
                Some("stay") => json!({"closed": false}),
                _ => {
                    app.dialog = Some(crate::dialogs::Dialog::StopWork { then, params });
                    return Some(Err("`answer` must be stop or stay".into()));
                }
            }
        }
        // Hands the transcript to Claude with a request for a summary, or for minutes with
        // `minutes`: the transcript goes along as a text file, and the draft is written into
        // the document by the agent, which asks first as for any change.
        "ui.agentSpeechAsk" => {
            let minutes = p.get("minutes").and_then(Value::as_bool).unwrap_or(false);
            if let Err(e) = ask(app, minutes) {
                return Some(Err(e));
            }
            Value::Null
        }
        "ui.agentSpeechModel" => {
            let model = p.get("model").and_then(Value::as_str).unwrap_or_default();
            let Some(tier) = Tier::from_id(model) else { return Some(Err(format!("no model `{model}`: light, medium or heavy"))) };
            app.ui.speech.model = tier.id().into();
            app.agent.speech.ask_download = false;
            json!({"model": tier.id()})
        }
        "ui.agentSpeechLanguage" => {
            let language = p.get("language").and_then(Value::as_str).unwrap_or_default();
            let language = if language == "auto" { "" } else { language };
            if !LANGUAGES.iter().any(|(code, _)| *code == language) {
                return Some(Err(format!("no language `{language}`: id, en, ms or auto")));
            }
            app.ui.speech.language = language.into();
            json!({"language": language})
        }
        // `download`: fetch the model if it is not on the computer (the user's yes).
        "ui.agentSpeechStart" => {
            app.agent.speech.actions.push(Action::Start { download: p.get("download").and_then(Value::as_bool).unwrap_or(false) });
            Value::Null
        }
        "ui.agentSpeechStop" => {
            app.agent.speech.actions.push(Action::Stop);
            Value::Null
        }
        "ui.agentSpeechTimes" => {
            let on = p.get("value").and_then(Value::as_bool).unwrap_or(app.agent.speech.no_times);
            app.agent.speech.no_times = !on;
            json!({"times": on})
        }
        // The transcript at the caret; `outline`: under the headings of minutes, left to fill in.
        "ui.agentSpeechInsert" => {
            app.agent.speech.actions.push(Action::Insert { outline: p.get("outline").and_then(Value::as_bool).unwrap_or(false) });
            Value::Null
        }
        // Saved at `path` as a Word document, or a PDF (`format`: `pdf`); no path asks where.
        "ui.agentSpeechSave" => {
            let pdf = p.get("format").and_then(Value::as_str) == Some("pdf");
            if let Some(path) = p.get("path").and_then(Value::as_str) {
                app.agent.speech.actions.push(Action::Save { path: PathBuf::from(path), pdf });
            } else {
                let Some(heard) = &app.agent.speech.heard else { return Some(Err(tl!("There is no transcript yet.").to_string())) };
                let stem = Path::new(&heard.name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                let name = format!("{stem}.{}", if pdf { "pdf" } else { "docx" });
                let request = crate::file_dialogs::FileDialogRequest::Save { name, dir: None };
                let _ = app.ask_file(request, crate::file_dialogs::AfterPick::SpeechSave { pdf });
            }
            Value::Null
        }
        _ => return None,
    };
    Some(Ok(done))
}

/// What the section is doing, in a line, and how far (0 to 1) when that is known.
fn progress(phase: &Phase) -> (String, Option<f32>) {
    match phase {
        Phase::Starting => (tl!("Starting…").to_string(), None),
        Phase::Waiting => (tl!("Waiting for another window's work to finish…").to_string(), None),
        Phase::Fetching { done, total } => (
            crate::i18n::fmt(tl!("Downloading the model: {done} of {total}"), &[("done", &megabytes(*done)), ("total", &megabytes(*total))]),
            Some(*done as f32 / (*total).max(1) as f32),
        ),
        Phase::Loading => (tl!("Loading the model…").to_string(), None),
        Phase::Hearing { done, total: Some(total) } => (
            crate::i18n::fmt(tl!("Transcribing: {done} of {total}"), &[("done", &clock(*done)), ("total", &clock(*total))]),
            Some((*done / total.max(1.0)).clamp(0.0, 1.0)),
        ),
        Phase::Hearing { done, total: None } => (crate::i18n::fmt(tl!("Transcribing: {done}"), &[("done", &clock(*done))]), None),
    }
}

/// A transcript line with its figures marked: they are what a reader should check.
fn marked(line: &str, t: &Tokens) -> egui::text::LayoutJob {
    let font = crate::theme::regular(12.0);
    let plain = egui::TextFormat { font_id: font.clone(), color: t.text, ..Default::default() };
    let figure = egui::TextFormat { font_id: font, color: t.text, background: t.find_highlight, ..Default::default() };
    let mut job = egui::text::LayoutJob::default();
    let mut at = 0;
    for range in clean::numbers(line) {
        // The time at the start of a line is not a figure of the meeting's.
        if range.start < at || line.get(..range.start).is_some_and(|before| before == "[") {
            continue;
        }
        job.append(line.get(at..range.start).unwrap_or_default(), 0.0, plain.clone());
        job.append(line.get(range.clone()).unwrap_or_default(), 0.0, figure.clone());
        at = range.end;
    }
    job.append(line.get(at..).unwrap_or_default(), 0.0, plain);
    job
}

/// The model and the language that will be used, as two drop-downs.
fn choices(app: &mut WordApp, ui: &mut Ui, enabled: bool) {
    ui.horizontal(|ui| {
        let tier = app.ui.speech.tier();
        ui.add_enabled_ui(enabled, |ui| {
            let model = craft_ui::ComboBox::from_id_salt("speech_model").selected_text(tl!(tier_name(tier))).width(92.0).show_ui(ui, |ui| {
                for choice in [Tier::Heavy, Tier::Medium, Tier::Light] {
                    let label = format!("{} · {}", tl!(tier_name(choice)), megabytes(choice.spec().size()));
                    if ui.selectable_label(choice == tier, label).clicked() && choice != tier {
                        let _ = app.run("ui.agentSpeechModel", json!({"model": choice.id()}));
                    }
                }
            });
            model.response.on_hover_text(tl!("The speech model. Heavy hears a meeting room best and takes longest; Light is quick and misses more."));
            let language = app.ui.speech.language.clone();
            let shown = LANGUAGES.iter().find(|(code, _)| *code == language).map_or(LANGUAGES[0].1, |(_, name)| name);
            let picker = craft_ui::ComboBox::from_id_salt("speech_language").selected_text(tl!(shown)).width(104.0).show_ui(ui, |ui| {
                for (code, name) in LANGUAGES {
                    if ui.selectable_label(code == language, tl!(name)).clicked() && code != language {
                        let _ = app.run("ui.agentSpeechLanguage", json!({"language": if code.is_empty() { "auto" } else { code }}));
                    }
                }
            });
            picker.response.on_hover_text(tl!("The language spoken in the recording."));
        });
    });
}

/// The transcript and what can be done with it.
fn transcript(app: &mut WordApp, ui: &mut Ui, t: &Tokens, heard: &Heard) {
    let summary =
        crate::i18n::fmt(tl!("{length} of audio, {n} lines"), &[("length", &clock(heard.seconds)), ("n", &heard.segments.len().to_string())]);
    ui.label(egui::RichText::new(summary).size(11.5).color(t.text_dim));
    if heard.skipped > 0 {
        ui.label(
            egui::RichText::new(crate::i18n::tn(
                u64::from(heard.skipped),
                "{n} damaged piece of the file was left out.",
                "{n} damaged pieces of the file were left out.",
            ))
            .size(11.0)
            .color(t.text_dim),
        );
    }
    let times = !app.agent.speech.no_times;
    egui::Frame::NONE
        .fill(t.input)
        .stroke(egui::Stroke::new(1.0, t.input_border))
        .corner_radius(6.0)
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("speech_transcript").max_height(180.0).auto_shrink([false, true]).show(ui, |ui| {
                if heard.segments.is_empty() {
                    ui.label(egui::RichText::new(tl!("Nothing was said in the recording.")).size(12.0).color(t.text_dim));
                }
                for line in heard.lines(times) {
                    ui.add(egui::Label::new(marked(&line, t)).wrap());
                }
            });
        });
    ui.label(
        egui::RichText::new(tl!("Written by a speech model on this computer. Check names and the marked figures against the recording."))
            .size(11.0)
            .color(t.text_dim),
    );
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(tl!("Chaired by")).size(11.5));
        let mut leader = app.agent.offline.leader.clone();
        if ui.add(egui::TextEdit::singleline(&mut leader).desired_width(110.0)).changed() {
            let _ = app.run("ui.agentMinutesLeader", json!({"text": leader}));
        }
        let kind = app.agent.offline.kind;
        let meeting = kind == warkah_minutes::notes::Kind::Meeting;
        craft_ui::ComboBox::from_id_salt("speech_kind").selected_text(if meeting { tl!("Meeting") } else { tl!("Talk") }).width(84.0).show_ui(
            ui,
            |ui| {
                for (id, name, on) in [("meeting", "Meeting", meeting), ("talk", "Talk", !meeting)] {
                    if ui.selectable_label(on, tl!(name)).clicked() {
                        let _ = app.run("ui.agentMinutesKind", json!({"kind": id}));
                    }
                }
            },
        );
    });
    let mut with_times = times;
    if ui.checkbox(&mut with_times, tl!("With times")).changed() {
        let _ = app.run("ui.agentSpeechTimes", json!({"value": with_times}));
    }
    ui.horizontal_wrapped(|ui| {
        let any = !heard.segments.is_empty();
        if ui
            .add_enabled(any, egui::Button::new(tl!("Insert into Document")))
            .on_hover_text(tl!("Put the transcript into the document, at the cursor."))
            .clicked()
        {
            let _ = app.run("ui.agentSpeechInsert", json!({}));
        }
        if ui
            .add_enabled(any, egui::Button::new(tl!("Minutes Outline")))
            .on_hover_text(tl!("Put the headings of minutes into the document, left empty to fill in, with the transcript under them."))
            .clicked()
        {
            let _ = app.run("ui.agentSpeechInsert", json!({"outline": true}));
        }
        // With Claude: the transcript goes to Anthropic through Claude Code, as anything sent in
        // this pane does.
        let hint = tl!("Sends the transcript to Claude, which drafts it into the document. Notulen Offline does this without sending anything.");
        if ui.add_enabled(any, egui::Button::new(tl!("Summary with Claude"))).on_hover_text(hint).clicked()
            && let Err(e) = app.run("ui.agentSpeechAsk", json!({}))
        {
            app.agent.speech.error = Some(e);
        }
        if ui.add_enabled(any, egui::Button::new(tl!("Minutes with Claude"))).on_hover_text(hint).clicked()
            && let Err(e) = app.run("ui.agentSpeechAsk", json!({"minutes": true}))
        {
            app.agent.speech.error = Some(e);
        }
        ui.add_enabled_ui(any, |ui| {
            ui.menu_button(tl!("Save As…"), |ui| {
                if ui.button(tl!("Word Document (.docx)")).clicked() {
                    let _ = app.run("ui.agentSpeechSave", json!({}));
                    ui.close();
                }
                if ui.button(tl!("PDF (.pdf)")).clicked() {
                    let _ = app.run("ui.agentSpeechSave", json!({"format": "pdf"}));
                    ui.close();
                }
            });
        });
    });
}

/// The section: the file, the model and language, how far it is, and the transcript.
pub(crate) fn section(app: &mut WordApp, ui: &mut Ui, t: &Tokens) {
    let header = egui::CollapsingHeader::new(egui::RichText::new(tl!("Transcribe Audio")).strong()).id_salt("speech_section").default_open(false);
    header.show(ui, |ui| {
        ui.label(
            egui::RichText::new(tl!(
                "What is said in a recording, written out on this computer. Needs no account, and the recording is not sent anywhere."
            ))
            .size(11.0)
            .color(t.text_dim),
        );
        ui.add_space(4.0);
        let phase = app.agent.speech.running.as_ref().map(|r| r.phase.clone());
        let busy = phase.is_some();
        ui.horizontal(|ui| {
            if ui.add_enabled(!busy, egui::Button::new(tl!("Choose Audio…"))).clicked() {
                let _ = app.run("ui.agentSpeechFile", json!({}));
            }
            let name = app.agent.speech.file.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned());
            match name {
                Some(name) => ui.add(egui::Label::new(egui::RichText::new(name).size(12.0)).truncate()),
                None => ui.label(egui::RichText::new(tl!("No file chosen")).size(12.0).color(t.text_dim)),
            };
        });
        ui.horizontal(|ui| {
            if app.agent.recorder.running() {
                ui.label(egui::RichText::new(crate::agent::record::clock(app.agent.recorder.seconds())).monospace());
                if ui.button(tl!("Finish Recording")).clicked() {
                    let _ = app.run("ui.agentRecordFinish", json!({"to": "pane"}));
                }
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
            } else if ui
                .add_enabled(!busy, egui::Button::new(tl!("Record…")))
                .on_hover_text(tl!("Record from the microphone. Make sure the people in the meeting know it is being recorded."))
                .clicked()
            {
                let _ = app.run("ui.agentRecordStart", json!({}));
            }
        });
        if let Some(why) = app.agent.recorder.error().map(str::to_string) {
            ui.add(egui::Label::new(egui::RichText::new(why).color(ui.visuals().error_fg_color)).wrap());
        }
        choices(app, ui, !busy);
        if let Some(phase) = &phase {
            let (line, fraction) = progress(phase);
            ui.label(egui::RichText::new(line).size(11.5));
            ui.horizontal(|ui| {
                match fraction {
                    Some(f) => {
                        ui.add(egui::ProgressBar::new(f).desired_width((ui.available_width() - 64.0).max(60.0)).desired_height(6.0));
                    }
                    None => {
                        ui.spinner();
                    }
                }
                if ui.button(tl!("Stop")).clicked() {
                    let _ = app.run("ui.agentSpeechStop", json!({}));
                }
            });
        } else if app.agent.speech.ask_download {
            let spec = app.ui.speech.tier().spec();
            let ask = crate::i18n::fmt(
                tl!("The {model} model ({size}) is not on this computer yet. It is downloaded once, from huggingface.co/{repository}."),
                &[("model", tl!(tier_name(spec.tier))), ("size", &megabytes(spec.size())), ("repository", spec.repository)],
            );
            ui.add(egui::Label::new(egui::RichText::new(ask).size(11.5)).wrap());
            ui.horizontal(|ui| {
                if ui.button(tl!("Download and Transcribe")).clicked() {
                    let _ = app.run("ui.agentSpeechStart", json!({"download": true}));
                }
                if ui.button(tl!("Cancel")).clicked() {
                    let _ = app.run("ui.agentSpeechStop", json!({}));
                }
            });
        } else if ui.add_enabled(app.agent.speech.file.is_some(), egui::Button::new(tl!("Transcribe"))).clicked() {
            let _ = app.run("ui.agentSpeechStart", json!({}));
        }
        if let Some(why) = app.agent.speech.error.clone() {
            ui.add(egui::Label::new(egui::RichText::new(why).color(ui.visuals().error_fg_color)).wrap());
        }
        if let Some(heard) = app.agent.speech.heard.clone() {
            ui.add_space(4.0);
            transcript(app, ui, t, &heard);
        }
    });
    ui.separator();
}

#[cfg(test)]
mod tests;
