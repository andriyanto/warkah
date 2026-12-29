//! The Notulen Offline dialog, laid out as its approved design (Dialog Notulen Offline Warkah):
//! the side menu in the Font dialog's green, a page beside it, and a foot that says nothing
//! leaves the computer. Before the engine is on the computer it shows installing instead:
//! what it takes, how far it is, and that it is done.
//!
//! The dialog draws and asks; the recording, its transcript and the work are the window's
//! (`agent::offline`), so closing the dialog stops nothing.

use egui::{Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};
use serde_json::json;
use warkah_minutes::Step;
use warkah_minutes::notes::Kind;
use warkah_transcribe::clean;

use super::Dialog;
use super::font_dialog::{Look, bottom_bar, form_style, label, section};
use crate::WordApp;
use crate::agent::offline::{self, Doing, PAGES, PartState, Shared};
use crate::theme::{regular, semibold};

/// The design's 860 by 560 points under the title bar, smaller in a small window.
fn body_size(ctx: &egui::Context) -> Vec2 {
    let screen = ctx.content_rect().size();
    vec2((screen.x - 48.0).clamp(620.0, 860.0), (screen.y - 100.0).clamp(380.0, 560.0))
}

fn gigabytes(bytes: u64) -> String {
    let tenths = (bytes as f64 / 1e8).round() as u64;
    crate::i18n::fmt(tl!("{size} GB"), &[("size", &format!("{},{}", tenths / 10, tenths % 10))])
}

/// The model, by the name people call it.
fn model_name() -> String {
    crate::i18n::fmt(tl!("Model {name}"), &[("name", warkah_minutes::pins::MODEL.label)])
}

fn megabytes(bytes: u64) -> String {
    crate::i18n::fmt(tl!("{size} MB"), &[("size", &bytes.div_ceil(1 << 20).to_string())])
}

/// A button as designed: 30 points tall, filled with the accent when `primary`.
fn button(ui: &mut Ui, k: &Look, text: &str, primary: bool, enabled: bool) -> bool {
    let rich = egui::RichText::new(text).font(if primary { semibold(13.0) } else { regular(13.0) });
    let b = if primary {
        egui::Button::new(rich.color(egui::Color32::WHITE)).fill(k.accent)
    } else {
        egui::Button::new(rich.color(k.text)).fill(k.field).stroke(Stroke::new(1.0, k.field_border))
    };
    ui.add_enabled(enabled, b.min_size(vec2(80.0, 30.0)).corner_radius(4.0)).clicked()
}

/// A bar `fraction` full.
fn bar(ui: &mut Ui, k: &Look, fraction: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
    ui.painter().rect_filled(r, 3.0, k.bar);
    let filled = Rect::from_min_size(r.min, vec2(r.width() * fraction.clamp(0.0, 1.0), r.height()));
    ui.painter().rect_filled(filled, 3.0, k.accent);
}

fn dim(ui: &mut Ui, k: &Look, text: &str) {
    ui.add(egui::Label::new(egui::RichText::new(text).font(regular(12.0)).color(k.dim)).wrap());
}

/// A row of a list of facts: what, and how it stands.
fn fact(ui: &mut Ui, k: &Look, what: &str, how: &str) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(what).font(regular(13.0)).color(k.text));
        ui.with_layout(crate::rtl::far_side(ui, egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(how).font(regular(13.0)).color(k.dim));
        });
    });
}

/// The dialog's body. Returns true to close.
pub(super) fn minutes_dialog(app: &mut WordApp, ui: &mut Ui, d: &mut Dialog) -> bool {
    let Dialog::Minutes { page, setup } = d else { return false };
    let k = Look::of(ui);
    let Some(shared) = offline::shared(app) else {
        ui.label(tl!("Notulen Offline is not available on this computer."));
        return super::chrome::close_button(ui);
    };
    // What a button of the dialog changes in it is changed here, on the dialog being drawn:
    // while it is drawn it is not in `app.dialog`, so a command cannot reach it there.
    if *setup {
        return setup_body(app, ui, &shared, &k, setup);
    }
    let size = body_size(ui.ctx());
    let (bar_h, nav_w) = (48.0, 176.0);
    let content_h = size.y - bar_h;
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    let mut go = None;
    crate::rtl::horizontal_top(ui, |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        go = side_menu(ui, page, vec2(nav_w, content_h), &k);
        // Not to another page while a recording is under way on this one.
        if app.agent.recorder.running() {
            go = None;
        }
        let page_w = size.x - nav_w;
        ui.allocate_ui_with_layout(vec2(page_w, content_h), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(page_w);
            ui.set_height(content_h);
            egui::Frame::new().inner_margin(egui::Margin { left: 20, right: 20, top: 16, bottom: 12 }).show(ui, |ui| {
                ui.set_width(page_w - 40.0);
                form_style(ui, &k);
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                match page.clone().as_str() {
                    // A finished recording goes straight into Upload Audio.
                    "record" => {
                        if record_page(app, ui, &k) {
                            go = Some("upload");
                        }
                    }
                    "glossary" => glossary_page(app, ui, &k),
                    "engine" => *setup |= engine_page(app, ui, &shared, &k),
                    _ => upload_page(app, ui, &k),
                }
            });
        });
    });
    if let Some(to) = go {
        *page = to.to_string();
    }
    // The foot: nothing leaves the computer, and Close.
    let foot = bottom_bar(ui, vec2(size.x, bar_h), &k);
    let mut close = false;
    ui.scope_builder(egui::UiBuilder::new().max_rect(foot).layout(crate::rtl::row_layout(ui, egui::Align::Center)), |ui| {
        form_style(ui, &k);
        let rest = (ui.available_width() - 92.0).max(60.0);
        ui.allocate_ui_with_layout(vec2(rest, 30.0), crate::rtl::row_layout(ui, egui::Align::Center), |ui| {
            ui.set_min_width(rest);
            dim(ui, &k, tl!("Processed on this device. Audio and transcripts are not sent to the internet."));
        });
        close = button(ui, &k, tl!("Close"), false, true) || ui.input(|i| i.key_pressed(egui::Key::Escape));
    });
    // A command of the dialog's may have closed it (Create Summary, Create Minutes).
    close
}

/// The side menu: the pages, with Settings above the last two. The page clicked, if any.
fn side_menu(ui: &mut Ui, page: &str, size: Vec2, k: &Look) -> Option<&'static str> {
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter_at(r);
    p.rect_filled(r, 0.0, k.nav);
    let mut picked = None;
    let mut y = r.min.y + 12.0;
    for (i, (id, name)) in PAGES.into_iter().enumerate() {
        if i == 2 {
            y += 10.0;
            p.text(pos2(r.min.x + 20.0, y), egui::Align2::LEFT_TOP, tl!("Settings").to_uppercase(), semibold(11.0), egui::Color32::WHITE);
            y += 20.0;
        }
        let row = Rect::from_min_size(pos2(r.min.x + 8.0, y), vec2(r.width() - 16.0, 34.0));
        // The design's items carry no icon: the label starts where an icon would.
        let row_text = Rect::from_min_size(pos2(row.min.x - 28.0, row.min.y), row.size() + vec2(28.0, 0.0));
        let on = page == id;
        let resp = ui.interact(row, ui.scope_id().with(("minutes_nav", id)), Sense::click());
        if on {
            p.rect_filled(row, 6.0, k.nav_on);
        } else if resp.hovered() {
            p.rect_filled(row, 6.0, egui::Color32::from_white_alpha(26));
        }
        let font = if on { semibold(13.0) } else { regular(13.0) };
        p.text(pos2(row_text.min.x + 40.0, row.center().y), egui::Align2::LEFT_CENTER, tl!(name), font, egui::Color32::WHITE);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, tl!(name)));
        if resp.clicked() {
            picked = Some(id);
        }
        y += 36.0;
    }
    picked
}

/// A card: a light box with a border, as the design's file row.
fn card<R>(ui: &mut Ui, k: &Look, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(k.preview_bg)
        .stroke(Stroke::new(1.0, k.rule))
        .corner_radius(6.0)
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// The transcript with its figures marked, as the text box lays it out.
fn marked(text: &str, k: &Look, highlight: egui::Color32, wrap: f32) -> egui::text::LayoutJob {
    let font = regular(13.0);
    let plain = egui::TextFormat { font_id: font.clone(), color: k.text, ..Default::default() };
    let time = egui::TextFormat { font_id: semibold(13.0), color: k.head, ..Default::default() };
    let figure = egui::TextFormat { font_id: font, color: k.text, background: highlight, ..Default::default() };
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = wrap;
    for line in text.split_inclusive('\n') {
        // The time in front of a line is not a figure of the meeting's.
        let head = if line.starts_with('[') { line.find(']').map_or(0, |i| i + 1) } else { 0 };
        job.append(line.get(..head).unwrap_or_default(), 0.0, time.clone());
        let rest = line.get(head..).unwrap_or_default();
        let mut at = 0;
        for range in clean::numbers(rest) {
            if range.start < at {
                continue;
            }
            job.append(rest.get(at..range.start).unwrap_or_default(), 0.0, plain.clone());
            job.append(rest.get(range.clone()).unwrap_or_default(), 0.0, figure.clone());
            at = range.end;
        }
        job.append(rest.get(at..).unwrap_or_default(), 0.0, plain.clone());
    }
    job
}

fn upload_page(app: &mut WordApp, ui: &mut Ui, k: &Look) {
    let o = &app.agent.offline;
    let (doing, heard) = (o.doing(), o.heard());
    let hearing = doing.is_some_and(|d| !matches!(d, Doing::Writing { .. }));
    let Some(file) = o.file().map(std::path::Path::to_path_buf) else {
        card(ui, k, |ui| {
            ui.label(egui::RichText::new(tl!("No recording chosen")).font(semibold(13.0)).color(k.text));
            dim(ui, k, tl!("Choose a WAV or MP3 recording (M4A, FLAC and OGG are read too). Other formats are turned into WAV on their own."));
            ui.add_space(4.0);
            if button(ui, k, tl!("Choose Audio…"), true, true) {
                let _ = app.run("ui.agentMinutesFile", json!({}));
            }
        });
        if let Some(e) = app.agent.offline.error().map(str::to_string) {
            ui.label(egui::RichText::new(e).color(ui.visuals().error_fg_color));
        }
        return;
    };
    // The recording, and Change or Cancel.
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut facts: Vec<String> = Vec::new();
    if let Some(s) = o.seconds() {
        facts.push(offline::length(s));
    }
    facts.push(megabytes(o.bytes()));
    if !file.extension().is_some_and(|e| e.eq_ignore_ascii_case("wav")) {
        facts.push(tl!("turned into WAV on its own").to_string());
    }
    card(ui, k, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 140.0).max(120.0));
                ui.add(egui::Label::new(egui::RichText::new(&name).font(semibold(13.0)).color(k.text)).truncate());
                dim(ui, k, &facts.join(" · "));
            });
            ui.with_layout(crate::rtl::far_side(ui, egui::Align::Center), |ui| {
                if doing.is_some() {
                    if button(ui, k, tl!("Cancel"), false, true) {
                        let _ = app.run("ui.agentMinutesStop", json!({}));
                    }
                } else if button(ui, k, tl!("Change File…"), false, true) {
                    let _ = app.run("ui.agentMinutesFile", json!({}));
                }
            });
        });
    });
    // Who chaired, what kind of event, which language.
    ui.horizontal(|ui| {
        let w = ui.available_width();
        ui.vertical(|ui| {
            ui.set_width((w - 180.0 - 150.0 - 16.0).max(120.0));
            label(ui, tl!("Chaired by"));
            let mut leader = app.agent.offline.leader.clone();
            if ui.add(egui::TextEdit::singleline(&mut leader).desired_width(f32::INFINITY)).changed() {
                let _ = app.run("ui.agentMinutesLeader", json!({"text": leader}));
            }
        });
        ui.vertical(|ui| {
            ui.set_width(180.0);
            label(ui, tl!("Kind of event"));
            let kind = app.agent.offline.kind;
            let shown = if kind == Kind::Meeting { tl!("Meeting") } else { tl!("Talk") };
            craft_ui::ComboBox::from_id_salt("minutes_kind").selected_text(shown).width(172.0).show_ui(ui, |ui| {
                for (value, id, name) in [(Kind::Meeting, "meeting", "Meeting"), (Kind::Talk, "talk", "Talk")] {
                    if ui.selectable_label(kind == value, tl!(name)).clicked() {
                        let _ = app.run("ui.agentMinutesKind", json!({"kind": id}));
                    }
                }
            });
        });
        ui.vertical(|ui| {
            ui.set_width(150.0);
            label(ui, tl!("Language"));
            let language = app.ui.speech.language.clone();
            let shown = crate::agent::speech::LANGUAGES.iter().find(|(code, _)| *code == language).map_or("", |(_, name)| tl!(name));
            ui.add_enabled_ui(!hearing, |ui| {
                craft_ui::ComboBox::from_id_salt("minutes_language").selected_text(shown).width(142.0).show_ui(ui, |ui| {
                    for (code, name) in crate::agent::speech::LANGUAGES {
                        if ui.selectable_label(*code == language, tl!(name)).clicked() {
                            let _ = app.run("ui.agentSpeechLanguage", json!({"language": if code.is_empty() { "auto" } else { code }}));
                        }
                    }
                });
            });
        });
    });
    progress(app, ui, k);
    if let Some(e) = app.agent.offline.error().map(str::to_string) {
        ui.label(egui::RichText::new(e).color(ui.visuals().error_fg_color));
    }
    // The transcript, which fills what is left above the buttons.
    if doing.is_some() {
        dim(ui, k, tl!("The dialog may be closed. The work goes on and can be opened again from the ribbon."));
    }
    let has_text = !app.agent.offline.text.trim().is_empty();
    let below = 44.0;
    let h = (ui.available_height() - below).max(80.0);
    egui::Frame::new().stroke(Stroke::new(1.0, k.field_border)).corner_radius(6.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
        ui.painter().rect_filled(head, egui::CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, k.preview_bg);
        ui.painter().line_segment([head.left_bottom(), head.right_bottom()], Stroke::new(1.0, k.rule));
        ui.painter().text(pos2(head.min.x + 12.0, head.center().y), egui::Align2::LEFT_CENTER, tl!("Transcript"), semibold(12.0), k.text);
        let note = if hearing { tl!("Fills in as the work goes on") } else { tl!("Can be corrected before it is summarised") };
        ui.painter().text(pos2(head.max.x - 12.0, head.center().y), egui::Align2::RIGHT_CENTER, note, regular(12.0), k.dim);
        let highlight = crate::theme::Tokens::get(ui.ctx()).find_highlight;
        egui::ScrollArea::vertical().id_salt("minutes_transcript").max_height(h - 30.0).auto_shrink([false, false]).stick_to_bottom(hearing).show(
            ui,
            |ui| {
                let mut text = app.agent.offline.text.clone();
                let look = *k;
                let mut layouter =
                    |ui: &Ui, text: &dyn egui::TextBuffer, wrap: f32| ui.fonts_mut(|f| f.layout_job(marked(text.as_str(), &look, highlight, wrap)));
                let edit = egui::TextEdit::multiline(&mut text)
                    .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(12, 10)))
                    .desired_width(f32::INFINITY)
                    .interactive(!hearing)
                    .layouter(&mut layouter);
                if ui.add(edit).changed() {
                    let _ = app.run("ui.agentMinutesText", json!({"text": text}));
                }
            },
        );
    });
    // What can be done with it.
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if !has_text && doing.is_none() {
            if button(ui, k, tl!("Transcribe"), true, true) {
                let _ = app.run("ui.agentMinutesStart", json!({}));
            }
            return;
        }
        let free = has_text && !hearing;
        ui.add_enabled_ui(free, |ui| {
            let export = egui::Button::new(egui::RichText::new(format!("{} ▾", tl!("Export Transcript"))).font(regular(13.0)).color(k.text))
                .fill(k.field)
                .stroke(Stroke::new(1.0, k.field_border))
                .min_size(vec2(80.0, 30.0))
                .corner_radius(4.0);
            egui::containers::menu::MenuButton::from_button(export).ui(ui, |ui| {
                if ui.button(tl!("Word document (.docx)")).clicked() {
                    let _ = app.run("ui.agentMinutesSave", json!({}));
                    ui.close();
                }
                if ui.button(tl!("PDF (.pdf)")).clicked() {
                    let _ = app.run("ui.agentMinutesSave", json!({"format": "pdf"}));
                    ui.close();
                }
            });
        });
        if button(ui, k, tl!("Insert into Document"), false, free) {
            let _ = app.run("ui.agentMinutesInsert", json!({}));
        }
        ui.with_layout(crate::rtl::far_side(ui, egui::Align::Center), |ui| {
            let ready = heard && doing.is_none();
            if button(ui, k, tl!("Create Minutes"), true, ready) {
                let _ = app.run("ui.agentMinutesWrite", json!({"minutes": true}));
            }
            if button(ui, k, tl!("Create Summary"), true, ready) {
                let _ = app.run("ui.agentMinutesWrite", json!({}));
            }
        });
    });
}

/// How the work stands: a line, a bar, and the parts while a recording is written out.
fn progress(app: &mut WordApp, ui: &mut Ui, k: &Look) {
    let o = &app.agent.offline;
    let parts = o.parts().to_vec();
    let done = parts.iter().filter(|p| p.state == PartState::Done).count();
    let (count, total) = (done.to_string(), parts.len().to_string());
    let (line, side, fraction) = match o.doing() {
        Some(Doing::Waiting) => (tl!("Waiting for another window's work to finish…").to_string(), String::new(), 0.0),
        Some(Doing::Starting) => (tl!("Starting the engine…").to_string(), String::new(), 0.0),
        Some(Doing::Hearing) => {
            let now = (done + 1).min(parts.len().max(1)).to_string();
            let line = crate::i18n::fmt(tl!("Transcribing part {now} of {total}"), &[("now", &now), ("total", &total)]);
            // What is left, from how fast it has gone so far.
            let fraction = (done as f32 / parts.len().max(1) as f32).max(0.02);
            let left = o.began().filter(|_| done > 0).map(|b| b.elapsed().as_secs_f32() * (parts.len() - done) as f32 / done as f32);
            let side = left.map_or(String::new(), |s| crate::i18n::fmt(tl!("about {time} left"), &[("time", &offline::length(s.max(60.0)))]));
            (line, side, fraction)
        }
        Some(Doing::Writing { done, total }) => {
            let (now, total_s) = ((done + 1).to_string(), total.to_string());
            // How long it has been at it: a part takes minutes, and the bar moves a part at a time.
            let time = o.began().map_or(String::new(), |b| offline::stamp(b.elapsed().as_secs_f32()));
            (
                crate::i18n::fmt(tl!("Drafting the notes: part {now} of {total}"), &[("now", &now), ("total", &total_s)]),
                crate::i18n::fmt(tl!("{time} so far"), &[("time", &time)]),
                (done as f32 + 0.5) / total.max(1) as f32,
            )
        }
        None if o.heard() => (
            crate::i18n::fmt(tl!("Transcription finished · {count} of {total} parts"), &[("count", &count), ("total", &total)]),
            o.took().map_or(String::new(), |t| offline::length(t.as_secs_f32())),
            1.0,
        ),
        None => return,
    };
    let working = o.doing().is_some();
    ui.horizontal(|ui| {
        if working {
            ui.add(egui::Spinner::new().size(14.0).color(k.accent));
        }
        ui.label(egui::RichText::new(line).font(semibold(12.0)).color(k.head));
        ui.with_layout(crate::rtl::far_side(ui, egui::Align::Center), |ui| dim(ui, k, &side));
    });
    bar(ui, k, fraction);
    if working {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
    }
    if matches!(o.doing(), Some(Doing::Hearing | Doing::Waiting | Doing::Starting)) && parts.len() > 1 {
        egui::ScrollArea::vertical().id_salt("minutes_parts").max_height(92.0).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for (i, part) in parts.iter().enumerate() {
                let n = (i + 1).to_string();
                let what =
                    format!("{} · {} - {}", crate::i18n::fmt(tl!("Part {n}"), &[("n", &n)]), offline::stamp(part.from), offline::stamp(part.to));
                let how = match part.state {
                    PartState::Done => tl!("Done"),
                    PartState::Working => tl!("Being processed"),
                    PartState::Waiting => tl!("Waiting"),
                };
                fact(ui, k, &what, how);
            }
        });
    }
}

/// Where recordings are kept (the folder's address, to change or to open) and what is in it,
/// the newest first. True when one of them was taken up for Upload Audio.
fn recordings(app: &mut WordApp, ui: &mut Ui, k: &Look, running: bool) -> bool {
    let mut used = false;
    let folder = |app: &WordApp| crate::agent::record::folder(app).map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    label(ui, tl!("Recordings folder"));
    ui.horizontal(|ui| {
        let id = ui.scope_id().with("minutes_record_folder");
        let shown = folder(app);
        let mut typed = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| shown.clone());
        let w = (ui.available_width() - 2.0 * 100.0 - 16.0).max(160.0);
        ui.add_enabled(!running, egui::TextEdit::singleline(&mut typed).desired_width(w));
        if button(ui, k, tl!("Use Folder"), false, typed.trim() != shown && !running) {
            match app.run("ui.agentRecordFolder", json!({"path": typed})) {
                // Shown again as Warkah keeps it.
                Ok(_) => typed = folder(app),
                Err(e) => app.status(e),
            }
        }
        if button(ui, k, tl!("Open Folder"), false, true)
            && let Err(e) = app.run("ui.agentRecordOpenFolder", json!({}))
        {
            app.status(e);
        }
        ui.data_mut(|d| d.insert_temp(id, typed));
    });
    dim(
        ui,
        k,
        tl!(
            "Type or paste a folder's full address to keep recordings elsewhere; leave it empty for the usual folder. A folder that OneDrive or another service synchronises sends the recordings there."
        ),
    );
    let kept = crate::agent::record::kept(app);
    if kept.is_empty() {
        return used;
    }
    section(ui, tl!("Recordings"));
    let free = !running && !app.agent.offline.running();
    egui::ScrollArea::vertical().id_salt("minutes_recordings").max_height((ui.available_height() - 4.0).max(60.0)).auto_shrink([false, true]).show(
        ui,
        |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for item in kept {
                ui.horizontal(|ui| {
                    if ui.add_enabled(free, egui::Button::new(tl!("Use")).min_size(vec2(48.0, 24.0))).clicked()
                        && app.run("ui.agentRecordUse", json!({"name": item.name})).is_ok()
                    {
                        used = true;
                    }
                    ui.add(egui::Label::new(egui::RichText::new(&item.name).font(regular(13.0)).color(k.text)).truncate());
                    ui.with_layout(crate::rtl::far_side(ui, egui::Align::Center), |ui| {
                        dim(ui, k, &crate::i18n::fmt(tl!("{length} · {when}"), &[("length", &offline::stamp(item.seconds)), ("when", &item.when)]));
                    });
                });
            }
        },
    );
    used
}

/// The Recording page. True when a recording was finished and handed to Upload Audio.
fn record_page(app: &mut WordApp, ui: &mut Ui, k: &Look) -> bool {
    let mut finished = false;
    ui.label(egui::RichText::new(tl!("Recording")).font(semibold(16.0)).color(k.text));
    let running = app.agent.recorder.running();
    ui.horizontal(|ui| {
        let w = ui.available_width();
        ui.vertical(|ui| {
            ui.set_width(220.0);
            label(ui, tl!("Sound source"));
            ui.add_enabled(false, egui::Button::new(tl!("Default microphone")).min_size(vec2(212.0, 26.0)));
        });
        ui.vertical(|ui| {
            ui.set_width((w - 228.0).max(120.0));
            label(ui, tl!("Name of the recording"));
            let mut name = app.agent.recorder.name.clone();
            let edit = egui::TextEdit::singleline(&mut name).desired_width(f32::INFINITY).hint_text(tl!("The date and time, when left empty"));
            if ui.add_enabled(!running, edit).changed() {
                let _ = app.run("ui.agentRecordName", json!({"text": name}));
            }
        });
    });
    card(ui, k, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(10.0);
            let state = if !running {
                tl!("Ready to record")
            } else if app.agent.recorder.paused() {
                tl!("Paused")
            } else {
                tl!("Recording now")
            };
            ui.label(egui::RichText::new(state).font(semibold(12.0)).color(k.head));
            ui.label(egui::RichText::new(crate::agent::record::clock(app.agent.recorder.seconds())).font(semibold(34.0)).color(k.text));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                // The buttons in the middle of the card.
                let wide = if running { 2.0 * 80.0 + 8.0 } else { 80.0 };
                ui.add_space(((ui.available_width() - wide) / 2.0).max(0.0));
                if running {
                    let pause = if app.agent.recorder.paused() { tl!("Resume") } else { tl!("Pause") };
                    if button(ui, k, pause, false, true) {
                        let _ = app.run("ui.agentRecordPause", json!({}));
                    }
                    if button(ui, k, tl!("Finish"), true, true) {
                        finished = app.run("ui.agentRecordFinish", json!({})).is_ok();
                    }
                } else if button(ui, k, tl!("Record"), true, !app.agent.offline.running()) {
                    let _ = app.run("ui.agentRecordStart", json!({}));
                }
            });
            ui.add_space(10.0);
        });
    });
    if let Some(e) = app.agent.recorder.error().map(str::to_string) {
        ui.label(egui::RichText::new(e).color(ui.visuals().error_fg_color));
    }
    dim(
        ui,
        k,
        tl!("Make sure the people in the meeting know it is being recorded. When it is finished, the recording goes straight into Upload Audio."),
    );
    finished |= recordings(app, ui, k, running);
    if running {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
    }
    finished
}

fn glossary_page(app: &mut WordApp, ui: &mut Ui, k: &Look) {
    ui.label(egui::RichText::new(tl!("Glossary")).font(semibold(16.0)).color(k.text));
    dim(ui, k, tl!("Misheard spellings are replaced on their own before the transcript is shown and summarised. It is one list for every window."));
    let mut entries = app.ui.speech.glossary().entries;
    let mut changed = false;
    let w = ui.available_width();
    let (left, right) = ((w - 44.0) * 0.6, (w - 44.0) * 0.4);
    ui.horizontal(|ui| {
        ui.allocate_ui(vec2(left, 16.0), |ui| section(ui, tl!("Written in the transcript")));
        ui.allocate_ui(vec2(right, 16.0), |ui| section(ui, tl!("Replace with")));
    });
    let mut gone = None;
    egui::ScrollArea::vertical().id_salt("minutes_glossary").max_height((ui.available_height() - 48.0).max(80.0)).show(ui, |ui| {
        for (i, entry) in entries.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                let mut heard = entry.heard.join(", ");
                if ui.add(egui::TextEdit::singleline(&mut heard).desired_width(left - 8.0).id_salt(("minutes_heard", i))).changed() {
                    entry.heard = heard.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                    changed = true;
                }
                changed |=
                    ui.add(egui::TextEdit::singleline(&mut entry.written).desired_width(right - 8.0).id_salt(("minutes_written", i))).changed();
                if ui.add(egui::Button::new("×").frame(false)).on_hover_text(tl!("Remove")).clicked() {
                    gone = Some(i);
                }
            });
        }
    });
    if let Some(i) = gone.filter(|i| *i < entries.len()) {
        entries.remove(i);
        changed = true;
    }
    if button(ui, k, tl!("Add Term"), false, entries.len() < 500) {
        entries.push(clean::Entry { heard: vec![tl!("misheard").to_string()], written: tl!("Correct").to_string() });
        changed = true;
    }
    if changed {
        // Kept as typed while a row is being filled in: a row with an empty side is not
        // dropped under the user's hands.
        app.ui.speech.glossary = clean::Glossary { entries }.to_text();
    }
}

/// The Engine and Model page. True when Install or Update was pressed: installing is shown.
fn engine_page(app: &mut WordApp, ui: &mut Ui, shared: &Shared, k: &Look) -> bool {
    let mut installing = false;
    ui.label(egui::RichText::new(tl!("Engine and Model")).font(semibold(16.0)).color(k.text));
    dim(ui, k, tl!("Notulen Offline uses a model that runs on this device."));
    let state = shared.engine.state();
    card(ui, k, |ui| {
        let on = |yes: bool| if yes { tl!("Installed") } else { tl!("Not installed") };
        fact(ui, k, &crate::i18n::fmt(tl!("Engine (Ollama {version})"), &[("version", warkah_minutes::pins::ENGINE_VERSION)]), on(state.engine));
        let model = crate::i18n::fmt(tl!("{model} · {size}"), &[("model", &model_name()), ("size", &gigabytes(warkah_minutes::pins::MODEL.size))]);
        fact(ui, k, &model, if state.model && !state.current { tl!("An update is available") } else { on(state.model) });
        fact(ui, k, tl!("Space used"), &gigabytes(state.used));
        fact(ui, k, tl!("Time it takes"), tl!("about 0.6 times the recording's length"));
    });
    dim(
        ui,
        k,
        tl!(
            "The engine and the model are the versions this Warkah was tested with. They are never updated on their own: a newer Warkah may bring newer ones, and Update fetches them."
        ),
    );
    ui.horizontal(|ui| {
        let busy = shared.setup().running || app.agent.offline.running();
        if state.ready() {
            if button(ui, k, tl!("Remove from This Computer"), false, !busy)
                && let Err(e) = app.run("ui.agentMinutesRemove", json!({}))
            {
                app.status(e);
            }
        } else {
            let text = if state.model && !state.current { tl!("Update") } else { tl!("Install") };
            if button(ui, k, text, true, !busy && state.available) {
                installing = app.run("ui.agentMinutesInstall", json!({})).is_ok();
            }
        }
    });
    installing
}

/// Installing, in the design's three stages: what it takes, how far it is, and done.
fn setup_body(app: &mut WordApp, ui: &mut Ui, shared: &Shared, k: &Look, setup: &mut bool) -> bool {
    let (running, step, error, done, began) = {
        let s = shared.setup();
        (s.running, s.step, s.error.clone(), s.done, s.began)
    };
    let mut close = false;
    egui::Frame::new().inner_margin(egui::Margin::symmetric(20, 16)).show(ui, |ui| {
        ui.set_width(440.0);
        form_style(ui, k);
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        let facts = shared.engine.facts();
        if done {
            ui.label(egui::RichText::new(tl!("Notulen Offline is ready")).font(semibold(16.0)).color(k.text));
            dim(ui, k, tl!("The engine and the model were installed and checked."));
            card(ui, k, |ui| {
                fact(ui, k, tl!("Engine (Ollama)"), tl!("Installed"));
                fact(ui, k, &model_name(), tl!("Installed"));
                fact(ui, k, tl!("Space used"), &gigabytes(shared.engine.state().used));
            });
            dim(ui, k, tl!("From now on Notulen Offline needs no internet."));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if button(ui, k, tl!("Continue"), true, true) {
                    let _ = app.run("ui.agentMinutesContinue", json!({}));
                    *setup = !shared.engine.state().ready();
                }
                if button(ui, k, tl!("Close"), false, true) {
                    let _ = app.run("ui.agentMinutesContinue", json!({}));
                    close = true;
                }
            });
        } else if running {
            ui.label(egui::RichText::new(tl!("Installing Notulen Offline")).font(semibold(16.0)).color(k.text));
            let of = |done: u64, total: u64| crate::i18n::fmt(tl!("{done} of {total}"), &[("done", &gigabytes(done)), ("total", &gigabytes(total))]);
            let (engine, model, check, fraction) = match step {
                None => (tl!("Starting…").to_string(), tl!("Waiting").to_string(), tl!("Waiting").to_string(), 0.0),
                Some(Step::Engine { done, total }) => {
                    (of(done, total), tl!("Waiting").to_string(), tl!("Waiting").to_string(), done as f32 / (total + facts.model_size).max(1) as f32)
                }
                Some(Step::Unpack) => (tl!("Unpacking…").to_string(), tl!("Waiting").to_string(), tl!("Waiting").to_string(), facts.engine_size as f32 / (facts.engine_size + facts.model_size).max(1) as f32),
                Some(Step::Model { done, total }) => {
                    (tl!("Done").to_string(), of(done, total), tl!("Waiting").to_string(), (facts.engine_size + done) as f32 / (facts.engine_size + total).max(1) as f32)
                }
                Some(Step::Verify) => (tl!("Done").to_string(), tl!("Done").to_string(), tl!("Checking…").to_string(), 0.99),
            };
            card(ui, k, |ui| {
                fact(ui, k, tl!("1. Downloading the engine"), &engine);
                fact(ui, k, tl!("2. Downloading the model"), &model);
                fact(ui, k, tl!("3. Checking that the files are whole"), &check);
            });
            bar(ui, k, fraction);
            let percent = crate::i18n::fmt(tl!("{percent}%"), &[("percent", &((fraction * 100.0) as u32).to_string())]);
            let left = began.filter(|_| fraction > 0.03).map(|b| b.elapsed().as_secs_f32() * (1.0 - fraction) / fraction);
            let side = left.map_or(String::new(), |s| crate::i18n::fmt(tl!("about {time} left"), &[("time", &offline::length(s.max(60.0)))]));
            fact(ui, k, &percent, &side);
            dim(ui, k, tl!("You can go on working in Warkah. If the connection drops, the download goes on from where it stopped."));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                close = button(ui, k, tl!("Hide"), true, true);
                if button(ui, k, tl!("Cancel"), false, true) {
                    let _ = app.run("ui.agentMinutesInstallStop", json!({}));
                }
            });
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        } else {
            ui.label(egui::RichText::new(tl!("Set Up Notulen Offline")).font(semibold(16.0)).color(k.text));
            let state = shared.engine.state();
            let update = state.engine && state.model && !state.current;
            dim(
                ui,
                k,
                if update {
                    tl!("This Warkah was tested with a newer model than the one on this device. Update fetches it.")
                } else {
                    tl!("Notulen Offline uses an AI engine that runs on this device. That engine is not installed yet.")
                },
            );
            if let Some(e) = &error {
                ui.label(egui::RichText::new(e).color(ui.visuals().error_fg_color));
            }
            let need = if state.engine { 0 } else { facts.engine_size } + facts.model_size;
            let enough = |has: Option<u64>, need: u64| match has {
                Some(has) if has >= need => crate::i18n::fmt(tl!("{size}, enough"), &[("size", &gigabytes(has))]),
                Some(has) => crate::i18n::fmt(tl!("{size}, not enough"), &[("size", &gigabytes(has))]),
                None => tl!("could not be told").to_string(),
            };
            card(ui, k, |ui| {
                if !state.engine {
                    fact(ui, k, tl!("Engine (Ollama)"), &gigabytes(facts.engine_size));
                }
                fact(ui, k, &model_name(), &gigabytes(facts.model_size));
                // Unpacked, the engine takes about as much again as its download.
                fact(ui, k, tl!("Free space on the drive"), &enough(facts.free_disk, need + if state.engine { 0 } else { facts.engine_size }));
                fact(ui, k, tl!("Memory"), &enough(facts.memory, 8 << 30));
                let minutes = (need as f64 * 8.0 / 20e6 / 60.0).ceil() as u64;
                fact(ui, k, tl!("Time the download takes"), &crate::i18n::fmt(tl!("about {minutes} minutes at 20 Mbps"), &[("minutes", &minutes.to_string())]));
            });
            dim(ui, k, tl!("The download uses your internet quota. Once installed, Notulen Offline works without internet. The engine can be removed at any time under Engine and Model."));
            if !state.available {
                ui.label(egui::RichText::new(tl!("Notulen Offline cannot be installed on this kind of computer yet.")).color(ui.visuals().error_fg_color));
            }
            let short = facts.free_disk.is_some_and(|free| free < need);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if button(ui, k, if update { tl!("Update") } else { tl!("Install") }, true, state.available && !short) {
                    let _ = app.run("ui.agentMinutesInstall", json!({}));
                }
                close = button(ui, k, tl!("Cancel"), false, true) || ui.input(|i| i.key_pressed(egui::Key::Escape));
            });
        }
    });
    close
}
