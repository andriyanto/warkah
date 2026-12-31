//! The icons of the Arrange group's drop-down rows (Wrap Text, Rotate, Group, Align), which the
//! Picture, Shape Format and other object tabs share. Original artwork, drawn in code.

use super::M;
use super::insert::{block, sheet};

fn rect(m: &M, x0: f32, y0: f32, x1: f32, y1: f32) {
    m.closed(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)]);
}

/// The object the row is about: tinted, outlined in the accent.
fn object(m: &M, x0: f32, y0: f32, x1: f32, y1: f32) {
    m.tint(x0, y0, x1, y1);
    m.pen.closed(&M::scaled(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)]), m.pen.a);
}

/// An object that is not a box: text can follow its outline.
fn diamond(m: &M) {
    m.pen.closed(&M::scaled(&[(8.0, 4.3), (11.7, 8.0), (8.0, 11.7), (4.3, 8.0)]), m.pen.a);
}

fn lines(m: &M, rows: &[(f32, f32, f32)]) {
    for &(y, x0, x1) in rows {
        m.l(&[(x0, y), (x1, y)]);
    }
}

/// An arrow in the accent from `from` to `to` (along one axis).
fn arrow(m: &M, from: (f32, f32), to: (f32, f32)) {
    m.a(&[from, to]);
    let h = 1.6;
    let (dx, dy) = ((to.0 - from.0).signum(), (to.1 - from.1).signum());
    if from.1 == to.1 {
        m.a(&[(to.0 - dx * h, to.1 - h), to, (to.0 - dx * h, to.1 + h)]);
    } else {
        m.a(&[(to.0 - h, to.1 - dy * h), to, (to.0 + h, to.1 - dy * h)]);
    }
}

fn wrap(m: &M, kind: &str) -> bool {
    match kind {
        // In the line, as a letter is.
        "inline" => {
            lines(m, &[(3.0, 2.0, 14.0), (8.0, 2.0, 4.5), (8.0, 11.5, 14.0), (13.0, 2.0, 14.0)]);
            object(m, 5.5, 5.5, 10.5, 10.5);
        }
        "square" => {
            lines(m, &[(2.5, 2.0, 14.0), (6.0, 2.0, 3.5), (6.0, 12.5, 14.0), (10.0, 2.0, 3.5), (10.0, 12.5, 14.0), (13.5, 2.0, 14.0)]);
            object(m, 5.0, 5.0, 11.0, 11.0);
        }
        // The text follows the object's outline.
        "tight" => {
            lines(
                m,
                &[
                    (2.5, 2.0, 14.0),
                    (5.5, 2.0, 5.0),
                    (5.5, 11.0, 14.0),
                    (8.0, 2.0, 3.0),
                    (8.0, 13.0, 14.0),
                    (10.5, 2.0, 5.0),
                    (10.5, 11.0, 14.0),
                    (13.5, 2.0, 14.0),
                ],
            );
            diamond(m);
        }
        // And into its open parts.
        "through" => {
            lines(
                m,
                &[
                    (2.5, 2.0, 14.0),
                    (5.5, 2.0, 5.0),
                    (5.5, 11.0, 14.0),
                    (8.0, 2.0, 3.0),
                    (8.0, 6.8, 9.2),
                    (8.0, 13.0, 14.0),
                    (10.5, 2.0, 5.0),
                    (10.5, 11.0, 14.0),
                    (13.5, 2.0, 14.0),
                ],
            );
            diamond(m);
        }
        "topAndBottom" => {
            lines(m, &[(2.0, 2.0, 14.0), (4.0, 2.0, 14.0), (12.0, 2.0, 14.0), (14.0, 2.0, 14.0)]);
            object(m, 5.0, 5.8, 11.0, 10.2);
        }
        // The text runs over it.
        "behindText" => {
            object(m, 4.5, 4.5, 11.5, 11.5);
            lines(m, &[(3.0, 2.0, 14.0), (6.5, 2.0, 14.0), (9.5, 2.0, 14.0), (13.0, 2.0, 14.0)]);
        }
        // It covers the text.
        "inFrontOfText" => {
            lines(m, &[(3.0, 2.0, 14.0), (6.5, 2.0, 14.0), (9.5, 2.0, 14.0), (13.0, 2.0, 14.0)]);
            block(m, 4.5, 4.5, 11.5, 11.5);
        }
        // It goes down the page with its paragraph.
        "moveWithText" => {
            object(m, 2.0, 2.0, 7.0, 7.0);
            lines(m, &[(3.0, 9.0, 14.0), (6.0, 9.0, 14.0), (10.0, 2.0, 8.0), (13.0, 2.0, 8.0)]);
            arrow(m, (11.5, 8.5), (11.5, 14.5));
        }
        // It stays where it is on the page.
        "fixPosition" => {
            sheet(m);
            object(m, 5.0, 4.0, 10.0, 8.0);
            block(m, 6.9, 5.4, 8.1, 6.6);
            m.g(&[(5.0, 10.5), (11.0, 10.5)]);
            m.g(&[(5.0, 12.5), (9.0, 12.5)]);
        }
        // The submenu of sides.
        "sides" => {
            object(m, 6.0, 5.0, 10.0, 11.0);
            arrow(m, (4.8, 8.0), (1.5, 8.0));
            arrow(m, (11.2, 8.0), (14.5, 8.0));
        }
        _ => return false,
    }
    true
}

fn wrap_side(m: &M, kind: &str) -> bool {
    let ys = [5.0, 8.0, 11.0];
    match kind {
        "bothSides" => {
            object(m, 6.0, 3.5, 10.0, 12.5);
            for y in ys {
                lines(m, &[(y, 1.5, 4.5), (y, 11.5, 14.5)]);
            }
        }
        "left" => {
            object(m, 9.5, 3.5, 14.5, 12.5);
            for y in ys {
                lines(m, &[(y, 1.5, 8.0)]);
            }
        }
        "right" => {
            object(m, 1.5, 3.5, 6.5, 12.5);
            for y in ys {
                lines(m, &[(y, 8.0, 14.5)]);
            }
        }
        // Text on the wider side only; the narrower one stays empty.
        "largest" => {
            object(m, 4.0, 3.5, 8.0, 12.5);
            for y in ys {
                lines(m, &[(y, 9.5, 14.5)]);
                m.g(&[(1.5, y), (2.8, y)]);
            }
        }
        _ => return false,
    }
    true
}

fn rotate(m: &M, kind: &str) -> bool {
    match kind {
        "right" => {
            rect(m, 2.5, 7.5, 8.5, 13.5);
            m.a(&[(5.5, 4.5), (9.5, 4.5), (12.0, 7.0), (12.0, 10.5)]);
            m.a(&[(10.3, 8.8), (12.0, 10.5), (13.7, 8.8)]);
        }
        "left" => {
            rect(m, 7.5, 7.5, 13.5, 13.5);
            m.a(&[(10.5, 4.5), (6.5, 4.5), (4.0, 7.0), (4.0, 10.5)]);
            m.a(&[(2.3, 8.8), (4.0, 10.5), (5.7, 8.8)]);
        }
        // What is above the line goes below it.
        "flipVertical" => {
            m.dots((1.5, 8.0), (14.5, 8.0));
            m.closed(&[(4.0, 6.5), (12.0, 6.5), (4.0, 2.0)]);
            m.pen.closed(&M::scaled(&[(4.0, 9.5), (12.0, 9.5), (4.0, 14.0)]), m.pen.a);
        }
        "flipHorizontal" => {
            m.dots((8.0, 1.5), (8.0, 14.5));
            m.closed(&[(6.5, 4.0), (6.5, 12.0), (2.0, 12.0)]);
            m.pen.closed(&M::scaled(&[(9.5, 4.0), (9.5, 12.0), (14.0, 12.0)]), m.pen.a);
        }
        _ => return false,
    }
    true
}

fn group(m: &M, kind: &str) -> bool {
    match kind {
        // Two objects made one.
        "group" => {
            rect(m, 3.5, 3.5, 8.5, 8.5);
            rect(m, 7.0, 7.0, 12.5, 12.5);
            m.pen.closed(&M::scaled(&[(1.5, 1.5), (14.5, 1.5), (14.5, 14.5), (1.5, 14.5)]), m.pen.a);
        }
        // And apart again.
        "ungroup" => {
            rect(m, 1.5, 1.5, 6.5, 6.5);
            rect(m, 9.5, 9.5, 14.5, 14.5);
            m.dots((8.5, 1.5), (14.5, 1.5));
            m.dots((14.5, 1.5), (14.5, 7.5));
            m.dots((1.5, 8.5), (1.5, 14.5));
            m.dots((1.5, 14.5), (7.5, 14.5));
        }
        _ => return false,
    }
    true
}

fn align(m: &M, kind: &str) -> bool {
    // The line the objects are brought to, in the accent, and two objects of unlike size on it.
    match kind {
        "left" => {
            m.a(&[(2.0, 1.5), (2.0, 14.5)]);
            rect(m, 3.7, 3.5, 13.0, 6.5);
            rect(m, 3.7, 9.5, 8.5, 12.5);
        }
        "center" => {
            m.a(&[(8.0, 1.5), (8.0, 14.5)]);
            rect(m, 2.5, 3.5, 13.5, 6.5);
            rect(m, 5.5, 9.5, 10.5, 12.5);
        }
        "right" => {
            m.a(&[(14.0, 1.5), (14.0, 14.5)]);
            rect(m, 3.0, 3.5, 12.3, 6.5);
            rect(m, 7.5, 9.5, 12.3, 12.5);
        }
        "top" => {
            m.a(&[(1.5, 2.0), (14.5, 2.0)]);
            rect(m, 3.5, 3.7, 6.5, 13.0);
            rect(m, 9.5, 3.7, 12.5, 8.5);
        }
        "middle" => {
            m.a(&[(1.5, 8.0), (14.5, 8.0)]);
            rect(m, 3.5, 2.5, 6.5, 13.5);
            rect(m, 9.5, 5.5, 12.5, 10.5);
        }
        "bottom" => {
            m.a(&[(1.5, 14.0), (14.5, 14.0)]);
            rect(m, 3.5, 3.0, 6.5, 12.3);
            rect(m, 9.5, 7.5, 12.5, 12.3);
        }
        // To a side of the page.
        "page" => {
            sheet(m);
            m.a(&[(3.0, 1.5), (3.0, 14.5)]);
            object(m, 4.6, 5.5, 9.0, 10.0);
        }
        // To a side of the area inside the margins.
        "margin" => {
            sheet(m);
            m.dots((5.0, 3.5), (11.0, 3.5));
            m.dots((5.0, 12.5), (11.0, 12.5));
            m.a(&[(5.0, 3.5), (5.0, 12.5)]);
            object(m, 6.6, 6.0, 10.4, 10.0);
        }
        _ => return false,
    }
    true
}

fn distribute(m: &M, kind: &str) -> bool {
    // Three objects, and the equal gaps between them in the accent.
    match kind {
        "horizontal" => {
            for x in [1.5, 6.5, 11.5] {
                rect(m, x, 3.0, x + 3.0, 10.5);
            }
            m.a(&[(4.5, 13.5), (6.5, 13.5)]);
            m.a(&[(9.5, 13.5), (11.5, 13.5)]);
        }
        "vertical" => {
            for y in [1.5, 6.5, 11.5] {
                rect(m, 3.0, y, 10.5, y + 3.0);
            }
            m.a(&[(13.5, 4.5), (13.5, 6.5)]);
            m.a(&[(13.5, 9.5), (13.5, 11.5)]);
        }
        _ => return false,
    }
    true
}

/// Paints the row icon `name` (without its `mi.`); false when it is not one of these.
pub(super) fn paint(m: &M, name: &str) -> bool {
    if let Some(kind) = name.strip_prefix("wrap.") {
        wrap(m, kind)
    } else if let Some(kind) = name.strip_prefix("wrapSide.") {
        wrap_side(m, kind)
    } else if let Some(kind) = name.strip_prefix("rotate.") {
        rotate(m, kind)
    } else if let Some(kind) = name.strip_prefix("group.") {
        group(m, kind)
    } else if let Some(kind) = name.strip_prefix("align.") {
        align(m, kind)
    } else if let Some(kind) = name.strip_prefix("distribute.") {
        distribute(m, kind)
    } else {
        false
    }
}

/// Every one of these icons' names, for the tests that draw them all.
#[cfg(test)]
pub(crate) const NAMES: [&str; 30] = [
    "mi.wrap.inline",
    "mi.wrap.square",
    "mi.wrap.tight",
    "mi.wrap.through",
    "mi.wrap.topAndBottom",
    "mi.wrap.behindText",
    "mi.wrap.inFrontOfText",
    "mi.wrap.moveWithText",
    "mi.wrap.fixPosition",
    "mi.wrap.sides",
    "mi.wrapSide.bothSides",
    "mi.wrapSide.left",
    "mi.wrapSide.right",
    "mi.wrapSide.largest",
    "mi.rotate.right",
    "mi.rotate.left",
    "mi.rotate.flipVertical",
    "mi.rotate.flipHorizontal",
    "mi.group.group",
    "mi.group.ungroup",
    "mi.align.left",
    "mi.align.center",
    "mi.align.right",
    "mi.align.top",
    "mi.align.middle",
    "mi.align.bottom",
    "mi.align.page",
    "mi.align.margin",
    "mi.distribute.horizontal",
    "mi.distribute.vertical",
];
