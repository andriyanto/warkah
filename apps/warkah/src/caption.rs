//! The caption Windows draws above a window takes the header colour of the theme in use, as the
//! dialogs' title bars do: a built-in theme's, a theme of the user's own, or the Theme
//! Editor's draft while it is edited. The built-in dark theme keeps the system's own caption.
//! Windows 11 only; Windows 10 has no such setting and ignores the call.
//!
//! Every window is recoloured, not only the first: eframe hands out the first window each
//! frame, and the others through [`eframe::ViewportHooks::window_frame`].

use std::sync::Mutex;

use eframe::egui;
use warkah_ui_egui::theme::Tokens;
use winit::platform::windows::{Color, WindowExtWindows as _};

/// A caption's background and text; `None` is the system's own.
type Colors = Option<(egui::Color32, egui::Color32)>;

struct State {
    /// What the theme in use asks for; unset before the first frame.
    wanted: Option<Colors>,
    /// What each window's caption was last given.
    painted: Vec<(egui::ViewportId, Colors)>,
}

static STATE: Mutex<State> = Mutex::new(State { wanted: None, painted: Vec::new() });

/// Whether `viewport`'s caption has to be coloured, and with what: when the theme's colours are
/// known and are not what the window was last given. Notes them as given.
fn due(viewport: egui::ViewportId, wanted: Option<Colors>) -> Option<Colors> {
    let mut state = STATE.lock().ok()?;
    if let Some(wanted) = wanted {
        state.wanted = Some(wanted);
    }
    let wanted = state.wanted?;
    match state.painted.iter_mut().find(|(id, _)| *id == viewport) {
        Some((_, given)) if *given == wanted => None,
        Some((_, given)) => {
            *given = wanted;
            Some(wanted)
        }
        None => {
            state.painted.push((viewport, wanted));
            Some(wanted)
        }
    }
}

/// Recolours the first window's caption when the theme's header changed, and notes the colours
/// for the other windows.
pub fn follow_theme(ctx: &egui::Context, frame: &eframe::Frame) {
    let wanted = Tokens::get(ctx).caption_colors();
    let Some(window) = frame.winit_window() else { return };
    if let Some(colors) = due(egui::ViewportId::ROOT, Some(wanted)) {
        paint(window, colors);
    }
}

/// Colours the caption of every other window: when it is made, and again when the theme's
/// header changed while it is open.
pub struct NewWindows;

impl eframe::ViewportHooks for NewWindows {
    fn window_created(&self, viewport: egui::ViewportId, window: &winit::window::Window) {
        if viewport == egui::ViewportId::ROOT {
            return;
        }
        // A window made anew has the system's caption, whatever one of its id had before.
        if let Ok(mut state) = STATE.lock() {
            state.painted.retain(|(id, _)| *id != viewport);
        }
        if let Some(colors) = due(viewport, None) {
            paint(window, colors);
        }
    }

    fn window_frame(&self, viewport: egui::ViewportId, window: &winit::window::Window) {
        if let Some(colors) = due(viewport, None) {
            paint(window, colors);
        }
    }

    fn window_destroyed(&self, viewport: egui::ViewportId) {
        if let Ok(mut state) = STATE.lock() {
            state.painted.retain(|(id, _)| *id != viewport);
        }
    }
}

fn paint(window: &winit::window::Window, colors: Colors) {
    let (background, text) = match colors {
        Some((background, text)) => (color(background), color(text)),
        None => (Color::SYSTEM_DEFAULT, Color::SYSTEM_DEFAULT),
    };
    window.set_title_background_color(Some(background));
    window.set_title_text_color(text);
}

fn color(c: egui::Color32) -> Color {
    Color::from_rgb(c.r(), c.g(), c.b())
}
