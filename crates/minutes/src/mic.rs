//! Recording from the microphone into a WAV file the speech models read: 16 kHz, one channel.
//!
//! The file is written as the sound comes, so a long meeting does not sit in memory, and its
//! header is made right when the recording ends. The microphone itself is the system's default
//! one, on Windows; elsewhere [`open`] says it is not available yet.

use std::io::{Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use crate::wav::RATE;

/// A recording under way.
pub trait Capture: Send {
    /// Stops taking sound in for a while, or goes on.
    fn pause(&mut self, paused: bool);
    /// How much has been recorded, in seconds.
    fn seconds(&self) -> f32;
    /// Ends the recording and makes the file whole.
    fn finish(self: Box<Self>) -> Result<(), String>;
}

/// Sound at any rate written as a 16 kHz file: each sample of the file is the average of the
/// stretch of sound it stands for (which also keeps what is above 8 kHz from folding back).
pub struct Writer<W: Write + Seek> {
    out: W,
    /// Samples of sound to one of the file.
    step: f64,
    /// How far into the current sample of the file the sound has got.
    at: f64,
    sum: f64,
    count: u32,
    written: u64,
}

impl<W: Write + Seek> Writer<W> {
    /// Starts a file for sound at `rate` samples a second.
    pub fn new(mut out: W, rate: u32) -> Result<Self, String> {
        if !(4_000..=384_000).contains(&rate) {
            return Err(format!("the microphone's rate ({rate} Hz) is not one Warkah records at"));
        }
        // The header's sizes are filled in at the end.
        out.write_all(&crate::wav::encode(&[])).map_err(|e| e.to_string())?;
        Ok(Writer { out, step: f64::from(rate) / RATE as f64, at: 0.0, sum: 0.0, count: 0, written: 0 })
    }

    /// Takes in `sound` (one channel, -1 to 1).
    pub fn push(&mut self, sound: &[f32]) -> Result<(), String> {
        let mut bytes = Vec::with_capacity(sound.len() / 2);
        for s in sound {
            self.sum += f64::from(if s.is_finite() { s.clamp(-1.0, 1.0) } else { 0.0 });
            self.count += 1;
            self.at += 1.0;
            if self.at >= self.step {
                self.at -= self.step;
                let v = (self.sum / f64::from(self.count.max(1)) * 32767.0) as i16;
                bytes.extend_from_slice(&v.to_le_bytes());
                (self.sum, self.count) = (0.0, 0);
            }
        }
        self.written += (bytes.len() / 2) as u64;
        self.out.write_all(&bytes).map_err(|e| e.to_string())
    }

    /// Samples in the file so far.
    pub fn written(&self) -> u64 {
        self.written
    }

    /// Makes the header say how long the file is. A WAV file holds four gigabytes at most:
    /// more than a day at this rate.
    pub fn finish(mut self) -> Result<W, String> {
        let data = u32::try_from(self.written.saturating_mul(2)).unwrap_or(u32::MAX - 36);
        let io = |e: std::io::Error| e.to_string();
        self.out.seek(SeekFrom::Start(4)).map_err(io)?;
        self.out.write_all(&(36 + data).to_le_bytes()).map_err(io)?;
        self.out.seek(SeekFrom::Start(40)).map_err(io)?;
        self.out.write_all(&data.to_le_bytes()).map_err(io)?;
        self.out.flush().map_err(io)?;
        Ok(self.out)
    }
}

/// What the recording's thread and its owner share.
#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    paused: AtomicBool,
    written: AtomicU64,
}

/// A recording from the system's microphone, written by a thread of its own.
pub struct Recording {
    shared: Arc<Shared>,
    thread: std::thread::JoinHandle<Result<(), String>>,
}

impl Capture for Recording {
    fn pause(&mut self, paused: bool) {
        self.shared.paused.store(paused, Ordering::Relaxed);
    }

    fn seconds(&self) -> f32 {
        self.shared.written.load(Ordering::Relaxed) as f32 / RATE as f32
    }

    fn finish(self: Box<Self>) -> Result<(), String> {
        self.shared.stop.store(true, Ordering::Relaxed);
        self.thread.join().map_err(|_| "the recording ended badly".to_string())?
    }
}

/// Starts recording from the default microphone into the file at `path`.
#[cfg(windows)]
pub fn open(path: &Path) -> Result<Box<dyn Capture>, String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use std::sync::mpsc::{RecvTimeoutError, channel};
    use std::time::Duration;

    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("couldn't create {} ({e})", dir.display()))?;
    }
    let path = path.to_path_buf();
    let shared = Arc::new(Shared::default());
    let theirs = shared.clone();
    let (ready_tx, ready_rx) = channel::<Result<(), String>>();
    // The stream stays on the thread that made it: it is not one to hand between threads.
    let thread = std::thread::spawn(move || -> Result<(), String> {
        let begun = (|| {
            let device = cpal::default_host().default_input_device().ok_or("no microphone was found on this computer")?;
            let config = device.default_input_config().map_err(|e| format!("the microphone could not be asked what it gives ({e})"))?;
            let channels = usize::from(config.channels()).max(1);
            let rate = config.sample_rate();
            let file = std::fs::File::create(&path).map_err(|e| format!("couldn't write {} ({e})", path.display()))?;
            let writer = Writer::new(std::io::BufWriter::new(file), rate)?;
            let (tx, rx) = channel::<Vec<f32>>();
            let paused = theirs.clone();
            // One channel from however many the microphone gives: their average.
            let mono = move |frames: &mut dyn Iterator<Item = f32>| {
                if paused.paused.load(Ordering::Relaxed) {
                    return;
                }
                let mut out = Vec::new();
                let (mut sum, mut n) = (0.0f32, 0usize);
                for s in frames {
                    sum += s;
                    n += 1;
                    if n == channels {
                        out.push(sum / channels as f32);
                        (sum, n) = (0.0, 0);
                    }
                }
                let _ = tx.send(out);
            };
            let failed = |e| log::warn!("the microphone: {e}");
            let format = config.sample_format();
            let config: cpal::StreamConfig = config.into();
            let stream = match format {
                cpal::SampleFormat::F32 => device.build_input_stream(config, move |d: &[f32], _: &_| mono(&mut d.iter().copied()), failed, None),
                cpal::SampleFormat::I16 => {
                    device.build_input_stream(config, move |d: &[i16], _: &_| mono(&mut d.iter().map(|s| f32::from(*s) / 32768.0)), failed, None)
                }
                cpal::SampleFormat::U16 => device.build_input_stream(
                    config,
                    move |d: &[u16], _: &_| mono(&mut d.iter().map(|s| (f32::from(*s) - 32768.0) / 32768.0)),
                    failed,
                    None,
                ),
                other => return Err(format!("the microphone gives sound in a form Warkah does not record ({other:?})")),
            }
            .map_err(|e| format!("the microphone could not be opened ({e})"))?;
            stream.play().map_err(|e| format!("the microphone could not be started ({e})"))?;
            Ok((stream, writer, rx))
        })();
        let (stream, mut writer, rx) = match begun {
            Ok(parts) => {
                let _ = ready_tx.send(Ok(()));
                parts
            }
            Err(e) => {
                let _ = ready_tx.send(Err(e));
                return Ok(());
            }
        };
        let mut wrote = Ok(());
        while !theirs.stop.load(Ordering::Relaxed) && wrote.is_ok() {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(sound) => {
                    wrote = writer.push(&sound);
                    theirs.written.store(writer.written(), Ordering::Relaxed);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        drop(stream);
        // What was written stands, also when writing stopped short (a full disk).
        let whole = writer.finish().map(|_| ());
        wrote.and(whole)
    });
    match ready_rx.recv() {
        Ok(Ok(())) => Ok(Box::new(Recording { shared, thread })),
        Ok(Err(e)) => Err(e),
        Err(_) => Err("the microphone could not be started".into()),
    }
}

/// Recording is on Windows only for now.
#[cfg(not(windows))]
pub fn open(_path: &Path) -> Result<Box<dyn Capture>, String> {
    // The types a recording is made of are used on Windows only.
    let _ = |shared: Arc<Shared>, thread| Recording { shared, thread };
    Err("Recording from the microphone is not available on this system yet.".into())
}
