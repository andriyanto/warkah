//! Headless UI screenshots: renders the whole Warkah window offscreen (wgpu), so it works
//! with a locked screen or a hidden window.
//!
//! `cargo run -p warkah-ui-egui --example ui_shot -- script.jsonl`
//!
//! The script is JSON lines: control-channel requests (`{"method": …, "params": …}`, see
//! `docs/control-protocol.md`), `{"shot": "/abs/out.png"}` to save the window as PNG, or
//! `{"steps": n}` to run extra frames, or `{"wait": ms}` to keep running frames for a while (for
//! background work such as a Zotero session). The window is 1440×900 pt at 2× and opens the sample
//! document unless the first line is `{"empty": true}`; `{"empty": true, "startScreen": true}`
//! starts the way the desktop app does with nothing to open (File › Home, #766). A line
//! `{"width": w}`, `{"height": h}` or `{"ppp": s}` sets the window size in points or its pixels
//! per point (e.g. 1.45 for a 145 % desktop, to see text as it is drawn there).
//! `{"systemFont": true}` draws the interface in the system font, as the desktop app does when
//! File › Options › General › Interface font is System (otherwise the bundled Inter, so shots look
//! the same on every machine). `{"subpixel": "rgb"}` (or `"bgr"`) draws page text with
//! ClearType's subpixel edges, as the desktop app does on Windows when ClearType is on, on the
//! pages and, where the graphics device can blend each colour on its own, in the interface.
//! `{"demoPacks": true}` lists a few sample Language packs (installs only record themselves), and
//! (with `{"network": true}` on a line, downloading is already on) `{"demoPacks": "store"}` uses a real font store, as the desktop app does, in a new temporary
//! folder rather than the person's, or in `"storeDir"` given on the same line (with
//! `CRAFT_LANGUAGE_PACK_INDEX` for a local pack index).

use warkah_engine::Session;
use warkah_ui_egui::{ControlRequest, Services, WordApp};

static READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn main() {
    let path = std::env::args().nth(1).expect("usage: ui_shot script.jsonl");
    let script = std::fs::read_to_string(&path).expect("read script");
    let (tx, rx) = std::sync::mpsc::channel::<ControlRequest>();
    let lines: Vec<serde_json::Value> =
        script.lines().filter(|l| !l.trim().is_empty()).map(|l| serde_json::from_str(l).expect("json line")).collect();
    let doc =
        if lines.first().is_some_and(|l| l.get("empty").is_some()) { warkah_doc::Document::new() } else { warkah_engine::sample::sample_document() };
    match lines.iter().find_map(|l| l.get("demoPacks")) {
        Some(serde_json::Value::String(s)) if s == "store" => {
            // `"storeDir"` on the same line names the folder (to show packs put there beforehand).
            let dir = lines
                .iter()
                .find_map(|l| l.get("storeDir").and_then(|v| v.as_str()))
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| std::env::temp_dir().join(format!("ui_shot-font-store-{}", std::process::id())));
            warkah_engine::packs::use_font_store_in(dir, true);
        }
        Some(_) => {
            // `"network": true` on a line has downloading already on (to show what follows a click on Add a language…).
            let backend = warkah_engine::packs::FixedBackend::sample();
            if lines.iter().any(|l| l.get("network") == Some(&serde_json::Value::Bool(true))) {
                backend.network.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            warkah_engine::packs::set_backend(Some(std::sync::Arc::new(backend)));
        }
        None => {}
    }
    if lines.iter().any(|l| l.get("systemFont") == Some(&serde_json::Value::Bool(true))) {
        warkah_ui_egui::theme::allow_system_ui_font();
    }
    let subpixel = match lines.iter().find_map(|l| l.get("subpixel").and_then(|v| v.as_str())) {
        Some("rgb") => Some((warkah_ui_egui::canvas::SubpixelOrder::Rgb, egui::epaint::text::LcdOrder::Rgb)),
        Some("bgr") => Some((warkah_ui_egui::canvas::SubpixelOrder::Bgr, egui::epaint::text::LcdOrder::Bgr)),
        _ => None,
    };
    if let Some((page, interface)) = subpixel {
        warkah_ui_egui::canvas::set_subpixel_text(Some(page));
        egui_wgpu::want_lcd_text(Some(interface));
    }
    // UI_SHOT_COVERS: the cover folders for Insert › Cover Page (a path list: installed, then own).
    let cover_dirs = std::env::var_os("UI_SHOT_COVERS").map(|v| std::env::split_paths(&v).collect()).unwrap_or_default();
    // UI_SHOT_AGENT_DIR: the AI Agent's folder (where attached files are copied).
    let agent_dir = std::env::var_os("UI_SHOT_AGENT_DIR").map(std::path::PathBuf::from);
    // `{"demoMinutes": "missing"}` (or `"ready"`, `"installing"`): a stand-in engine for Notulen
    // Offline, so its dialog can be seen without the real engine. It hears a few set sentences.
    let minutes = lines.iter().find_map(|l| l.get("demoMinutes").and_then(|v| v.as_str())).map(demo_minutes::shared);
    let mut app = WordApp::new(Session::new(doc), Services { cover_dirs, agent_dir, minutes, ..Default::default() }).with_control(rx);
    // The window as on macOS; `UI_SHOT_CAPTION=1` draws it as under a system caption (Windows, Linux).
    app.integrated_titlebar = std::env::var_os("UI_SHOT_CAPTION").is_none();
    if lines.first().is_some_and(|l| l.get("startScreen").is_some()) {
        app.start_screen();
    }
    let w = lines.iter().find_map(|l| l.get("width").and_then(|v| v.as_f64())).unwrap_or(1440.0) as f32;
    let h = lines.iter().find_map(|l| l.get("height").and_then(|v| v.as_f64())).unwrap_or(900.0) as f32;
    let ppp = lines.iter().find_map(|l| l.get("ppp").and_then(|v| v.as_f64())).map(|p| p.clamp(0.5, 4.0)).unwrap_or(2.0) as f32;
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(w, h))
        .with_pixels_per_point(ppp)
        .with_max_steps(1_000_000)
        .wgpu_setup(wgpu_setup(subpixel.is_some()))
        .build_ui_state(
            |ui, app: &mut WordApp| {
                if !READY.load(std::sync::atomic::Ordering::Relaxed) {
                    return;
                }
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            app,
        );
    harness.input_mut().max_texture_side = Some(8192);
    READY.store(true, std::sync::atomic::Ordering::Relaxed);
    step_n(&mut harness, 6);
    for l in lines {
        if let Some(p) = l.get("shot").and_then(|v| v.as_str()) {
            step_n(&mut harness, 4);
            match harness.render() {
                Ok(img) => {
                    img.save(p).expect("save png");
                    println!("{p}");
                }
                Err(e) => eprintln!("render failed: {e}"),
            }
        } else if let Some(n) = l.get("steps").and_then(|v| v.as_u64()) {
            step_n(&mut harness, n as usize);
        } else if let Some(ms) = l.get("wait").and_then(|v| v.as_u64()) {
            let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
            while std::time::Instant::now() < end {
                step(&mut harness);
                std::thread::sleep(std::time::Duration::from_millis(16));
            }
        } else if let Some(m) = l.get("method").and_then(|v| v.as_str()) {
            let (req, reply) = ControlRequest::new(m, l.get("params").cloned().unwrap_or_default());
            tx.send(req).expect("send");
            for _ in 0..60 {
                step(&mut harness);
                if let Ok(r) = reply.try_recv() {
                    let s = r.to_string();
                    // `UI_SHOT_FULL=1` prints whole replies (e.g. `document.inspect` for scripted checks).
                    let cut = if std::env::var_os("UI_SHOT_FULL").is_some() { s.len() } else { s.len().min(300) };
                    println!("{m}: {}", s.get(..cut).unwrap_or(&s));
                    break;
                }
            }
            step_n(&mut harness, 2);
        }
    }
}

/// Applies the harness's pending raw input and advances one UI frame.
fn step(harness: &mut egui_kittest::Harness<'_, WordApp>) {
    let mut raw = std::mem::take(harness.input_mut());
    let ctx = harness.ctx.clone();
    harness.state_mut().raw_input_hook(&ctx, &mut raw);
    *harness.input_mut() = raw;
    harness.step();
}

fn step_n(harness: &mut egui_kittest::Harness<'_, WordApp>, n: usize) {
    for _ in 0..n {
        step(harness);
    }
}

/// kittest's graphics device, asking for dual-source blending (where the adapter has it) when the
/// interface's text is drawn with ClearType's subpixel edges, as the desktop app does on Windows.
fn wgpu_setup(cleartype: bool) -> egui_wgpu::WgpuSetup {
    let mut setup = egui_kittest::wgpu::default_wgpu_setup();
    if cleartype && let egui_wgpu::WgpuSetup::CreateNew(create) = &mut setup {
        let before = std::sync::Arc::clone(&create.device_descriptor);
        create.device_descriptor = std::sync::Arc::new(move |adapter| {
            let mut descriptor = before(adapter);
            descriptor.required_features |= adapter.features() & egui_wgpu::wgpu::Features::DUAL_SOURCE_BLENDING;
            descriptor
        });
    }
    setup
}

/// A stand-in for the engine of Notulen Offline (`{"demoMinutes": …}`).
mod demo_minutes {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use warkah_minutes::{Engine, Facts, Session, State, Step};
    use warkah_ui_egui::agent::offline::Shared;

    struct Demo {
        installed: AtomicBool,
        /// Installing stays half way, to be looked at.
        stalls: bool,
        heard: AtomicUsize,
    }

    const SAID: [&str; 4] = [
        "Assalamualaikum, selamat siang. Kita mulai ya. Agenda kita satu saja, persiapan kunjungan monitoring ke lokasi pekerjaan.",
        "Rencana kita tiga lokasi, drainase Jalan Melati, jembatan Sungai Lubuk, sama gedung posyandu Kampung Baru.",
        "Jembatan kita tunda. Jadi dua lokasi ya. Waktunya Rabu tanggal 10 Februari, berangkat jam 07.30.",
        "Yang ikut 9 orang, dua mobil dinas. Total anggaran satu juta lima puluh ribu rupiah.",
    ];

    struct DemoSession(Arc<Demo>);

    impl Session for DemoSession {
        fn hear(&mut self, _samples: &[f32], _language: &str) -> Result<String, String> {
            let n = self.0.heard.fetch_add(1, Ordering::Relaxed);
            // `UI_SHOT_MINUTES_PIECE_MS`: how long a piece takes, to catch the work under way.
            let ms = std::env::var("UI_SHOT_MINUTES_PIECE_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
            std::thread::sleep(std::time::Duration::from_millis(ms));
            Ok(SAID[n % SAID.len()].to_string())
        }

        fn write(&mut self, _prompt: &str, _max: u32, _cancel: &AtomicBool) -> Result<String, String> {
            Ok("Pokok bahasan:\n- Persiapan kunjungan monitoring ke dua lokasi\nKeputusan:\n- Jembatan ditunda\nTindak lanjut:\n- Pak Aldi - memesan dua mobil dinas - Selasa\nAngka penting:\n- 1.050.000 rupiah total anggaran".into())
        }
    }

    struct DemoEngine(Arc<Demo>);

    impl Engine for DemoEngine {
        fn state(&self) -> State {
            let on = self.0.installed.load(Ordering::Relaxed);
            State { available: true, engine: on, model: on, current: on, used: if on { 6_100_000_000 } else { 0 } }
        }

        fn facts(&self) -> Facts {
            Facts { engine_size: 1_812_044_673, model_size: 4_800_000_000, free_disk: Some(52_000_000_000), memory: Some(16_000_000_000) }
        }

        fn install(&self, cancel: &AtomicBool, tell: &mut dyn FnMut(Step)) -> Result<(), String> {
            tell(Step::Model { done: 2_100_000_000, total: 4_800_000_000 });
            while self.0.stalls && !cancel.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            if cancel.load(Ordering::Relaxed) {
                return Err(warkah_minutes::STOPPED.into());
            }
            self.0.installed.store(true, Ordering::Relaxed);
            Ok(())
        }

        fn remove(&self) -> Result<(), String> {
            self.0.installed.store(false, Ordering::Relaxed);
            Ok(())
        }

        fn open(&self) -> Result<Box<dyn Session>, String> {
            Ok(Box::new(DemoSession(self.0.clone())))
        }
    }

    pub fn shared(how: &str) -> Arc<Shared> {
        let demo = Arc::new(Demo { installed: AtomicBool::new(how == "ready"), stalls: how == "installing", heard: AtomicUsize::new(0) });
        Shared::new(Arc::new(DemoEngine(demo)))
    }
}
