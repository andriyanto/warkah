//! Picture Format's galleries: Corrections, Color, Transparency, Styles and Border show what
//! each choice does on a small sample picture, drawn here (a sun over two mountains), on a
//! white page as the document's is. The sample is the same in every tile, so the tiles differ
//! only by what the choice changes. It is not the selected picture: its pixels are not at hand
//! here, and a correction is worked into them when it is made.

use super::{Rect, Sense, Ui, WordApp, json, vec2};
use egui::{Color32, CornerRadius, Stroke, StrokeKind, pos2};
use serde_json::Value;

/// The sample's colours: a picture's, not the interface's.
const SKY: Color32 = Color32::from_rgb(120, 178, 232);
const SUN: Color32 = Color32::from_rgb(250, 204, 70);
const FAR: Color32 = Color32::from_rgb(96, 132, 150);
const NEAR: Color32 = Color32::from_rgb(62, 128, 88);
const GROUND: Color32 = Color32::from_rgb(140, 176, 96);

/// What a tile shows done to the sample.
#[derive(Clone, Copy, PartialEq)]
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

/// One colour of the sample as the look makes it.
fn recolor(look: Look, c: Color32) -> Color32 {
    let [r, g, b] = [c.r(), c.g(), c.b()].map(|v| v as f32);
    let luma = 0.299 * r + 0.587 * g + 0.114 * b;
    let [r, g, b] = match look {
        Look::Corrected(brightness, contrast) => {
            let k = 1.0 + contrast / 100.0;
            [r, g, b].map(|v| (v - 128.0) * k + 128.0 + brightness * 2.55)
        }
        Look::Saturated(s) => [r, g, b].map(|v| luma + (v - luma) * s / 100.0),
        Look::Grayscale => [luma; 3],
        Look::Sepia => [luma * 1.08, luma * 0.88, luma * 0.62],
        Look::Washout => [r, g, b].map(|v| v * 0.3 + 178.0),
        // Softening lowers the edges' contrast a little; the shapes' own edges do the rest.
        Look::Softened => [r, g, b].map(|v| (v - 128.0) * 0.85 + 128.0),
        _ => [r, g, b],
    };
    let c = Color32::from_rgb(r.clamp(0.0, 255.0) as u8, g.clamp(0.0, 255.0) as u8, b.clamp(0.0, 255.0) as u8);
    match look {
        Look::Transparent(p) => c.gamma_multiply(1.0 - (p / 100.0).clamp(0.0, 1.0)),
        _ => c,
    }
}

/// The sample picture in `r`, as `look` makes it.
fn sample(painter: &egui::Painter, r: Rect, look: Look) {
    let paint = |c: Color32| recolor(look, c);
    let at = |x: f32, y: f32| pos2(r.min.x + r.width() * x, r.min.y + r.height() * y);
    let round = if look == Look::Rounded { 9 } else { 0 };
    let p = painter.with_clip_rect(r);
    p.rect_filled(r, CornerRadius::same(round), paint(SKY));
    // An edge drawn over each shape when sharpened; a halo under it when softened.
    let edge = Stroke::new(1.0, Color32::BLACK.gamma_multiply(0.55));
    let sun_r = r.width() * 0.11;
    if look == Look::Softened {
        p.circle_filled(at(0.74, 0.28), sun_r + 2.5, paint(SUN).gamma_multiply(0.4));
    }
    p.circle_filled(at(0.74, 0.28), sun_r, paint(SUN));
    if look == Look::Sharpened {
        p.circle_stroke(at(0.74, 0.28), sun_r, edge);
    }
    for (peak, colour) in [([(0.04, 0.8), (0.36, 0.34), (0.7, 0.8)], FAR), ([(0.42, 0.8), (0.7, 0.5), (1.0, 0.8)], NEAR)] {
        let points: Vec<_> = peak.iter().map(|&(x, y)| at(x, y)).collect();
        if look == Look::Softened {
            let halo: Vec<_> = peak.iter().map(|&(x, y)| at(x, if y < 0.8 { y - 0.05 } else { y })).collect();
            p.add(egui::Shape::convex_polygon(halo, paint(colour).gamma_multiply(0.4), Stroke::NONE));
        }
        let stroke = if look == Look::Sharpened { edge } else { Stroke::NONE };
        p.add(egui::Shape::convex_polygon(points, paint(colour), stroke));
    }
    let ground = Rect::from_min_max(at(0.0, 0.8), r.max);
    p.rect_filled(ground, CornerRadius { nw: 0, ne: 0, sw: round, se: round }, paint(GROUND));
}

/// A page with the sample on it as `look` makes it: the picture's frame, edge or shadow, and
/// lines of text behind it for a picture one can see through.
fn page(painter: &egui::Painter, page: Rect, look: Look, t: &crate::theme::Tokens) {
    painter.rect_filled(page, 0.0, Color32::WHITE);
    let ink = Color32::BLACK;
    let picture = Rect::from_center_size(page.center(), page.size() - vec2(22.0, 22.0));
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
    sample(painter, picture, look);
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
            for (width, alpha) in [(7.0, 0.3), (5.0, 0.45), (3.0, 0.6), (1.5, 0.9)] {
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

const PAGE: egui::Vec2 = vec2(84.0, 68.0);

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
                        page(ui.painter(), Rect::from_min_size(pos2(r.center().x - PAGE.x / 2.0, r.min.y + 7.0), PAGE), tile.look, &t);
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
