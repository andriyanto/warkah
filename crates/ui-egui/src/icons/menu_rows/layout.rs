//! The icons of the Layout tab's drop-down rows (Text Direction, Margins, Orientation, Columns,
//! Breaks, Line Numbers, Hyphenation). Original artwork, drawn in code like the rest of the set.

use super::M;
use super::insert::{pencil, sheet, sliders};

/// An arrow in the accent from `from` to `to` (along one axis).
fn arrow(m: &M, from: (f32, f32), to: (f32, f32)) {
    m.a(&[from, to]);
    let h = 1.7;
    let (dx, dy) = ((to.0 - from.0).signum(), (to.1 - from.1).signum());
    if from.1 == to.1 {
        m.a(&[(to.0 - dx * h, to.1 - h), to, (to.0 - dx * h, to.1 + h)]);
    } else {
        m.a(&[(to.0 - h, to.1 - dy * h), to, (to.0 + h, to.1 - dy * h)]);
    }
}

/// Lines of text from `x0` to `x1` at each of `ys`.
fn text_lines(m: &M, x0: f32, x1: f32, ys: &[f32]) {
    for &y in ys {
        m.l(&[(x0, y), (x1, y)]);
    }
}

/// The text's area on a page, in the accent.
fn area(m: &M, x0: f32, y0: f32, x1: f32, y1: f32) {
    m.pen.closed(&M::scaled(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)]), m.pen.a);
}

fn margins(m: &M, kind: &str) -> bool {
    match kind {
        "normal" => {
            sheet(m);
            area(m, 5.0, 3.5, 11.0, 12.5);
        }
        "narrow" => {
            sheet(m);
            area(m, 4.0, 2.5, 12.0, 13.5);
        }
        "moderate" => {
            sheet(m);
            area(m, 4.5, 3.5, 11.5, 12.5);
        }
        "wide" => {
            sheet(m);
            area(m, 6.0, 3.5, 10.0, 12.5);
        }
        // Facing pages: the wider margin of each is at the spine.
        "mirrored" => {
            m.closed(&[(1.5, 2.5), (14.5, 2.5), (14.5, 13.5), (1.5, 13.5)]);
            m.l(&[(8.0, 2.5), (8.0, 13.5)]);
            area(m, 2.5, 4.0, 6.0, 12.0);
            area(m, 10.0, 4.0, 13.5, 12.0);
        }
        "office2003" => {
            sheet(m);
            area(m, 5.5, 3.5, 10.5, 12.5);
            m.text(8.0, 8.0, 4.2, "03", m.pen.c, true);
        }
        "custom" => {
            sheet(m);
            for (from, to) in [((5.0, 3.5), (11.0, 3.5)), ((5.0, 3.5), (5.0, 12.5)), ((11.0, 3.5), (11.0, 7.0)), ((5.0, 12.5), (7.5, 12.5))] {
                m.dots(from, to);
            }
            pencil(m, 8.6, 13.4);
        }
        _ => return false,
    }
    true
}

fn orientation(m: &M, kind: &str) -> bool {
    match kind {
        "portrait" => {
            m.closed(&[(4.0, 1.5), (12.0, 1.5), (12.0, 14.5), (4.0, 14.5)]);
            m.a(&[(6.0, 4.5), (10.0, 4.5)]);
            for y in [7.0, 9.5, 12.0] {
                m.g(&[(6.0, y), (10.0, y)]);
            }
        }
        "landscape" => {
            m.closed(&[(1.5, 4.0), (14.5, 4.0), (14.5, 12.0), (1.5, 12.0)]);
            m.a(&[(3.5, 6.0), (12.5, 6.0)]);
            for y in [8.0, 10.0] {
                m.g(&[(3.5, y), (12.5, y)]);
            }
        }
        _ => return false,
    }
    true
}

fn columns(m: &M, kind: &str) -> bool {
    let ys = [3.0, 6.0, 9.0, 12.0];
    match kind {
        "one" => text_lines(m, 2.0, 14.0, &ys),
        "two" => {
            text_lines(m, 2.0, 7.0, &ys);
            text_lines(m, 9.0, 14.0, &ys);
        }
        "three" => {
            text_lines(m, 2.0, 5.2, &ys);
            text_lines(m, 6.4, 9.6, &ys);
            text_lines(m, 10.8, 14.0, &ys);
        }
        // The narrow column, on the side the row names, in the accent.
        "left" => {
            for y in ys {
                m.a(&[(2.0, y), (5.0, y)]);
            }
            text_lines(m, 7.0, 14.0, &ys);
        }
        "right" => {
            text_lines(m, 2.0, 9.0, &ys);
            for y in ys {
                m.a(&[(11.0, y), (14.0, y)]);
            }
        }
        "more" => {
            text_lines(m, 1.5, 5.5, &[3.0, 6.0, 9.0]);
            text_lines(m, 7.5, 11.5, &[3.0, 6.0, 9.0]);
            m.a(&[(12.5, 10.0), (12.5, 15.0)]);
            m.a(&[(10.0, 12.5), (15.0, 12.5)]);
        }
        _ => return false,
    }
    true
}

fn breaks(m: &M, kind: &str) -> bool {
    match kind {
        // Text, the break, text on the next page.
        "page" => {
            text_lines(m, 3.0, 13.0, &[3.0, 5.5]);
            m.a(&[(1.5, 8.0), (14.5, 8.0)]);
            text_lines(m, 3.0, 13.0, &[10.5, 13.0]);
        }
        // The first column ends early; the text goes on at the top of the next.
        "column" => {
            text_lines(m, 2.0, 7.0, &[3.0, 6.0]);
            m.a(&[(2.0, 9.0), (7.0, 9.0)]);
            text_lines(m, 9.0, 14.0, &[3.0, 6.0, 9.0, 12.0]);
        }
        // Beside a picture: the text goes on below it.
        "textWrapping" => {
            m.tint(2.0, 2.5, 7.0, 9.0);
            m.closed(&[(2.0, 2.5), (7.0, 2.5), (7.0, 9.0), (2.0, 9.0)]);
            text_lines(m, 9.0, 14.0, &[3.5]);
            m.a(&[(14.0, 6.0), (14.0, 8.0), (9.5, 8.0)]);
            m.a(&[(11.0, 6.5), (9.5, 8.0), (11.0, 9.5)]);
            text_lines(m, 2.0, 14.0, &[12.5]);
        }
        "nextPage" => {
            m.closed(&[(1.5, 3.0), (6.0, 3.0), (6.0, 13.0), (1.5, 13.0)]);
            m.closed(&[(10.0, 3.0), (14.5, 3.0), (14.5, 13.0), (10.0, 13.0)]);
            arrow(m, (6.8, 8.0), (9.3, 8.0));
        }
        // A new section on the same page.
        "continuous" => {
            sheet(m);
            m.g(&[(5.0, 4.5), (11.0, 4.5)]);
            m.a(&[(3.0, 8.0), (13.0, 8.0)]);
            m.g(&[(5.0, 11.5), (11.0, 11.5)]);
        }
        "evenPage" => {
            sheet(m);
            m.text(8.0, 8.0, 8.0, "2", m.pen.a, true);
        }
        "oddPage" => {
            sheet(m);
            m.text(8.0, 8.0, 8.0, "1", m.pen.a, true);
        }
        _ => return false,
    }
    true
}

fn line_numbers(m: &M, kind: &str) -> bool {
    let a = m.pen.a;
    let numbered = |rows: &[(f32, &str)]| {
        for &(y, n) in rows {
            m.text(2.8, y, 4.4, n, a, true);
            m.l(&[(6.0, y), (14.0, y)]);
        }
    };
    match kind {
        "none" => {
            text_lines(m, 6.0, 14.0, &[3.5, 6.5, 9.5, 12.5]);
            m.a(&[(1.5, 12.5), (4.5, 3.5)]);
        }
        "continuous" => numbered(&[(3.5, "1"), (8.0, "2"), (12.5, "3")]),
        // The count starts again after the page's end.
        "restartPage" => {
            numbered(&[(2.5, "1"), (6.0, "2"), (13.0, "1")]);
            m.a(&[(1.5, 9.5), (14.5, 9.5)]);
        }
        "restartSection" => {
            numbered(&[(2.5, "1"), (6.0, "2"), (13.0, "1")]);
            m.dots((1.5, 9.5), (14.5, 9.5));
        }
        "options" => {
            m.text(4.6, 8.0, 10.5, "1", m.pen.c, true);
            sliders(m);
        }
        _ => return false,
    }
    true
}

fn hyphenation(m: &M, kind: &str) -> bool {
    let c = m.pen.c;
    match kind {
        "auto" => {
            m.text(4.0, 8.0, 9.0, "a", c, true);
            m.a(&[(6.9, 8.6), (9.1, 8.6)]);
            m.text(12.0, 8.0, 9.0, "b", c, true);
        }
        "none" => m.text(8.0, 8.0, 9.0, "ab", c, true),
        // Where to break is asked, word by word.
        "manual" => {
            m.text(4.0, 8.0, 9.0, "a", c, true);
            m.a(&[(8.0, 3.0), (8.0, 13.0)]);
            m.text(12.0, 8.0, 9.0, "b", c, true);
        }
        "options" => {
            m.text(3.6, 8.0, 9.0, "a", c, true);
            m.l(&[(6.2, 8.6), (8.0, 8.6)]);
            sliders(m);
        }
        _ => return false,
    }
    true
}

fn text_direction(m: &M, kind: &str) -> bool {
    match kind {
        "horizontal" => {
            text_lines(m, 2.0, 14.0, &[4.0, 7.0]);
            arrow(m, (2.0, 11.5), (14.0, 11.5));
        }
        // Lines of text run down the page.
        "down" => {
            for x in [9.0, 12.0] {
                m.l(&[(x, 2.0), (x, 14.0)]);
            }
            arrow(m, (4.5, 2.0), (4.5, 14.0));
        }
        "up" => {
            for x in [4.0, 7.0] {
                m.l(&[(x, 2.0), (x, 14.0)]);
            }
            arrow(m, (11.5, 14.0), (11.5, 2.0));
        }
        _ => return false,
    }
    true
}

/// Paints the Layout tab's row icon `name` (without its `mi.`); false when it is not one of them.
pub(super) fn paint(m: &M, name: &str) -> bool {
    if let Some(kind) = name.strip_prefix("margins.") {
        margins(m, kind)
    } else if let Some(kind) = name.strip_prefix("orient.") {
        orientation(m, kind)
    } else if let Some(kind) = name.strip_prefix("columns.") {
        columns(m, kind)
    } else if let Some(kind) = name.strip_prefix("break.") {
        breaks(m, kind)
    } else if let Some(kind) = name.strip_prefix("lineNumbers.") {
        line_numbers(m, kind)
    } else if let Some(kind) = name.strip_prefix("hyphen.") {
        hyphenation(m, kind)
    } else if let Some(kind) = name.strip_prefix("textDir.") {
        text_direction(m, kind)
    } else {
        false
    }
}

/// Every Layout row icon's name, for the tests that draw them all.
#[cfg(test)]
pub(crate) const NAMES: [&str; 34] = [
    "mi.margins.normal",
    "mi.margins.narrow",
    "mi.margins.moderate",
    "mi.margins.wide",
    "mi.margins.mirrored",
    "mi.margins.office2003",
    "mi.margins.custom",
    "mi.orient.portrait",
    "mi.orient.landscape",
    "mi.columns.one",
    "mi.columns.two",
    "mi.columns.three",
    "mi.columns.left",
    "mi.columns.right",
    "mi.columns.more",
    "mi.break.page",
    "mi.break.column",
    "mi.break.textWrapping",
    "mi.break.nextPage",
    "mi.break.continuous",
    "mi.break.evenPage",
    "mi.break.oddPage",
    "mi.lineNumbers.none",
    "mi.lineNumbers.continuous",
    "mi.lineNumbers.restartPage",
    "mi.lineNumbers.restartSection",
    "mi.lineNumbers.options",
    "mi.hyphen.auto",
    "mi.hyphen.none",
    "mi.hyphen.manual",
    "mi.hyphen.options",
    "mi.textDir.horizontal",
    "mi.textDir.down",
    "mi.textDir.up",
];
