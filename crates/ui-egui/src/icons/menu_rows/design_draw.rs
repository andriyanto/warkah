//! The icons of the Design and Draw tabs' drop-down rows: Paragraph Spacing, Watermark, Add Pen
//! and Thickness. Original artwork, drawn in code like the rest of the set.

use super::M;
use super::insert::{pencil, sheet};

/// Two paragraphs of two lines: `line` between a paragraph's lines, `para` between the two.
/// The second paragraph's first line is in the accent, where the space the set changes ends.
fn paragraphs(m: &M, line: f32, para: f32) {
    let top = 8.0 - (2.0 * line + para) / 2.0;
    let ys = [top, top + line, top + line + para, top + 2.0 * line + para];
    for (i, y) in ys.into_iter().enumerate() {
        let x1 = if i % 2 == 1 { 10.5 } else { 14.0 };
        if i == 2 {
            m.a(&[(2.0, y), (x1, y)]);
        } else {
            m.l(&[(2.0, y), (x1, y)]);
        }
    }
}

fn paragraph_spacing(m: &M, kind: &str) -> bool {
    let (line, para) = match kind {
        "default" => (2.6, 4.2),
        "none" => (2.6, 2.6),
        "compact" => (2.1, 3.2),
        "tight" => (2.1, 4.6),
        "open" => (3.0, 5.2),
        "relaxed" => (3.3, 5.8),
        "double" => (4.2, 4.2),
        _ => return false,
    };
    paragraphs(m, line, para);
    true
}

fn watermark(m: &M, kind: &str) -> bool {
    match kind {
        // Words across the page, behind its text.
        "text" => {
            sheet(m);
            m.a(&[(4.5, 11.5), (11.5, 4.5)]);
        }
        "custom" => {
            sheet(m);
            m.g(&[(4.5, 8.5), (9.0, 4.0)]);
            pencil(m, 8.6, 13.4);
        }
        "remove" => {
            sheet(m);
            m.g(&[(4.5, 8.5), (9.0, 4.0)]);
            m.cross(10.6, 11.4);
        }
        _ => return false,
    }
    true
}

fn pen(m: &M, kind: &str) -> bool {
    let a = m.pen.a;
    match kind {
        // A barrel and its nib.
        "pen" => {
            m.closed(&[(11.0, 2.0), (14.0, 5.0), (6.5, 12.5), (3.5, 9.5)]);
            m.pen.closed(&M::scaled(&[(3.5, 9.5), (6.5, 12.5), (2.0, 14.0)]), a);
        }
        // Its ferrule, and the lead it leaves.
        "pencil" => {
            m.closed(&[(11.0, 2.0), (14.0, 5.0), (6.5, 12.5), (3.5, 9.5)]);
            m.l(&[(9.3, 3.7), (12.3, 6.7)]);
            m.closed(&[(3.5, 9.5), (6.5, 12.5), (2.0, 14.0)]);
            m.a(&[(8.0, 14.3), (14.0, 14.3)]);
        }
        // A broad tip, and the band of colour under it.
        "highlighter" => {
            m.tint(2.0, 12.6, 14.0, 15.0);
            m.closed(&[(10.0, 1.5), (14.5, 6.0), (9.0, 11.5), (4.5, 7.0)]);
            m.pen.closed(&M::scaled(&[(4.5, 7.0), (9.0, 11.5), (6.0, 12.4), (3.6, 10.0)]), a);
        }
        _ => return false,
    }
    true
}

/// A stroke of the row's thickness, least to most.
fn thickness(m: &M, kind: &str) -> bool {
    let Some(step) = kind.parse::<usize>().ok().filter(|s| *s < 6) else { return false };
    let half = 0.35 + step as f32 * 0.5;
    m.pen.frect(2.0 * super::K, (8.0 - half) * super::K, 14.0 * super::K, (8.0 + half) * super::K, m.pen.c);
    true
}

/// Paints the row icon `name` (without its `mi.`); false when it is not one of these.
pub(super) fn paint(m: &M, name: &str) -> bool {
    if let Some(kind) = name.strip_prefix("paraSpacing.") {
        paragraph_spacing(m, kind)
    } else if let Some(kind) = name.strip_prefix("watermark.") {
        watermark(m, kind)
    } else if let Some(kind) = name.strip_prefix("pen.") {
        pen(m, kind)
    } else if let Some(kind) = name.strip_prefix("thickness.") {
        thickness(m, kind)
    } else {
        false
    }
}

/// Every one of these icons' names, for the tests that draw them all.
#[cfg(test)]
pub(crate) const NAMES: [&str; 19] = [
    "mi.paraSpacing.default",
    "mi.paraSpacing.none",
    "mi.paraSpacing.compact",
    "mi.paraSpacing.tight",
    "mi.paraSpacing.open",
    "mi.paraSpacing.relaxed",
    "mi.paraSpacing.double",
    "mi.watermark.text",
    "mi.watermark.custom",
    "mi.watermark.remove",
    "mi.pen.pen",
    "mi.pen.pencil",
    "mi.pen.highlighter",
    "mi.thickness.0",
    "mi.thickness.1",
    "mi.thickness.2",
    "mi.thickness.3",
    "mi.thickness.4",
    "mi.thickness.5",
];
