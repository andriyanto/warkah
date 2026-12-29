//! The engine and the model this release of Warkah was tested with. Nothing newer is fetched
//! on its own: a later Warkah brings a later list, and the user presses Update.

/// The engine's own release file for this kind of computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnginePin {
    pub version: &'static str,
    pub url: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

/// Ollama 0.40.26, the version the trials of December 2026 ran on. The checksums are the ones
/// its release publishes (`sha256sum.txt`).
pub const ENGINE_VERSION: &str = "0.40.26";

/// The engine for this computer; `None` where Warkah does not install one yet.
pub fn engine() -> Option<EnginePin> {
    if cfg!(all(windows, target_arch = "x86_64")) {
        Some(EnginePin {
            version: ENGINE_VERSION,
            url: "https://github.com/ollama/ollama/releases/download/v0.40.26/ollama-windows-amd64.zip",
            size: 1_812_044_673,
            sha256: "29af00634c3e9122d0c48bc4973b96b5a1fd62ce359b0a25043c36c522bfc891",
        })
    } else if cfg!(all(windows, target_arch = "aarch64")) {
        Some(EnginePin {
            version: ENGINE_VERSION,
            url: "https://github.com/ollama/ollama/releases/download/v0.40.26/ollama-windows-arm64.zip",
            size: 467_698_014,
            sha256: "fe1fd4d173883f2f4cc2dee2b33df05412afdc7ca4635690a3048aaa67687984",
        })
    } else {
        None
    }
}

/// The speech and writing model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelPin {
    /// Its name in the engine's library.
    pub name: &'static str,
    /// What people call it.
    pub label: &'static str,
    /// The first twelve digits of its fingerprint, as `ollama list` shows it.
    pub id: &'static str,
    /// About how much is fetched, in bytes.
    pub size: u64,
}

/// SEA-LION v4.5 E2B (AI Singapore, MIT; built on Google's Gemma 4 E2B, Apache-2.0), the
/// version tried on the owner's recordings.
pub const MODEL: ModelPin =
    ModelPin { name: "aisingapore/Gemma-SEA-LION-v4.5-E2B-IT:q6_k", label: "SEA-LION v4.5 E2B", id: "06b5901fcd2e", size: 4_800_000_000 };

/// The settings the trials ran with.
pub const CONTEXT: u32 = 8192;
