//! The engine on this computer: where it is kept, fetching and checking it, starting it when
//! there is work and stopping it when there is none.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::pins::{self, EnginePin};
use crate::{Engine, Facts, Session, State, Step, client, wav};

/// Fetches the engine's release file to a path, checking it against the pinned size and
/// SHA-256 and going on from where an earlier try stopped; it tells bytes so far, of how many.
/// `Err(client::STOPPED)` when the user gave up.
pub type Fetch = Box<dyn Fn(&EnginePin, &Path, &mut dyn FnMut(u64, u64)) -> Result<(), String> + Send + Sync>;

/// The engine Warkah keeps for itself under `root`.
pub struct Local {
    root: PathBuf,
    fetch: Fetch,
    /// A program to use instead of the fetched one (`WARKAH_OLLAMA`), for developers.
    program: Option<PathBuf>,
}

/// What is installed, as written down when it was checked.
fn marker(root: &Path) -> Value {
    std::fs::read_to_string(root.join("installed.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null)
}

fn exe() -> &'static str {
    if cfg!(windows) { "ollama.exe" } else { "ollama" }
}

fn folder_size(dir: &Path, depth: u32) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    entries
        .flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() && depth < 12 => folder_size(&e.path(), depth + 1),
            Ok(m) if m.is_file() => m.len(),
            _ => 0,
        })
        .sum()
}

impl Local {
    pub fn new(root: PathBuf, fetch: Fetch) -> Local {
        let program = std::env::var_os("WARKAH_OLLAMA").filter(|v| !v.is_empty()).map(PathBuf::from);
        Local { root, fetch, program }
    }

    fn engine_dir(&self, version: &str) -> PathBuf {
        self.root.join("engine").join(version)
    }

    /// The program to start, when it is on the computer.
    fn program(&self) -> Option<PathBuf> {
        if let Some(own) = &self.program {
            return own.is_file().then(|| own.clone());
        }
        let path = self.engine_dir(pins::engine()?.version).join(exe());
        path.is_file().then_some(path)
    }

    fn models(&self) -> PathBuf {
        self.root.join("models")
    }

    /// Unpacks the release file into the engine's folder, through a folder beside it so that a
    /// half-unpacked engine is never taken for a whole one.
    fn unpack(&self, zip_path: &Path, pin: &EnginePin) -> Result<(), String> {
        let dest = self.engine_dir(pin.version);
        let partial = self.root.join("engine").join(format!("{}.partial", pin.version));
        let _ = std::fs::remove_dir_all(&partial);
        std::fs::create_dir_all(&partial).map_err(|e| format!("couldn't create {} ({e})", partial.display()))?;
        let file = std::fs::File::open(zip_path).map_err(|e| format!("couldn't open {} ({e})", zip_path.display()))?;
        let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file)).map_err(|e| format!("the engine's file is not a zip archive ({e})"))?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| format!("the engine's file could not be read ({e})"))?;
            // A name that would land outside the folder is not unpacked.
            let Some(name) = entry.enclosed_name() else { continue };
            let out = partial.join(name);
            if entry.is_dir() {
                std::fs::create_dir_all(&out).map_err(|e| format!("couldn't create {} ({e})", out.display()))?;
                continue;
            }
            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent).map_err(|e| format!("couldn't create {} ({e})", parent.display()))?;
            }
            let mut to = std::fs::File::create(&out).map_err(|e| format!("couldn't write {} ({e})", out.display()))?;
            std::io::copy(&mut entry, &mut to).map_err(|e| format!("couldn't write {} ({e})", out.display()))?;
        }
        if !partial.join(exe()).is_file() {
            return Err("the engine's file does not hold the engine".into());
        }
        let _ = std::fs::remove_dir_all(&dest);
        std::fs::rename(&partial, &dest).map_err(|e| format!("couldn't put the engine in place ({e})"))?;
        // Engines of earlier versions are not kept.
        if let Ok(others) = std::fs::read_dir(self.root.join("engine")) {
            for other in others.flatten().filter(|o| o.path() != dest) {
                let _ = std::fs::remove_dir_all(other.path());
            }
        }
        Ok(())
    }

    fn lease(&self) -> Result<Lease, String> {
        let program = self.program().ok_or("the engine is not installed")?;
        Lease::take(&program, &self.models())
    }
}

impl Engine for Local {
    fn state(&self) -> State {
        let marked = marker(&self.root);
        let model = marked.get("model").and_then(Value::as_str).unwrap_or_default();
        State {
            available: self.program.is_some() || pins::engine().is_some(),
            engine: self.program().is_some(),
            model: !model.is_empty(),
            current: model.starts_with(pins::MODEL.id),
            used: folder_size(&self.root, 0),
        }
    }

    fn facts(&self) -> Facts {
        Facts {
            engine_size: pins::engine().map_or(0, |p| p.size),
            model_size: pins::MODEL.size,
            free_disk: crate::system::free_disk(&self.root),
            memory: crate::system::memory(),
        }
    }

    fn install(&self, cancel: &AtomicBool, tell: &mut dyn FnMut(Step)) -> Result<(), String> {
        if self.program().is_none() {
            let pin = pins::engine().ok_or("Notulen Offline cannot be installed on this kind of computer yet")?;
            let name = pin.url.rsplit('/').next().unwrap_or("engine.zip");
            let zip_path = self.root.join("downloads").join(name);
            tell(Step::Engine { done: 0, total: pin.size });
            (self.fetch)(&pin, &zip_path, &mut |done, total| tell(Step::Engine { done, total }))?;
            if cancel.load(Ordering::Relaxed) {
                return Err(client::STOPPED.into());
            }
            tell(Step::Unpack);
            self.unpack(&zip_path, &pin)?;
            let _ = std::fs::remove_file(&zip_path);
        }
        let lease = self.lease()?;
        tell(Step::Model { done: 0, total: pins::MODEL.size });
        client::pull(&lease.base, pins::MODEL.name, cancel, &mut |done, total| tell(Step::Model { done, total }))?;
        tell(Step::Verify);
        let digest = client::digest(&lease.base, pins::MODEL.name)?.ok_or("the engine does not have the model it fetched")?;
        if !digest.starts_with(pins::MODEL.id) {
            return Err(format!(
                "the model's publisher has changed it since this Warkah was released (it is now {}), so it is not used. A newer Warkah may know it.",
                digest.chars().take(12).collect::<String>()
            ));
        }
        let engine = pins::engine().map_or("own", |p| p.version);
        let written = json!({"engine": engine, "model": digest, "name": pins::MODEL.name}).to_string();
        std::fs::write(self.root.join("installed.json"), written).map_err(|e| format!("couldn't note what was installed ({e})"))
    }

    fn remove(&self) -> Result<(), String> {
        if Lease::in_use() {
            return Err("the engine is at work; wait for it to finish, or stop it, first".into());
        }
        for part in ["engine", "models", "downloads", "installed.json"] {
            let path = self.root.join(part);
            let gone = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
            if let Err(e) = gone
                && e.kind() != std::io::ErrorKind::NotFound
            {
                return Err(format!("couldn't remove {} ({e})", path.display()));
            }
        }
        Ok(())
    }

    fn open(&self) -> Result<Box<dyn Session>, String> {
        let state = self.state();
        if !state.engine || !state.model || !state.current {
            return Err("the engine or its model is not installed".into());
        }
        Ok(Box::new(self.lease()?))
    }
}

/// The engine running, shared by everything at work in this program.
struct Running {
    child: Child,
    base: String,
    users: usize,
}

static RUNNING: Mutex<Option<Running>> = Mutex::new(None);

fn running() -> std::sync::MutexGuard<'static, Option<Running>> {
    RUNNING.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A use of the running engine. The engine is stopped when the last one goes.
pub struct Lease {
    base: String,
}

impl Lease {
    fn in_use() -> bool {
        running().is_some()
    }

    fn take(program: &Path, models: &Path) -> Result<Lease, String> {
        let mut slot = running();
        if let Some(r) = slot.as_mut() {
            // It may have died since (the user ended it): start afresh then.
            if matches!(r.child.try_wait(), Ok(None)) {
                r.users += 1;
                return Ok(Lease { base: r.base.clone() });
            }
            *slot = None;
        }
        // A port nobody has, on this computer only.
        let port = std::net::TcpListener::bind(("127.0.0.1", 0))
            .and_then(|l| l.local_addr())
            .map_err(|e| format!("no port to start the engine on ({e})"))?
            .port();
        std::fs::create_dir_all(models).map_err(|e| format!("couldn't create {} ({e})", models.display()))?;
        let mut command = Command::new(program);
        command
            .arg("serve")
            .env("OLLAMA_HOST", format!("127.0.0.1:{port}"))
            .env("OLLAMA_MODELS", models)
            .env("OLLAMA_KEEP_ALIVE", "5m")
            .env("OLLAMA_NO_CLOUD", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // CREATE_NO_WINDOW: no console window flashes up.
            command.creation_flags(0x0800_0000);
        }
        let mut child = command.spawn().map_err(|e| format!("the engine could not be started ({e})"))?;
        let base = format!("http://127.0.0.1:{port}");
        let began = Instant::now();
        while client::version(&base).is_none() {
            let ended = !matches!(child.try_wait(), Ok(None));
            if ended || began.elapsed() > Duration::from_secs(60) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(if ended {
                    "the engine stopped as soon as it started".into()
                } else {
                    "the engine did not answer within a minute".into()
                });
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        *slot = Some(Running { child, base: base.clone(), users: 1 });
        Ok(Lease { base })
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        let mut slot = running();
        let Some(r) = slot.as_mut() else { return };
        r.users = r.users.saturating_sub(1);
        if r.users > 0 {
            return;
        }
        // The model's own process ends when the model is put away; then the engine is ended.
        client::unload(&r.base);
        let _ = r.child.kill();
        let _ = r.child.wait();
        *slot = None;
    }
}

impl Session for Lease {
    fn hear(&mut self, samples: &[f32], language: &str) -> Result<String, String> {
        client::hear(&self.base, &wav::encode(samples), language)
    }

    fn write(&mut self, prompt: &str, max: u32, cancel: &AtomicBool) -> Result<String, String> {
        client::write(&self.base, prompt, max, cancel)
    }
}
