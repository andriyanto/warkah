//! More of the Home tab's drop-down rows: Change Case, Line and Paragraph Spacing, and the
//! Automatic and No Color rows above a colour menu's swatches. Original artwork, drawn in code.

use super::M;
use super::insert::sliders;

fn case(m: &M, kind: &str) -> bool {
    let (c, a) = (m.pen.c, m.pen.a);
    match kind {
        "sentence" => {
            m.text(6.4, 7.6, 11.0, "Aa", c, true);
            m.pen.frect(13.2 * super::K, 10.6 * super::K, 14.8 * super::K, 12.2 * super::K, a);
        }
        "lower" => m.text(8.0, 7.6, 12.0, "ab", c, true),
        "upper" => m.text(8.0, 8.0, 11.0, "AB", c, true),
        // Each word's first letter: a word, its capital in the accent.
        "title" => {
            m.text(4.4, 8.0, 12.0, "A", a, true);
            m.text(11.6, 8.6, 10.0, "b", c, true);
        }
        "toggle" => {
            m.text(4.2, 8.6, 10.0, "a", c, true);
            m.text(11.2, 8.0, 12.0, "A", a, true);
        }
        _ => return false,
    }
    true
}

/// An arrow head in the accent at `tip`, pointing up or down.
fn head(m: &M, tip: (f32, f32), up: bool) {
    let d = if up { 1.8 } else { -1.8 };
    m.a(&[(tip.0 - 1.8, tip.1 + d), tip, (tip.0 + 1.8, tip.1 + d)]);
}

fn spacing(m: &M, kind: &str) -> bool {
    match kind {
        // A paragraph, and room made above it.
        "before" => {
            m.g(&[(5.0, 2.0), (14.5, 2.0)]);
            for y in [9.0, 11.5, 14.0] {
                m.l(&[(5.0, y), (14.5, y)]);
            }
            m.a(&[(2.3, 3.5), (2.3, 7.5)]);
            head(m, (2.3, 3.5), true);
            head(m, (2.3, 7.5), false);
        }
        // A paragraph, and the room below it taken away.
        "after" => {
            for y in [2.0, 4.5, 7.0] {
                m.l(&[(5.0, y), (14.5, y)]);
            }
            m.g(&[(5.0, 14.0), (14.5, 14.0)]);
            m.cross(2.6, 10.5);
        }
        "options" => {
            for y in [4.5, 8.0, 11.5] {
                m.l(&[(1.5, y), (7.5, y)]);
            }
            sliders(m);
        }
        // A spacing: three lines as far apart as the row's value makes them, least to most.
        _ => {
            let Some(step) = kind.parse::<usize>().ok().filter(|s| *s < 6) else { return false };
            let gap = 2.6 + step as f32 * 0.65;
            for i in [-1.0, 0.0, 1.0] {
                m.l(&[(5.0, 8.0 + i * gap), (14.5, 8.0 + i * gap)]);
            }
            m.a(&[(2.3, 8.0 - gap), (2.3, 8.0 + gap)]);
            head(m, (2.3, 8.0 - gap), true);
            head(m, (2.3, 8.0 + gap), false);
        }
    }
    true
}

fn color(m: &M, kind: &str) -> bool {
    let square = [(2.5, 2.5), (13.5, 2.5), (13.5, 13.5), (2.5, 13.5)];
    match kind {
        // The text's own colour, whatever the page makes it: a swatch in the icon colour.
        "auto" => {
            m.pen.frect(4.5 * super::K, 4.5 * super::K, 11.5 * super::K, 11.5 * super::K, m.pen.c);
            m.closed(&square);
        }
        "none" => {
            m.closed(&square);
            m.a(&[(2.5, 13.5), (13.5, 2.5)]);
        }
        _ => return false,
    }
    true
}

/// The two rows under the Bullet Library.
fn bullet(m: &M, kind: &str) -> bool {
    match kind {
        // No bullet: a circle struck through.
        "none" => {
            m.pen.circle(8.0 * super::K, 8.0 * super::K, 5.5 * super::K, m.pen.c);
            m.l(&[(4.2, 11.8), (11.8, 4.2)]);
        }
        // A bullet of one's own: a bullet, and a plus in the accent.
        "define" => {
            m.pen.fcircle(4.0 * super::K, 8.0 * super::K, 2.0 * super::K, m.pen.c);
            m.a(&[(11.0, 5.0), (11.0, 11.0)]);
            m.a(&[(8.0, 8.0), (14.0, 8.0)]);
        }
        _ => return false,
    }
    true
}

/// Paints the row icon `name` (without its `mi.`); false when it is not one of these.
pub(super) fn paint(m: &M, name: &str) -> bool {
    if let Some(kind) = name.strip_prefix("case.") {
        case(m, kind)
    } else if let Some(kind) = name.strip_prefix("spacing.") {
        spacing(m, kind)
    } else if let Some(kind) = name.strip_prefix("color.") {
        color(m, kind)
    } else if let Some(kind) = name.strip_prefix("bullet.") {
        bullet(m, kind)
    } else {
        false
    }
}

/// Every one of these icons' names, for the tests that draw them all.
#[cfg(test)]
pub(crate) const NAMES: [&str; 18] = [
    "mi.case.sentence",
    "mi.case.lower",
    "mi.case.upper",
    "mi.case.title",
    "mi.case.toggle",
    "mi.spacing.0",
    "mi.spacing.1",
    "mi.spacing.2",
    "mi.spacing.3",
    "mi.spacing.4",
    "mi.spacing.5",
    "mi.spacing.before",
    "mi.spacing.after",
    "mi.spacing.options",
    "mi.color.auto",
    "mi.color.none",
    "mi.bullet.none",
    "mi.bullet.define",
];
