//! The icons of the Insert tab's drop-down rows (Table and its Quick Tables submenu, Header,
//! Footer, Page Number, Drop Cap), as in their approved design. A header or footer is a small
//! page whose tinted band says where it is (top or bottom) and whose band's content says which
//! one the row makes.

use super::M;

/// A page, plain: what a header, footer or page number is put on.
pub(super) fn sheet(m: &M) {
    m.closed(&[(3.0, 1.5), (13.0, 1.5), (13.0, 14.5), (3.0, 14.5)]);
}

/// A small block in the accent.
pub(super) fn block(m: &M, x0: f32, y0: f32, x1: f32, y1: f32) {
    m.pen.frect(x0 * super::K, y0 * super::K, x1 * super::K, y1 * super::K, m.pen.a);
}

/// Faint lines of text from `x0` to each line's end.
pub(super) fn body(m: &M, x0: f32, lines: &[(f32, f32)]) {
    for &(y, x1) in lines {
        m.g(&[(x0, y), (x1, y)]);
    }
}

/// A pencil in the accent, its point at the lower left corner (`x`, `y`).
pub(super) fn pencil(m: &M, x: f32, y: f32) {
    let pts = [(x, y - 1.5), (x + 3.6, y - 5.1), (x + 5.1, y - 3.6), (x + 1.5, y), (x, y)];
    m.pen.closed(&M::scaled(&pts), m.pen.a);
}

/// Three sliders: a row that opens the options.
pub(super) fn sliders(m: &M) {
    for (y, knob) in [(4.5, 10.6), (8.0, 12.6), (11.5, 10.0)] {
        m.a(&[(9.5, y), (14.5, y)]);
        block(m, knob, y - 1.2, knob + 1.3, y + 1.2);
    }
}

/// A header (`top`) or footer row: the page, its band, and what the row puts in the band.
fn band(m: &M, top: bool, kind: &str) -> bool {
    // The band's top edge, the line that parts it from the text, and where the text is.
    let (y0, edge, text): (f32, f32, [f32; 3]) = if top { (1.5, 5.0, [8.0, 10.5, 13.0]) } else { (11.0, 11.0, [3.5, 6.0, 8.5]) };
    let mid = y0 + 1.75;
    m.tint(3.0, y0, 13.0, y0 + 3.5);
    sheet(m);
    m.a(&[(3.0, edge), (13.0, edge)]);
    // Editing and removing draw their mark over the text's place, so the text is short.
    let short = matches!(kind, "edit" | "remove");
    let ends: [f32; 3] = if short { [8.0, 7.0, 7.0] } else { [11.0, 11.0, 9.0] };
    body(m, 5.0, &[(text[0], ends[0]), (text[1], ends[1])]);
    if !short {
        body(m, 5.0, &[(text[2], ends[2])]);
    }
    match kind {
        "blank" => {}
        "blankThree" => {
            for x in [4.3, 7.0, 9.7] {
                block(m, x, mid - 0.6, x + 2.0, mid + 0.6);
            }
        }
        "title" => block(m, 4.5, mid - 0.6, 10.0, mid + 0.6),
        "pageNumber" => m.text(8.0, mid, 4.6, "#", m.pen.a, true),
        "edit" => pencil(m, 8.6, if top { 13.9 } else { 8.9 }),
        "remove" => m.cross(11.1, if top { 10.9 } else { 5.5 }),
        _ => return false,
    }
    true
}

fn page_number(m: &M, kind: &str) -> bool {
    let (c, a) = (m.pen.c, m.pen.a);
    match kind {
        "top" => {
            sheet(m);
            body(m, 5.0, &[(8.0, 11.0), (10.5, 11.0), (13.0, 9.0)]);
            m.text(10.4, 4.0, 5.2, "#", a, true);
        }
        "bottom" => {
            sheet(m);
            body(m, 5.0, &[(3.5, 11.0), (6.0, 11.0), (8.5, 9.0)]);
            m.text(8.0, 11.6, 5.2, "#", a, true);
        }
        "xOfY" => {
            sheet(m);
            body(m, 5.0, &[(3.5, 11.0), (6.0, 11.0), (8.5, 9.0)]);
            m.text(8.0, 11.7, 4.4, "1/3", a, true);
        }
        // In the text, where the caret is.
        "current" => {
            body(m, 1.5, &[(3.5, 14.5), (12.5, 10.0)]);
            m.l(&[(1.5, 8.0), (5.5, 8.0)]);
            m.a(&[(7.5, 5.2), (7.5, 10.8)]);
            m.text(11.6, 8.0, 7.0, "#", a, true);
        }
        "format" => {
            m.text(4.8, 8.0, 10.5, "#", c, true);
            sliders(m);
        }
        _ => return false,
    }
    true
}

fn drop_cap(m: &M, kind: &str) -> bool {
    let a = m.pen.a;
    match kind {
        "none" => {
            for (y, x1) in [(3.5, 14.5), (6.5, 14.5), (9.5, 14.5), (12.5, 10.0)] {
                m.l(&[(1.5, y), (x1, y)]);
            }
        }
        // The letter in the text, lines beside it and below it.
        "dropped" => {
            m.text(4.6, 6.3, 9.5, "A", a, true);
            for y in [3.5, 6.5, 9.4] {
                m.l(&[(9.0, y), (14.5, y)]);
            }
            m.l(&[(1.5, 12.5), (14.5, 12.5)]);
        }
        // The letter outside the text's left edge.
        "margin" => {
            m.text(3.4, 6.6, 8.0, "A", a, true);
            m.dots((6.8, 1.5), (6.8, 14.5));
            for y in [3.5, 6.5, 9.5, 12.5] {
                m.l(&[(8.4, y), (14.5, y)]);
            }
        }
        "options" => {
            m.text(4.6, 7.7, 10.5, "A", a, true);
            sliders(m);
        }
        _ => return false,
    }
    true
}

/// A three by three grid.
fn grid(m: &M) {
    m.closed(&[(2.0, 2.0), (14.0, 2.0), (14.0, 14.0), (2.0, 14.0)]);
    for v in [6.0, 10.0] {
        m.l(&[(2.0, v), (14.0, v)]);
        m.l(&[(v, 2.0), (v, 14.0)]);
    }
}

fn table(m: &M, kind: &str) -> bool {
    match kind {
        "insert" => {
            m.closed(&[(1.5, 1.5), (11.5, 1.5), (11.5, 11.5), (1.5, 11.5)]);
            m.l(&[(1.5, 6.5), (11.5, 6.5)]);
            m.l(&[(6.5, 1.5), (6.5, 11.5)]);
            m.a(&[(12.5, 10.0), (12.5, 15.0)]);
            m.a(&[(10.0, 12.5), (15.0, 12.5)]);
        }
        "draw" => {
            m.closed(&[(1.5, 1.5), (11.5, 1.5), (11.5, 9.5), (1.5, 9.5)]);
            m.l(&[(1.5, 5.5), (11.5, 5.5)]);
            m.l(&[(6.5, 1.5), (6.5, 9.5)]);
            let pts = [(5.6, 12.6), (12.0, 6.2), (14.0, 8.2), (7.6, 14.6), (5.6, 14.6)];
            m.pen.closed(&M::scaled(&pts), m.pen.a);
        }
        // Lines of text, an arrow, a table.
        "convert" => {
            body(m, 1.5, &[(4.0, 5.0), (8.0, 5.0), (12.0, 5.0)]);
            m.a(&[(6.2, 8.0), (8.8, 8.0)]);
            m.a(&[(7.8, 6.8), (9.0, 8.0), (7.8, 9.2)]);
            m.closed(&[(10.0, 3.0), (15.0, 3.0), (15.0, 13.0), (10.0, 13.0)]);
            m.l(&[(10.0, 8.0), (15.0, 8.0)]);
            m.l(&[(12.5, 3.0), (12.5, 13.0)]);
        }
        // A ready-made table: its heading row filled.
        "quick" => {
            block(m, 2.0, 2.0, 14.0, 6.0);
            grid(m);
        }
        "tabular" => {
            block(m, 2.0, 2.0, 14.0, 6.0);
            m.closed(&[(2.0, 2.0), (14.0, 2.0), (14.0, 14.0), (2.0, 14.0)]);
            m.l(&[(2.0, 6.0), (14.0, 6.0)]);
            m.l(&[(2.0, 10.0), (14.0, 10.0)]);
        }
        // Headings along the top and down the side.
        "matrix" => {
            block(m, 2.0, 2.0, 14.0, 6.0);
            m.tint(2.0, 6.0, 6.0, 14.0);
            grid(m);
        }
        "calendar" => {
            m.closed(&[(2.0, 3.0), (14.0, 3.0), (14.0, 14.0), (2.0, 14.0)]);
            m.l(&[(2.0, 6.5), (14.0, 6.5)]);
            m.l(&[(5.0, 1.5), (5.0, 4.0)]);
            m.l(&[(11.0, 1.5), (11.0, 4.0)]);
            for (x, y) in [(4.4, 8.4), (7.2, 8.4), (10.0, 8.4), (4.4, 11.0)] {
                block(m, x, y, x + 1.6, y + 1.6);
            }
        }
        _ => return false,
    }
    true
}

/// Paints the Insert tab's row icon `name` (without its `mi.`); false when it is not one of them.
pub(super) fn paint(m: &M, name: &str) -> bool {
    if let Some(kind) = name.strip_prefix("table.") {
        table(m, kind)
    } else if let Some(kind) = name.strip_prefix("header.") {
        kind != "pageNumber" && band(m, true, kind)
    } else if let Some(kind) = name.strip_prefix("footer.") {
        kind != "title" && band(m, false, kind)
    } else if let Some(kind) = name.strip_prefix("pageNumber.") {
        page_number(m, kind)
    } else if let Some(kind) = name.strip_prefix("dropCap.") {
        drop_cap(m, kind)
    } else {
        false
    }
}

/// Every Insert row icon's name, for the tests that draw them all.
#[cfg(test)]
pub(crate) const NAMES: [&str; 26] = [
    "mi.table.insert",
    "mi.table.draw",
    "mi.table.convert",
    "mi.table.quick",
    "mi.table.tabular",
    "mi.table.matrix",
    "mi.table.calendar",
    "mi.header.blank",
    "mi.header.blankThree",
    "mi.header.title",
    "mi.header.edit",
    "mi.header.remove",
    "mi.footer.blank",
    "mi.footer.blankThree",
    "mi.footer.pageNumber",
    "mi.footer.edit",
    "mi.footer.remove",
    "mi.pageNumber.top",
    "mi.pageNumber.bottom",
    "mi.pageNumber.xOfY",
    "mi.pageNumber.current",
    "mi.pageNumber.format",
    "mi.dropCap.none",
    "mi.dropCap.dropped",
    "mi.dropCap.margin",
    "mi.dropCap.options",
];
