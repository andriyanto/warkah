//! Minutes of a meeting made on the user's own computer.
//!
//! A speech model writes out what is said and drafts the notes; a local engine (Ollama) runs
//! it. Warkah fetches that engine into its own folder, checks it against the fingerprints this
//! release was tested with ([`pins`]), starts it when there is work and stops it when there is
//! none. Nothing is sent anywhere: the engine listens on this computer only. What the model
//! drafts for each stretch of a recording is put together by fixed rules ([`notes`]), since a
//! model asked to merge its own summaries dropped what mattered in the trials.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::sync::atomic::AtomicBool;

pub mod client;
pub mod engine;
pub mod mic;
pub mod notes;
pub mod pins;
pub mod system;
pub mod wav;

pub use client::STOPPED;
pub use engine::{Fetch, Local};

/// What is on the computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct State {
    /// Whether the engine can be installed on this kind of computer at all.
    pub available: bool,
    pub engine: bool,
    pub model: bool,
    /// The model is the version this Warkah was tested with.
    pub current: bool,
    /// Bytes the engine, the model and unfinished downloads take.
    pub used: u64,
}

impl State {
    /// Ready to work.
    pub fn ready(&self) -> bool {
        self.engine && self.model && self.current
    }
}

/// What installing takes and what the computer has; `None`: cannot be told here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Facts {
    pub engine_size: u64,
    pub model_size: u64,
    pub free_disk: Option<u64>,
    pub memory: Option<u64>,
}

/// How far installing is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Engine { done: u64, total: u64 },
    Unpack,
    Model { done: u64, total: u64 },
    Verify,
}

/// The engine, as the program sees it. [`Local`] is the real one.
pub trait Engine: Send + Sync {
    fn state(&self) -> State;
    fn facts(&self) -> Facts;
    /// Fetches what is missing or out of date, and checks it. `Err(STOPPED)` when given up;
    /// what was fetched so far is kept for the next try.
    fn install(&self, cancel: &AtomicBool, tell: &mut dyn FnMut(Step)) -> Result<(), String>;
    /// Takes the engine, its model and unfinished downloads off the computer.
    fn remove(&self) -> Result<(), String>;
    /// Starts the engine (or joins it when it runs). It stops when the last session goes.
    fn open(&self) -> Result<Box<dyn Session>, String>;
}

/// The engine at work.
pub trait Session: Send {
    /// What is said in `samples` (16 kHz, one channel, half a minute at most).
    fn hear(&mut self, samples: &[f32], language: &str) -> Result<String, String>;
    /// What the model writes for `prompt`, `max` tokens at most.
    fn write(&mut self, prompt: &str, max: u32, cancel: &AtomicBool) -> Result<String, String>;
}

#[cfg(test)]
mod tests;
