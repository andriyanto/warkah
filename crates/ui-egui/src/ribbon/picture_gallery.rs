//! Picture Format's galleries: Corrections, Color, Transparency, Styles and Border show what
//! each choice does on a small sample picture (a robot writing on a park bench, the owner's,
//! `crates/ui-egui/assets/picture-sample.jpg`), on a white page as the document's is. The
//! sample is the same in every tile, so the tiles differ only by what the choice changes, and
//! the choice is worked on the sample's own pixels. It is not the selected picture: that one's
//! pixels are not at hand here, and a correction is worked into them when it is made.

use super::{Rect, Sense, Ui, WordApp, json, vec2};
use egui::{Color32, Stroke, StrokeKind, pos2};
use serde_json::Value;

/// The sample, as a JPEG of twice the preview's size.
const SAMPLE: &[u8] = include_bytes!("../../assets/picture-sample.jpg");

/// What a tile shows done to the sample.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Look {
    /// Brightness and contrast, each in percent either way.
    Corrected(f32, f32),
    Sharpened,
    Softened,
    /// Saturation in percent: 0 is gray, 100 as it is.
    Saturated(f32),
    Grayscale,
    Sepia,
    Washout,
    /// Transparency in percent.
    Transparent(f32),
    SimpleFrame,
    ThickFrame,
    Rounded,
    SoftEdge,
    Shadow,
    /// A border of this width, in the preview's points.
    Border(f32),
}

/// The sample's pixels, read once: its width, its height and each pixel's red, green and blue.
/// `None` if the file built in were ever not a picture; the tiles then show an empty frame.
fn pixels() -> Option<&'static (usize, usize, Vec<[f32; 3]>)> {
    static PIXELS: std::sync::OnceLock<Option<(usize, usize, Vec<[f32; 3]>)>> = std::sync::OnceLock::new();
    PIXELS
        .get_or_init(|| {
            let picture = image::load_from_memory_with_format(SAMPLE, image::ImageFormat::Jpeg).ok()?.to_rgb8();
            let (w, h) = (picture.width() as usize, picture.height() as usize);
            (w > 0 && h > 0 && w <= 1024 && h <= 1024).then(|| (w, h, picture.pixels().map(|p| p.0.map(f32::from)).collect()))
        })
        .as_ref()
}

/// One pixel as the look's colour change makes it.
fn recolor(look: Look, [r, g, b]: [f32; 3]) -> [f32; 3] {
    let luma = 0.299 * r + 0.587 * g + 0.114 * b;
    match look {
        Look::Corrected(brightness, contrast) => {
            let k = 1.0 + contrast / 100.0;
            [r, g, b].map(|v| (v - 128.0) * k + 128.0 + brightness * 2.55)
        }
        Look::Saturated(s) => [r, g, b].map(|v| luma + (v - luma) * s / 100.0),
        Look::Grayscale => [luma; 3],
        Look::Sepia => [luma * 1.08, luma * 0.88, luma * 0.62],
        Look::Washout => [r, g, b].map(|v| v * 0.3 + 178.0),
        _ => [r, g, b],
    }
}

/// Each pixel's mean with its eight neighbours (the edge's with those it has).
fn blurred(w: usize, h: usize, from: &[[f32; 3]]) -> Vec<[f32; 3]> {
    let mut out = Vec::with_capacity(from.len());
    for y in 0..h {
        for x in 0..w {
            let (mut sum, mut n) = ([0.0_f32; 3], 0.0_f32);
            for yy in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                for xx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    if let Some(p) = from.get(yy * w + xx) {
                        for c in 0..3 {
                            sum[c] += p[c];
                        }
                        n += 1.0;
                    }
                }
            }
            out.push(sum.map(|v| v / n.max(1.0)));
        }
    }
    out
}

/// The sample as `look` makes it, ready to draw.
fn made(look: Look) -> Option<egui::ColorImage> {
    let (w, h, from) = pixels()?;
    let (w, h) = (*w, *h);
    let worked: Vec<[f32; 3]> = match look {
        Look::Softened => blurred(w, h, &blurred(w, h, from)),
        // What a blur takes away, given back twice over.
        Look::Sharpened => {
            let soft = blurred(w, h, from);
            from.iter().zip(&soft).map(|(p, s)| [0, 1, 2].map(|c| p[c] + (p[c] - s[c]) * 1.6)).collect()
        }
        _ => from.iter().map(|p| recolor(look, *p)).collect(),
    };
    let alpha = match look {
        Look::Transparent(p) => ((1.0 - (p / 100.0).clamp(0.0, 1.0)) * 255.0) as u8,
        _ => 255,
    };
    let pixels = worked
        .into_iter()
        .map(|p| {
            let [r, g, b] = p.map(|v| v.clamp(0.0, 255.0) as u8);
            Color32::from_rgba_unmultiplied(r, g, b, alpha)
        })
        .collect();
    Some(egui::ColorImage::new([w, h], pixels))
}

/// The sample as `look` makes it, as a texture: made the first time a tile shows it and kept.
fn texture(ctx: &egui::Context, look: Look) -> Option<egui::TextureHandle> {
    let id = egui::Id::unique(("picture_gallery_sample", format!("{look:?}")));
    if let Some(kept) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(kept);
    }
    let made = ctx.load_texture(format!("picture sample {look:?}"), made(look)?, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, made.clone()));
    Some(made)
}

/// A page with the sample on it as `look` makes it: the picture's frame, edge or shadow, and
/// lines of text behind it for a picture one can see through.
fn page(ui: &Ui, page: Rect, look: Look, t: &crate::theme::Tokens) {
    let painter = ui.painter();
    painter.rect_filled(page, 0.0, Color32::WHITE);
    let ink = Color32::BLACK;
    let picture = Rect::from_center_size(page.center(), page.size() - vec2(18.0, 18.0));
    if matches!(look, Look::Transparent(_)) {
        let line = Stroke::new(1.0, ink.gamma_multiply(0.3));
        let mut y = page.min.y + 8.0;
        while y < page.max.y - 5.0 {
            painter.line_segment([pos2(page.min.x + 6.0, y.round() + 0.5), pos2(page.max.x - 6.0, y.round() + 0.5)], line);
            y += 6.0;
        }
    }
    if look == Look::Shadow {
        for (grow, alpha) in [(2.0, 0.08), (1.0, 0.12), (0.0, 0.2)] {
            painter.rect_filled(picture.translate(vec2(3.0, 3.0)).expand(grow), 1.0, ink.gamma_multiply(alpha));
        }
    }
    match texture(ui.ctx(), look) {
        Some(sample) => {
            let round = if look == Look::Rounded { 9 } else { 0 };
            egui::Image::new(&sample).corner_radius(round).paint_at(ui, picture);
        }
        None => {
            painter.rect_stroke(picture, 0.0, Stroke::new(1.0, t.border_strong), StrokeKind::Inside);
        }
    }
    match look {
        // A white mat inside a thin line.
        Look::SimpleFrame => {
            painter.rect_stroke(picture, 0.0, Stroke::new(3.0, Color32::WHITE), StrokeKind::Inside);
            painter.rect_stroke(picture, 0.0, Stroke::new(1.0, ink.gamma_multiply(0.7)), StrokeKind::Outside);
        }
        Look::ThickFrame => {
            painter.rect_stroke(picture, 0.0, Stroke::new(4.0, ink.gamma_multiply(0.8)), StrokeKind::Outside);
        }
        // The picture fades into the page.
        Look::SoftEdge => {
            for (width, alpha) in [(8.0, 0.25), (6.0, 0.35), (4.0, 0.5), (2.5, 0.7), (1.0, 1.0)] {
                painter.rect_stroke(picture, 0.0, Stroke::new(width, Color32::WHITE.gamma_multiply(alpha)), StrokeKind::Inside);
            }
        }
        Look::Border(width) => {
            painter.rect_stroke(picture, 0.0, Stroke::new(width, ink), StrokeKind::Outside);
        }
        _ => {}
    }
    painter.rect_stroke(page, 0.0, Stroke::new(1.0, t.border_strong), StrokeKind::Inside);
}

/// A row of the gallery's tiles: a label (already in the interface language), what it shows,
/// and the command it runs.
pub(super) struct Tile<'a> {
    pub label: &'a str,
    pub look: Look,
    pub params: Value,
}

const PAGE: egui::Vec2 = vec2(98.0, 78.0);

/// A gallery of `tiles`, `per_row` to a row, each `width` across, running `command`.
pub(super) fn gallery(ui: &mut Ui, app: &mut WordApp, command: &str, per_row: usize, width: f32, tiles: &[Tile<'_>]) {
    let t = crate::theme::Tokens::get(ui.ctx());
    let enabled = crate::widgets::enabled(app, command);
    let size = vec2(width.max(PAGE.x + 8.0), PAGE.y + 32.0);
    ui.add_enabled_ui(enabled, |ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for row in tiles.chunks(per_row.max(1)) {
            ui.horizontal(|ui| {
                for tile in row {
                    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), tile.label));
                    crate::widgets::bg(ui, r, &resp, false, &t);
                    if ui.is_rect_visible(r) {
                        page(ui, Rect::from_min_size(pos2(r.center().x - PAGE.x / 2.0, r.min.y + 7.0), PAGE), tile.look, &t);
                        let below = pos2(r.center().x, r.max.y - 6.0);
                        let color = if ui.is_enabled() { t.text } else { t.text_disabled };
                        ui.painter().text(below, egui::Align2::CENTER_BOTTOM, tile.label, egui::FontId::proportional(11.0), color);
                    }
                    if resp.clicked() {
                        crate::widgets::run_from_ribbon(app, command, tile.params.clone());
                        ui.close();
                    }
                }
            });
        }
    });
}

/// A tile whose label is interface wording.
pub(super) fn tile(label: &'static str, look: Look, params: Value) -> Tile<'static> {
    Tile { label: crate::tl!(label), look, params }
}

/// Transparency's tiles: their labels are the values.
pub(super) fn transparency_tiles(labels: &[(f32, String)]) -> Vec<Tile<'_>> {
    labels.iter().map(|(v, label)| Tile { label, look: Look::Transparent(*v), params: json!({"percent": v}) }).collect()
}
