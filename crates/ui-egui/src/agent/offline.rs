//! Notulen Offline: a recording written out and drafted into notes by a model that runs on
//! this computer (`warkah-minutes`), with nothing sent anywhere.
//!
//! What is here belongs to one window: the recording chosen, its transcript, the work under
//! way. The engine and its model are the computer's: one installation, shown the same from
//! every window ([`Shared`]), and heavy work takes turns with the other windows' ([`turns`]).
//! The dialog that shows all this is `dialogs::minutes_dialog`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use warkah_minutes::notes::{self, Brief, Kind, Notes};
use warkah_minutes::{Engine, STOPPED, Step, wav};
use warkah_transcribe::clean;

use super::speech::{is_audio, turns};
use crate::WordApp;

/// A stretch of the recording shown as one part of the work, in seconds.
pub const PART: f32 = 930.0;

/// The most that goes to the model at once, in seconds: what it was trained to hear.
const PIECE: usize = 30;

/// The dialog's pages.
pub const PAGES: [(&str, &str); 4] = [("upload", "Upload Audio"), ("record", "Recording"), ("glossary", "Glossary"), ("engine", "Engine and Model")];

/// How installing stands, for every window.
#[derive(Default)]
pub struct Setup {
    pub running: bool,
    pub step: Option<Step>,
    pub error: Option<String>,
    /// It finished well, and nobody has gone on from there yet.
    pub done: bool,
    pub began: Option<Instant>,
    cancel: Arc<AtomicBool>,
}

/// The computer's engine and how its installation stands.
pub struct Shared {
    pub engine: Arc<dyn Engine>,
    setup: Mutex<Setup>,
    /// Pauses the engine's download when installing is given up.
    stop: Arc<Mutex<Arc<warkah_update::http::Stop>>>,
}

impl Shared {
    /// An engine of the caller's own (tests put a stand-in here).
    pub fn new(engine: Arc<dyn Engine>) -> Arc<Shared> {
        Arc::new(Shared { engine, setup: Mutex::default(), stop: Arc::default() })
    }

    /// The engine Warkah keeps in its data folder, fetched with the update crate's download:
    /// resumed where it stopped and checked against the pinned SHA-256.
    fn local() -> Option<Arc<Shared>> {
        let root = warkah_transcribe::models::default_root()?.with_file_name("offline");
        let stop: Arc<Mutex<Arc<warkah_update::http::Stop>>> = Arc::default();
        let held = stop.clone();
        let fetch: warkah_minutes::Fetch = Box::new(move |pin, dest, progress| {
            let stop = held.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
            let http = warkah_update::Http::new(&format!("Warkah/{}", env!("CARGO_PKG_VERSION")))?;
            http.download(pin.url, dest, pin.size, pin.sha256, &stop, &mut |t| {
                let (warkah_update::http::Transfer::Bytes { done, total } | warkah_update::http::Transfer::Reconnecting { done, total }) = t;
                progress(done, total);
            })
            .map_err(|e| if e == warkah_update::http::PAUSED || e == warkah_update::http::CANCELLED { STOPPED.to_string() } else { e })
        });
        let engine = Arc::new(warkah_minutes::Local::new(root, fetch));
        Some(Arc::new(Shared { engine, setup: Mutex::default(), stop }))
    }

    pub fn setup(&self) -> std::sync::MutexGuard<'_, Setup> {
        self.setup.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Starts installing (or bringing up to date), unless that is under way.
    fn install(self: &Arc<Self>, ctx: Option<egui::Context>) {
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut setup = self.setup();
            if setup.running {
                return;
            }
            *setup = Setup { running: true, began: Some(Instant::now()), cancel: cancel.clone(), ..Setup::default() };
        }
        *self.stop.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Arc::default();
        let shared = self.clone();
        std::thread::spawn(move || {
            let repaint = || {
                if let Some(ctx) = &ctx {
                    ctx.request_repaint();
                }
            };
            let done = shared.engine.install(&cancel, &mut |step| {
                shared.setup().step = Some(step);
                repaint();
            });
            let mut setup = shared.setup();
            setup.running = false;
            match done {
                Ok(()) => setup.done = true,
                // Given up: what was fetched is kept, and nothing went wrong.
                Err(e) if e == STOPPED => setup.step = None,
                Err(e) => setup.error = Some(e),
            }
            drop(setup);
            repaint();
        });
    }

    fn stop_install(&self) {
        self.setup().cancel.store(true, Ordering::Relaxed);
        self.stop.lock().unwrap_or_else(std::sync::PoisonError::into_inner).pause();
    }
}

/// The engine this window uses: the host's (tests), or the computer's own.
pub fn shared(app: &WordApp) -> Option<Arc<Shared>> {
    if let Some(own) = &app.services.minutes {
        return Some(own.clone());
    }
    static LOCAL: OnceLock<Option<Arc<Shared>>> = OnceLock::new();
    LOCAL.get_or_init(Shared::local).clone()
}

/// How one part of the recording stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartState {
    Waiting,
    Working,
    Done,
}

/// A part of the recording: from when to when, in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    pub from: f32,
    pub to: f32,
    pub state: PartState,
}

/// What the work under way is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doing {
    /// Another window's work has the turn.
    Waiting,
    Starting,
    Hearing,
    /// Drafting the notes: stretch `done` of `total` is being written.
    Writing {
        done: usize,
        total: usize,
    },
}

enum Event {
    Waiting,
    Starting,
    Length(f32),
    Piece { start: f32, end: f32, text: String },
    Heard,
    Writing { done: usize, total: usize },
    Notes(Notes),
    Failed(String),
}

/// Work under way, for one window. Dropping it tells the thread to give up.
struct Job {
    events: Receiver<Event>,
    cancel: Arc<AtomicBool>,
    doing: Doing,
    /// The notes are minutes (not a summary), when notes are being drafted.
    minutes: bool,
    began: Instant,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// What the user asked for, done between frames.
enum Action {
    Start,
    Stop,
    Write { minutes: bool },
    Insert,
    Save { path: PathBuf, pdf: bool },
}

/// Notulen Offline in one window.
#[derive(Default)]
pub struct Offline {
    file: Option<PathBuf>,
    /// The recording's size in bytes.
    bytes: u64,
    seconds: Option<f32>,
    pub leader: String,
    pub kind: Kind,
    job: Option<Job>,
    parts: Vec<Part>,
    /// The transcript, a line a piece with its time in front. The user may correct it.
    pub text: String,
    /// How long writing it out took.
    took: Option<Duration>,
    error: Option<String>,
    actions: Vec<Action>,
}

impl Offline {
    /// A new window's: nothing chosen, nothing written out.
    pub(crate) fn beside(&self) -> Offline {
        Offline::default()
    }

    pub(crate) fn has_work(&self) -> bool {
        self.job.is_some() || !self.actions.is_empty()
    }

    /// Whether something is being written out or drafted now: what closing the window gives up.
    pub(crate) fn running(&self) -> bool {
        self.job.is_some()
    }

    /// Gives up the work under way and what was asked for but not begun.
    pub(crate) fn stop_all(&mut self) {
        self.job = None;
        self.actions.clear();
    }

    pub fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    pub fn seconds(&self) -> Option<f32> {
        self.seconds
    }

    pub fn doing(&self) -> Option<Doing> {
        self.job.as_ref().map(|j| j.doing)
    }

    /// Since when the work under way runs.
    pub fn began(&self) -> Option<Instant> {
        self.job.as_ref().map(|j| j.began)
    }

    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    pub fn took(&self) -> Option<Duration> {
        self.took
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The transcript is whole: every part written out, nothing under way.
    pub fn heard(&self) -> bool {
        self.took.is_some() && !self.text.trim().is_empty()
    }

    fn brief(&self, language: &str) -> Brief {
        Brief { kind: self.kind, leader: self.leader.trim().to_string(), language: language.to_string() }
    }

    fn name(&self) -> String {
        self.file.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }
}

/// A time in the recording as the transcript shows it: `02:05`, `1:02:03`.
pub fn stamp(seconds: f32) -> String {
    let s = if seconds.is_finite() && seconds > 0.0 { seconds as u64 } else { 0 };
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{:02}:{:02}", s / 60, s % 60) }
}

/// A transcript line without the time in front.
pub fn spoken(line: &str) -> &str {
    let line = line.trim();
    match line.strip_prefix('[').and_then(|rest| rest.split_once(']')) {
        Some((time, said)) if time.len() <= 8 && time.bytes().all(|b| b.is_ascii_digit() || b == b':') => said.trim_start(),
        _ => line,
    }
}

/// Chooses the recording to write out. What was written out of another one goes.
pub(crate) fn set_file(app: &mut WordApp, path: &Path) -> Result<(), String> {
    if !is_audio(path) {
        return Err(tl!("That is not an audio file Warkah reads: choose a WAV, MP3, M4A, FLAC or OGG recording.").to_string());
    }
    let meta = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("{}: {}", path.display(), tl!("not a file")));
    }
    if app.agent.offline.running() {
        return Err(tl!("Stop the work under way before choosing another recording.").to_string());
    }
    // How long it is, when the file says: read from its header, not by decoding it.
    let seconds = warkah_transcribe::audio::Stream::open(path).ok().and_then(|s| s.seconds());
    let o = &mut app.agent.offline;
    *o = Offline {
        file: Some(path.to_path_buf()),
        bytes: meta.len(),
        seconds,
        leader: std::mem::take(&mut o.leader),
        kind: o.kind,
        ..Offline::default()
    };
    Ok(())
}

/// The parts a recording `seconds` long is shown in.
fn parts_of(seconds: f32) -> Vec<Part> {
    let n = (seconds / PART).ceil().max(1.0) as usize;
    (0..n.min(1000)).map(|i| Part { from: i as f32 * PART, to: ((i + 1) as f32 * PART).min(seconds), state: PartState::Waiting }).collect()
}

/// Whether there is next to nothing to hear in `piece`: a model asked about silence makes
/// words up.
fn silent(piece: &[f32]) -> bool {
    let energy: f32 = piece.iter().map(|s| s * s).sum();
    piece.is_empty() || (energy / piece.len() as f32).sqrt() < 0.0015
}

/// Writes the recording out, half a minute at a time, cut where it is quiet.
fn hear(
    shared: &Shared,
    file: &Path,
    language: &str,
    glossary: &clean::Glossary,
    cancel: &AtomicBool,
    tell: &mut dyn FnMut(Event),
) -> Result<(), String> {
    let Some(_turn) = turns().take(cancel, &mut || tell(Event::Waiting)) else { return Err(STOPPED.into()) };
    tell(Event::Starting);
    let mut session = shared.engine.open()?;
    let mut stream = warkah_transcribe::audio::Stream::open(file).map_err(|e| e.to_string())?;
    if let Some(seconds) = stream.seconds() {
        tell(Event::Length(seconds));
    }
    let rate = warkah_transcribe::RATE;
    let max = PIECE * rate;
    let mut at = 0usize;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(STOPPED.into());
        }
        stream.fill(max + 1).map_err(|e| e.to_string())?;
        let ready = stream.buffer();
        if ready.is_empty() {
            break;
        }
        let n = wav::cut(ready, max).clamp(1, ready.len());
        let piece = ready.get(..n).unwrap_or(ready);
        let said = if silent(piece) { String::new() } else { clean::clean(&session.hear(piece, language)?, glossary, language) };
        tell(Event::Piece { start: at as f32 / rate as f32, end: (at + n) as f32 / rate as f32, text: said });
        at += n;
        stream.consume(n);
    }
    // The engine is let go before the work is said to be done: what the user starts next (the
    // notes, another recording) must not find it still in use, nor wait behind its going.
    drop(session);
    tell(Event::Heard);
    Ok(())
}

/// Drafts the notes: the model writes them for a stretch of the transcript at a time, and
/// what it wrote is put together by rule.
fn draft(shared: &Shared, text: &str, brief: &Brief, cancel: &AtomicBool, tell: &mut dyn FnMut(Event)) -> Result<(), String> {
    let said: Vec<&str> = text.lines().map(spoken).filter(|l| !l.is_empty()).collect();
    let stretches = notes::stretches(&said.join("\n"), notes::STRETCH);
    if stretches.is_empty() {
        return Err(tl!("There is no transcript yet.").to_string());
    }
    let Some(_turn) = turns().take(cancel, &mut || tell(Event::Waiting)) else { return Err(STOPPED.into()) };
    tell(Event::Writing { done: 0, total: stretches.len() });
    let mut session = shared.engine.open()?;
    let headings = brief.headings();
    let mut parts = Vec::new();
    for (i, stretch) in stretches.iter().enumerate() {
        tell(Event::Writing { done: i, total: stretches.len() });
        let answer = session.write(&format!("{}{stretch}", brief.prompt(i + 1, stretches.len())), notes::ANSWER, cancel)?;
        parts.push(notes::read(&answer, &headings));
    }
    let joined = notes::join(&parts, &headings);
    if joined.is_empty() {
        return Err(tl!("The model wrote nothing that could be used as notes. Check the transcript, then try again.").to_string());
    }
    // Let go before the notes are handed over, as in `hear`.
    drop(session);
    tell(Event::Notes(joined));
    Ok(())
}

fn spawn(
    app: &mut WordApp,
    ctx: &egui::Context,
    doing: Doing,
    minutes: bool,
    work: impl FnOnce(&Shared, &AtomicBool, &mut dyn FnMut(Event)) -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    let shared = shared(app).ok_or_else(|| tl!("Notulen Offline is not available on this computer.").to_string())?;
    if !shared.engine.state().ready() {
        return Err(tl!("The engine is not installed yet. Open Notulen Offline to install it.").to_string());
    }
    let (tx, rx) = channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let (flag, ctx) = (cancel.clone(), ctx.clone());
    std::thread::spawn(move || {
        let mut tell = |event: Event| {
            let _ = tx.send(event);
            ctx.request_repaint();
        };
        if let Err(e) = work(&shared, &flag, &mut tell) {
            tell(Event::Failed(e));
        }
    });
    app.agent.offline.job = Some(Job { events: rx, cancel, doing, minutes, began: Instant::now() });
    app.agent.offline.error = None;
    Ok(())
}

fn start(app: &mut WordApp, ctx: &egui::Context) -> Result<(), String> {
    let file = app.agent.offline.file.clone().ok_or_else(|| tl!("Choose an audio file first.").to_string())?;
    if app.agent.offline.running() {
        return Ok(());
    }
    let language = app.ui.speech.language.clone();
    let glossary = app.ui.speech.glossary();
    spawn(app, ctx, Doing::Starting, false, move |shared, cancel, tell| hear(shared, &file, &language, &glossary, cancel, tell))?;
    let o = &mut app.agent.offline;
    o.text.clear();
    o.took = None;
    o.parts = o.seconds.map(parts_of).unwrap_or_default();
    Ok(())
}

fn write(app: &mut WordApp, ctx: &egui::Context, minutes: bool) -> Result<(), String> {
    if app.agent.offline.running() {
        return Err(tl!("Wait for the work under way to finish first.").to_string());
    }
    let text = app.agent.offline.text.clone();
    if text.trim().is_empty() {
        return Err(tl!("There is no transcript yet.").to_string());
    }
    let brief = app.agent.offline.brief(&app.ui.speech.language);
    spawn(app, ctx, Doing::Starting, minutes, move |shared, cancel, tell| draft(shared, &text, &brief, cancel, tell))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// How long a recording is, in words: `1 h 2 min`, `45 s`.
pub fn length(seconds: f32) -> String {
    let s = if seconds.is_finite() && seconds > 0.0 { seconds.round() as u64 } else { 0 };
    let (h, m) = (s / 3600, s / 60 % 60);
    let (hours, minutes) = (h.to_string(), m.to_string());
    if h > 0 {
        crate::i18n::fmt(tl!("{hours} h {minutes} min"), &[("hours", &hours), ("minutes", &minutes)])
    } else if m > 0 {
        crate::i18n::fmt(tl!("{minutes} min"), &[("minutes", &minutes)])
    } else {
        crate::i18n::fmt(tl!("{seconds} s"), &[("seconds", &s.to_string())])
    }
}

/// The notes as a document. Its words are in the recording's language, like the notes
/// themselves, not in the language of the menus.
fn notes_html(o: &Offline, notes: &Notes, minutes: bool, language: &str) -> String {
    let english = language == "en";
    let title = match (minutes, english) {
        (true, false) => "Notulen (draf)",
        (true, true) => "Minutes (draft)",
        (false, false) => "Rangkuman (draf)",
        (false, true) => "Summary (draft)",
    };
    let mut out = format!("<html><body><h1>{}</h1>", escape(title));
    let source = match o.seconds {
        Some(s) => format!("{} · {}", o.name(), stamp(s)),
        None => o.name(),
    };
    out.push_str(&format!("<p>{}: {}</p>", if english { "Recording" } else { "Rekaman" }, escape(&source)));
    if minutes {
        let kind = match (o.kind, english) {
            (Kind::Meeting, false) => "Rapat",
            (Kind::Meeting, true) => "Meeting",
            (Kind::Talk, false) => "Paparan",
            (Kind::Talk, true) => "Talk",
        };
        out.push_str(&format!("<p>{}: {}</p>", if english { "Kind of event" } else { "Jenis acara" }, kind));
        if !o.leader.trim().is_empty() {
            out.push_str(&format!("<p>{}: {}</p>", if english { "Chaired by" } else { "Pemimpin rapat" }, escape(o.leader.trim())));
        }
    }
    let note = if english {
        "Drafted on this computer by a model from an automatic transcript. Check names, figures and tasks against the recording before this is used."
    } else {
        "Draf ini disusun model di perangkat ini dari transkrip otomatis. Periksa nama, angka dan tugas dengan rekamannya sebelum dipakai."
    };
    out.push_str(&format!("<p><i>{}</i></p>", escape(note)));
    for (heading, items) in &notes.sections {
        out.push_str(&format!("<h2>{}</h2>", escape(heading)));
        if items.is_empty() {
            out.push_str("<p>-</p>");
        } else {
            out.push_str("<ul>");
            for item in items {
                out.push_str(&format!("<li>{}</li>", escape(item)));
            }
            out.push_str("</ul>");
        }
    }
    out.push_str("</body></html>");
    out
}

fn transcript_html(o: &Offline) -> String {
    let mut out = format!("<html><body><h1>{}</h1><p>{}</p>", escape(tl!("Transcript")), escape(&o.name()));
    out.push_str(&format!(
        "<p><i>{}</i></p>",
        escape(tl!("Written by a speech model on this computer. Check names and figures against the recording."))
    ));
    for line in o.text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        out.push_str(&format!("<p>{}</p>", escape(line)));
    }
    out.push_str("</body></html>");
    out
}

/// Puts `html` into the document at the selection, as Insert › Text from File does.
fn insert_html(app: &mut WordApp, name: &str, html: &str) -> Result<(), String> {
    let path = std::env::temp_dir().join(format!("warkah-minutes-{}-{name}", std::process::id()));
    std::fs::write(&path, html).map_err(|e| format!("{}: {e}", path.display()))?;
    let done = app.run("insert.textFromFile", json!({"path": path.to_string_lossy()}));
    let _ = std::fs::remove_file(&path);
    done.map(|_| ())
}

fn save(app: &mut WordApp, path: &Path, pdf: bool) -> Result<(), String> {
    if app.agent.offline.text.trim().is_empty() {
        return Err(tl!("There is no transcript yet.").to_string());
    }
    let ext = if pdf { "pdf" } else { "docx" };
    let mut path = path.to_path_buf();
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)) {
        let mut name = path.file_name().map(std::ffi::OsStr::to_os_string).ok_or("That is not a file name.")?;
        name.push(format!(".{ext}"));
        path.set_file_name(name);
        if path.exists() {
            return Err(crate::i18n::fmt(tl!("{path} already exists. Save under another name."), &[("path", &path.to_string_lossy())]));
        }
    }
    let doc = warkah_engine::io::open_bytes("transcript.html", transcript_html(&app.agent.offline).as_bytes())?;
    warkah_engine::io::save_path(&path, &doc)?;
    app.status(crate::i18n::fmt(tl!("Transcript saved as {path}"), &[("path", &path.to_string_lossy())]));
    Ok(())
}

/// One thing the work said.
fn took_in(app: &mut WordApp, event: Event) {
    let o = &mut app.agent.offline;
    let doing = |o: &mut Offline, d: Doing| {
        if let Some(job) = o.job.as_mut() {
            job.doing = d;
        }
    };
    match event {
        Event::Waiting => doing(o, Doing::Waiting),
        Event::Starting => doing(o, Doing::Starting),
        Event::Length(seconds) => {
            o.seconds = Some(seconds);
            o.parts = parts_of(seconds);
        }
        Event::Piece { start, end, text } => {
            doing(o, Doing::Hearing);
            if !text.trim().is_empty() {
                o.text.push_str(&format!("[{}] {}\n", stamp(start), text.trim()));
            }
            // A recording that does not say how long it is: one part that grows.
            if o.seconds.is_none() {
                o.parts = vec![Part { from: 0.0, to: end, state: PartState::Working }];
            }
            for part in &mut o.parts {
                part.state = if end >= part.to {
                    PartState::Done
                } else if end >= part.from {
                    PartState::Working
                } else {
                    PartState::Waiting
                };
            }
        }
        Event::Heard => {
            o.took = o.job.take().map(|j| j.began.elapsed());
            for part in &mut o.parts {
                part.state = PartState::Done;
            }
        }
        Event::Writing { done, total } => doing(o, Doing::Writing { done, total }),
        Event::Notes(notes) => {
            let minutes = o.job.take().is_some_and(|j| j.minutes);
            let html = notes_html(o, &notes, minutes, &app.ui.speech.language);
            match insert_html(app, "notes.html", &html) {
                Ok(()) => app.status(tl!("The draft is in the document. Check it against the recording before it is used.")),
                Err(e) => app.agent.offline.error = Some(e),
            }
        }
        Event::Failed(e) => {
            o.job = None;
            for part in &mut o.parts {
                if part.state == PartState::Working {
                    part.state = PartState::Waiting;
                }
            }
            if e != STOPPED {
                o.error = Some(e);
            }
        }
    }
}

/// What the work said and what the user asked for since the last frame.
pub(crate) fn drain(app: &mut WordApp, ctx: &egui::Context) {
    for action in std::mem::take(&mut app.agent.offline.actions) {
        let done = match action {
            Action::Start => start(app, ctx),
            Action::Stop => {
                app.agent.offline.job = None;
                Ok(())
            }
            Action::Write { minutes } => write(app, ctx, minutes),
            Action::Insert => {
                let html = transcript_html(&app.agent.offline);
                if app.agent.offline.text.trim().is_empty() {
                    Err(tl!("There is no transcript yet.").to_string())
                } else {
                    insert_html(app, "transcript.html", &html)
                }
            }
            Action::Save { path, pdf } => save(app, &path, pdf),
        };
        if let Err(e) = done {
            app.agent.offline.error = Some(e);
        }
    }
    while let Some(event) = app.agent.offline.job.as_ref().and_then(|job| job.events.try_recv().ok()) {
        took_in(app, event);
    }
}

fn text_of<'a>(p: &'a Value, key: &str) -> &'a str {
    p.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// Opens the dialog: on the pages when the engine is ready, on installing when it is not.
fn open(app: &mut WordApp) -> Result<Value, String> {
    let shared = shared(app).ok_or_else(|| tl!("Notulen Offline is not available on this computer.").to_string())?;
    let state = shared.engine.state();
    let busy = {
        let setup = shared.setup();
        setup.running || setup.done || setup.error.is_some()
    };
    let setup = !state.ready() || busy;
    app.dialog = Some(crate::dialogs::Dialog::Minutes { page: "upload".into(), setup });
    Ok(json!({"dialog": "minutes", "setup": setup}))
}

/// The commands of Notulen Offline (`ui.agentMinutes…`).
pub(crate) fn command(app: &mut WordApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    let done = match id {
        "ui.agentMinutes" => return Some(open(app)),
        "ui.agentMinutesPage" => {
            let page = text_of(p, "page");
            if !PAGES.iter().any(|(id, _)| *id == page) {
                return Some(Err(format!("no page `{page}`: upload, record, glossary or engine")));
            }
            match &mut app.dialog {
                Some(crate::dialogs::Dialog::Minutes { page: shown, .. }) => *shown = page.to_string(),
                _ => return Some(Err("Notulen Offline is not open".into())),
            }
            json!({"page": page})
        }
        // A path chooses that recording; none asks which (the file dialog).
        "ui.agentMinutesFile" => match p.get("path").and_then(Value::as_str) {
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
                        crate::file_dialogs::AfterPick::MinutesFile,
                    );
                }
                Value::Null
            }
        },
        "ui.agentMinutesLeader" => {
            app.agent.offline.leader = text_of(p, "text").chars().take(120).collect();
            Value::Null
        }
        "ui.agentMinutesKind" => {
            app.agent.offline.kind = match text_of(p, "kind") {
                "meeting" => Kind::Meeting,
                "talk" => Kind::Talk,
                other => return Some(Err(format!("no kind `{other}`: meeting or talk"))),
            };
            Value::Null
        }
        // The transcript as the user corrected it.
        "ui.agentMinutesText" => {
            if app.agent.offline.doing().is_some_and(|d| !matches!(d, Doing::Writing { .. })) {
                return Some(Err(tl!("Wait for the work under way to finish first.").to_string()));
            }
            app.agent.offline.text = text_of(p, "text").to_string();
            Value::Null
        }
        "ui.agentMinutesGlossary" => {
            app.ui.speech.glossary = clean::Glossary::parse(text_of(p, "text")).to_text();
            json!({"entries": app.ui.speech.glossary().entries.len()})
        }
        "ui.agentMinutesStart" => {
            app.agent.offline.actions.push(Action::Start);
            Value::Null
        }
        "ui.agentMinutesStop" => {
            app.agent.offline.actions.push(Action::Stop);
            Value::Null
        }
        // Drafts a summary, or minutes with `minutes`. The dialog closes: the draft arrives in
        // the document.
        "ui.agentMinutesWrite" => {
            let minutes = p.get("minutes").and_then(Value::as_bool).unwrap_or(false);
            app.agent.offline.actions.push(Action::Write { minutes });
            if matches!(app.dialog, Some(crate::dialogs::Dialog::Minutes { .. })) {
                app.dialog = None;
            }
            app.status(if minutes { tl!("Drafting the minutes on this computer…") } else { tl!("Drafting the summary on this computer…") });
            Value::Null
        }
        "ui.agentMinutesInsert" => {
            app.agent.offline.actions.push(Action::Insert);
            Value::Null
        }
        "ui.agentMinutesSave" => {
            let pdf = p.get("format").and_then(Value::as_str) == Some("pdf");
            if let Some(path) = p.get("path").and_then(Value::as_str) {
                app.agent.offline.actions.push(Action::Save { path: PathBuf::from(path), pdf });
            } else {
                let stem = Path::new(&app.agent.offline.name()).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                let name = format!("{stem}.{}", if pdf { "pdf" } else { "docx" });
                let _ = app
                    .ask_file(crate::file_dialogs::FileDialogRequest::Save { name, dir: None }, crate::file_dialogs::AfterPick::MinutesSave { pdf });
            }
            Value::Null
        }
        // Fetches the engine and its model, or brings them up to the versions this Warkah
        // knows: the user's yes to the download.
        "ui.agentMinutesInstall" => {
            let Some(shared) = shared(app) else { return Some(Err(tl!("Notulen Offline is not available on this computer.").to_string())) };
            if !shared.engine.state().available {
                return Some(Err(tl!("Notulen Offline cannot be installed on this kind of computer yet.").to_string()));
            }
            shared.install(app.ctx.clone());
            if let Some(crate::dialogs::Dialog::Minutes { setup, .. }) = &mut app.dialog {
                *setup = true;
            }
            Value::Null
        }
        "ui.agentMinutesInstallStop" => {
            if let Some(shared) = shared(app) {
                shared.stop_install();
            }
            Value::Null
        }
        // Installing ended (well, or not): on to the pages, or away.
        "ui.agentMinutesContinue" => {
            let Some(shared) = shared(app) else { return Some(Err(tl!("Notulen Offline is not available on this computer.").to_string())) };
            {
                let mut setup = shared.setup();
                if !setup.running {
                    *setup = Setup::default();
                }
            }
            let ready = shared.engine.state().ready();
            if let Some(crate::dialogs::Dialog::Minutes { setup, .. }) = &mut app.dialog {
                *setup = !ready;
            }
            json!({"ready": ready})
        }
        "ui.agentMinutesRemove" => {
            let Some(shared) = shared(app) else { return Some(Err(tl!("Notulen Offline is not available on this computer.").to_string())) };
            if shared.setup().running {
                return Some(Err(tl!("Wait for installing to finish, or stop it, first.").to_string()));
            }
            if let Err(e) = shared.engine.remove() {
                return Some(Err(e));
            }
            app.status(tl!("The engine and its model were removed from this computer."));
            Value::Null
        }
        _ => return None,
    };
    Some(Ok(done))
}

#[cfg(test)]
mod tests;
