//! The picture icons: a house in a frame (the owner's design, "Ikon Picture: rumah dalam
//! bingkai"), and one for each button of Picture Format with a mark of its own. Original
//! artwork, drawn in code. The frame, the house's lines and its door take the theme's line
//! colour; the roof, the wall and the window are the picture's own colours, as a picture's are.
//!
//! Before this every one of those buttons showed the same sun over two mountains.

use egui::{Color32, Rect, Stroke};

use super::Pen;

/// The names this module draws.
#[cfg(test)]
pub(super) const NAMES: [&str; 9] =
    ["picture", "pic.corrections", "pic.color", "pic.transparency", "pic.styles", "pic.border", "pic.change", "pic.reset", "pic.compress"];

const ROOF: Color32 = Color32::from_rgb(0xC0, 0x67, 0x4A);
const WALL: Color32 = Color32::from_rgb(0xEB, 0xD3, 0xB8);
const GLASS: Color32 = Color32::from_rgb(0xDC, 0xEC, 0xF8);
const SUN: Color32 = Color32::from_rgb(0xC9, 0x8A, 0x1B);
const DOTS: [Color32; 3] = [Color32::from_rgb(0xC0, 0x56, 0x3F), Color32::from_rgb(0x5B, 0x75, 0x59), Color32::from_rgb(0x3F, 0x6F, 0xA8)];

/// The house, its ridge at `x`: a pitched roof, a wall with a window, and a door. `faint`
/// multiplies every colour (Transparency's far half).
fn house(pen: &Pen, x: f32, faint: f32) {
    let f = |c: Color32| c.gamma_multiply(faint);
    pen.frect(x - 3.1, 10.4, x + 3.1, 16.2, f(WALL));
    pen.fill(&[(x - 4.4, 10.6), (x, 6.4), (x + 4.4, 10.6)], f(ROOF));
    pen.line_c(&[(x - 4.4, 10.6), (x, 6.4), (x + 4.4, 10.6)], f(pen.c));
    pen.line_c(&[(x - 3.1, 10.6), (x - 3.1, 16.5)], f(pen.c));
    pen.line_c(&[(x + 3.1, 10.6), (x + 3.1, 16.5)], f(pen.c));
    pen.frect(x + 0.4, 12.0, x + 2.0, 13.6, f(GLASS));
    pen.frect(x - 2.0, 13.2, x - 0.5, 16.5, f(pen.c));
}

/// The frame a picture sits in.
fn frame(pen: &Pen, faint: f32) {
    pen.rect(2.5, 3.5, 17.5, 16.5, pen.c.gamma_multiply(faint));
}

/// The house to the left of its frame, leaving the right for a button's mark.
fn marked(pen: &Pen) {
    house(pen, 7.8, 1.0);
    frame(pen, 1.0);
}

/// An arrow from `from` to `to` (along one axis), in the accent.
fn arrow(pen: &Pen, from: (f32, f32), to: (f32, f32)) {
    pen.line_c(&[from, to], pen.a);
    let (dx, dy) = ((to.0 - from.0).signum(), (to.1 - from.1).signum());
    // The head: two short strokes back from the tip, to either side of the shaft.
    let back = (to.0 - dx * 1.2, to.1 - dy * 1.2);
    let (sx, sy) = (dy.abs() * 1.2, dx.abs() * 1.2);
    pen.line_c(&[(back.0 - sx, back.1 - sy), to, (back.0 + sx, back.1 + sy)], pen.a);
}

pub(super) fn paint(pen: &Pen, name: &str) -> bool {
    match name {
        "picture" => {
            house(pen, 10.0, 1.0);
            frame(pen, 1.0);
        }
        // Brightness and contrast: a sun.
        "pic.corrections" => {
            marked(pen);
            pen.fcircle(15.0, 7.8, 1.3, SUN);
            for (x0, y0, x1, y1) in [(15.0, 5.4, 15.0, 5.8), (15.0, 9.8, 15.0, 10.2), (12.6, 7.8, 13.0, 7.8), (16.6, 7.8, 16.9, 7.8)] {
                pen.p.line_segment([pen.pt(x0, y0), pen.pt(x1, y1)], Stroke::new(0.9 * pen.s(), SUN));
            }
        }
        // Three colours.
        "pic.color" => {
            marked(pen);
            for (dot, y) in DOTS.into_iter().zip([6.8, 10.0, 13.2]) {
                pen.fcircle(15.2, y, 1.15, dot);
            }
        }
        // The far half fades.
        "pic.transparency" => {
            let mid = pen.pt(10.0, 0.0).x;
            let (mut near, mut far) = (pen.r.expand(2.0), pen.r.expand(2.0));
            near.max.x = mid;
            far.min.x = mid;
            for (clip, faint) in [(near, 1.0), (far, 0.3)] {
                let p = pen.p.with_clip_rect(clip.intersect(pen.p.clip_rect()));
                let half = Pen { p: &p, r: pen.r, c: pen.c, a: pen.a, w: pen.w };
                house(&half, 10.0, faint);
                frame(&half, faint);
            }
        }
        // A picture in a mount: a frame around the frame.
        "pic.styles" => {
            pen.rect(1.3, 2.3, 18.7, 17.7, pen.c);
            let inner = Pen { p: pen.p, r: Rect::from_center_size(pen.r.center(), pen.r.size() * 0.76), c: pen.c, a: pen.a, w: pen.w * 1.15 };
            house(&inner, 10.0, 1.0);
            frame(&inner, 1.0);
        }
        // A heavy frame in the accent.
        "pic.border" => {
            house(pen, 10.0, 1.0);
            let r = Rect::from_min_max(pen.pt(2.8, 3.8), pen.pt(17.2, 16.2));
            pen.p.rect_stroke(r, 1.0, Stroke::new(2.3 * pen.s(), pen.a), egui::StrokeKind::Middle);
        }
        // One picture for another: two arrows passing.
        "pic.change" => {
            marked(pen);
            arrow(pen, (13.4, 7.6), (16.6, 7.6));
            arrow(pen, (16.6, 12.2), (13.4, 12.2));
        }
        // Back to how it was: an arrow turning round.
        "pic.reset" => {
            marked(pen);
            let (cx, cy, r) = (15.0, 10.4, 1.9);
            let arc: Vec<(f32, f32)> =
                (0..=9).map(|i| (-20.0f32 - 26.0 * i as f32).to_radians()).map(|t| (cx + r * t.cos(), cy + r * t.sin())).collect();
            pen.line_c(&arc, pen.a);
            if let Some(&(x, y)) = arc.first() {
                pen.line_c(&[(x - 1.3, y - 0.9), (x, y), (x + 1.0, y - 1.3)], pen.a);
            }
        }
        // Smaller: two arrows meeting.
        "pic.compress" => {
            marked(pen);
            arrow(pen, (15.0, 5.4), (15.0, 8.8));
            arrow(pen, (15.0, 14.8), (15.0, 11.4));
        }
        _ => return false,
    }
    true
}
