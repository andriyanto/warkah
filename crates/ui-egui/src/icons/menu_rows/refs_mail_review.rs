//! The icons of the References, Mailings and Review tabs' drop-down rows. Original artwork,
//! drawn in code like the rest of the set.

use super::M;
use super::insert::{block, pencil, sheet, sliders};

/// An arrow from `from` to `to` (along one axis), in the accent or the icon colour.
fn arrow(m: &M, from: (f32, f32), to: (f32, f32), accent: bool) {
    let draw = |pts: &[(f32, f32)]| if accent { m.a(pts) } else { m.l(pts) };
    draw(&[from, to]);
    let h = 1.7;
    let (dx, dy) = ((to.0 - from.0).signum(), (to.1 - from.1).signum());
    if from.1 == to.1 {
        draw(&[(to.0 - dx * h, to.1 - h), to, (to.0 - dx * h, to.1 + h)]);
    } else {
        draw(&[(to.0 - h, to.1 - dy * h), to, (to.0 + h, to.1 - dy * h)]);
    }
}

/// A table of contents' entries: each a line from its level's indent, and its page number.
fn entries(m: &M, rows: &[(f32, f32)], x1: f32) {
    for &(y, indent) in rows {
        m.l(&[(2.0 + indent, y), (x1 - 2.5, y)]);
        m.a(&[(x1 - 1.0, y), (x1, y)]);
    }
}

fn toc(m: &M, kind: &str) -> bool {
    match kind {
        "auto1" => entries(m, &[(3.0, 0.0), (6.3, 2.0), (9.6, 4.0), (13.0, 0.0)], 14.5),
        // With its heading above the entries.
        "auto2" => {
            block(m, 2.0, 2.0, 9.0, 3.6);
            entries(m, &[(6.5, 0.0), (9.75, 2.0), (13.0, 0.0)], 14.5);
        }
        "custom" => {
            entries(m, &[(4.5, 0.0), (8.0, 2.0), (11.5, 0.0)], 9.0);
            sliders(m);
        }
        "remove" => {
            for (y, indent) in [(3.0, 0.0), (6.3, 2.0), (9.6, 0.0)] {
                m.g(&[(2.0 + indent, y), (10.0, y)]);
            }
            m.cross(11.5, 11.5);
        }
        _ => return false,
    }
    true
}

/// A paragraph given a level in the table of contents: its line in the accent at that level's
/// indent, among the text's.
fn add_text(m: &M, kind: &str) -> bool {
    let Some(level) = kind.parse::<usize>().ok().filter(|l| *l <= 3) else { return false };
    m.g(&[(2.0, 3.0), (14.0, 3.0)]);
    m.g(&[(2.0, 13.0), (14.0, 13.0)]);
    if level == 0 {
        m.l(&[(2.0, 8.0), (9.0, 8.0)]);
        m.cross(12.3, 8.0);
    } else {
        let x = 2.0 + (level as f32 - 1.0) * 3.0;
        m.a(&[(x, 8.0), (14.0, 8.0)]);
        m.a(&[(x, 6.4), (x, 9.6)]);
    }
    true
}

/// An envelope, its flap closed.
fn envelope(m: &M, y0: f32, y1: f32) {
    m.closed(&[(1.5, y0), (14.5, y0), (14.5, y1), (1.5, y1)]);
    m.l(&[(1.5, y0), (8.0, (y0 + y1) / 2.0 + 0.5), (14.5, y0)]);
}

fn merge(m: &M, kind: &str) -> bool {
    match kind {
        // A letter: its greeting, then the text.
        "letters" => {
            sheet(m);
            m.a(&[(5.0, 4.5), (8.5, 4.5)]);
            for y in [7.5, 10.0, 12.5] {
                m.g(&[(5.0, y), (11.0, y)]);
            }
        }
        "emails" => {
            envelope(m, 3.5, 12.5);
            m.text(12.2, 11.6, 5.6, "@", m.pen.a, true);
        }
        // Its front: the stamp and the address.
        "envelopes" => {
            m.closed(&[(1.5, 3.5), (14.5, 3.5), (14.5, 12.5), (1.5, 12.5)]);
            block(m, 11.0, 5.0, 13.0, 7.2);
            m.l(&[(5.0, 8.5), (10.0, 8.5)]);
            m.l(&[(5.0, 10.5), (9.0, 10.5)]);
        }
        "labels" => {
            for (x, y) in [(2.0, 2.0), (8.8, 2.0), (2.0, 6.2), (8.8, 6.2), (2.0, 10.4), (8.8, 10.4)] {
                m.closed(&[(x, y), (x + 5.2, y), (x + 5.2, y + 3.4), (x, y + 3.4)]);
            }
        }
        // One list of all the records.
        "directory" => {
            for y in [3.5, 6.5, 9.5, 12.5] {
                block(m, 2.0, y - 0.8, 3.6, y + 0.8);
                m.l(&[(5.5, y), (14.0, y)]);
            }
        }
        "normal" => {
            sheet(m);
            for y in [4.5, 7.2, 9.9, 12.5] {
                m.l(&[(5.0, y), (11.0, y)]);
            }
        }
        _ => return false,
    }
    true
}

/// A list of recipients: a small table.
fn list(m: &M) {
    m.closed(&[(1.5, 2.0), (11.5, 2.0), (11.5, 11.0), (1.5, 11.0)]);
    m.l(&[(1.5, 5.0), (11.5, 5.0)]);
    m.l(&[(1.5, 8.0), (11.5, 8.0)]);
    m.l(&[(5.0, 2.0), (5.0, 11.0)]);
}

fn recipients(m: &M, kind: &str) -> bool {
    match kind {
        "new" => {
            list(m);
            m.a(&[(12.5, 10.0), (12.5, 15.0)]);
            m.a(&[(10.0, 12.5), (15.0, 12.5)]);
        }
        // Taken from a file.
        "existing" => {
            list(m);
            arrow(m, (13.0, 15.0), (13.0, 9.0), true);
        }
        _ => return false,
    }
    true
}

fn rules(m: &M, kind: &str) -> bool {
    match kind {
        // One way or the other.
        "IF" => {
            m.l(&[(1.5, 8.0), (6.0, 8.0)]);
            m.l(&[(6.0, 3.5), (6.0, 12.5)]);
            arrow(m, (6.0, 3.5), (14.0, 3.5), true);
            arrow(m, (6.0, 12.5), (14.0, 12.5), false);
        }
        "MERGEREC" => m.text(8.0, 8.0, 12.0, "#", m.pen.a, true),
        "NEXT" => {
            arrow(m, (2.0, 8.0), (10.5, 8.0), true);
            m.l(&[(13.5, 3.5), (13.5, 12.5)]);
        }
        // Past a record, not into it.
        "SKIPIF" => {
            m.closed(&[(5.5, 8.5), (10.5, 8.5), (10.5, 13.5), (5.5, 13.5)]);
            m.a(&[(1.5, 9.0), (1.5, 4.0), (14.0, 4.0)]);
            arrow(m, (14.0, 4.0), (14.0, 9.5), true);
        }
        _ => return false,
    }
    true
}

fn finish(m: &M, kind: &str) -> bool {
    match kind {
        // The merged letters, as a document to go over.
        "edit" => {
            m.l(&[(5.0, 1.5), (13.5, 1.5), (13.5, 11.5)]);
            m.closed(&[(2.5, 4.0), (11.0, 4.0), (11.0, 14.5), (2.5, 14.5)]);
            pencil(m, 6.2, 12.8);
        }
        "print" => {
            m.closed(&[(4.5, 1.5), (11.5, 1.5), (11.5, 5.5), (4.5, 5.5)]);
            m.closed(&[(1.5, 5.5), (14.5, 5.5), (14.5, 11.5), (1.5, 11.5)]);
            m.pen.closed(&M::scaled(&[(4.5, 9.5), (11.5, 9.5), (11.5, 14.5), (4.5, 14.5)]), m.pen.a);
        }
        _ => return false,
    }
    true
}

fn markup(m: &M, kind: &str) -> bool {
    match kind {
        // A change bar in the margin, text struck out and text put in.
        "all" => {
            m.a(&[(2.0, 2.5), (2.0, 13.5)]);
            m.l(&[(4.5, 3.5), (14.0, 3.5)]);
            m.l(&[(4.5, 8.0), (8.0, 8.0)]);
            m.a(&[(9.5, 8.0), (14.0, 8.0)]);
            m.a(&[(9.0, 6.6), (14.5, 9.4)]);
            m.l(&[(4.5, 12.5), (9.0, 12.5)]);
            m.a(&[(10.0, 12.5), (14.0, 12.5)]);
        }
        "noMarkup" => {
            for (y, x1) in [(3.5, 14.0), (8.0, 14.0), (12.5, 10.0)] {
                m.l(&[(2.0, y), (x1, y)]);
            }
        }
        _ => return false,
    }
    true
}

/// Accepting (a check mark) or rejecting (a cross), `s` units across, centred on (`x`, `y`).
fn verdict(m: &M, accept: bool, x: f32, y: f32, s: f32) {
    if accept {
        m.a(&[(x - s * 0.5, y + s * 0.05), (x - s * 0.15, y + s * 0.4), (x + s * 0.5, y - s * 0.4)]);
    } else {
        let h = s * 0.38;
        m.a(&[(x - h, y - h), (x + h, y + h)]);
        m.a(&[(x + h, y - h), (x - h, y + h)]);
    }
}

fn change(m: &M, accept: bool, kind: &str) -> bool {
    match kind {
        "next" => {
            verdict(m, accept, 5.5, 6.0, 8.0);
            arrow(m, (8.5, 12.5), (14.5, 12.5), false);
        }
        "this" => verdict(m, accept, 8.0, 8.0, 11.0),
        "all" => {
            verdict(m, accept, 5.5, 4.8, 6.5);
            verdict(m, accept, 5.5, 11.2, 6.5);
            m.l(&[(10.5, 4.8), (14.5, 4.8)]);
            m.l(&[(10.5, 11.2), (14.5, 11.2)]);
        }
        // And tracking stops.
        "allStop" => {
            verdict(m, accept, 5.5, 4.8, 6.5);
            verdict(m, accept, 5.5, 11.2, 6.5);
            m.pen.frect(10.5 * super::K, 6.0 * super::K, 14.5 * super::K, 10.0 * super::K, m.pen.c);
        }
        _ => return false,
    }
    true
}

/// Paints the row icon `name` (without its `mi.`); false when it is not one of these.
pub(super) fn paint(m: &M, name: &str) -> bool {
    if let Some(kind) = name.strip_prefix("toc.") {
        toc(m, kind)
    } else if let Some(kind) = name.strip_prefix("addText.") {
        add_text(m, kind)
    } else if let Some(kind) = name.strip_prefix("merge.") {
        merge(m, kind)
    } else if let Some(kind) = name.strip_prefix("recipients.") {
        recipients(m, kind)
    } else if let Some(kind) = name.strip_prefix("rule.") {
        rules(m, kind)
    } else if let Some(kind) = name.strip_prefix("finish.") {
        finish(m, kind)
    } else if let Some(kind) = name.strip_prefix("markup.") {
        markup(m, kind)
    } else if let Some(kind) = name.strip_prefix("accept.") {
        change(m, true, kind)
    } else if let Some(kind) = name.strip_prefix("reject.") {
        change(m, false, kind)
    } else {
        false
    }
}

/// Every one of these icons' names, for the tests that draw them all.
#[cfg(test)]
pub(crate) const NAMES: [&str; 32] = [
    "mi.toc.auto1",
    "mi.toc.auto2",
    "mi.toc.custom",
    "mi.toc.remove",
    "mi.addText.0",
    "mi.addText.1",
    "mi.addText.2",
    "mi.addText.3",
    "mi.merge.letters",
    "mi.merge.emails",
    "mi.merge.envelopes",
    "mi.merge.labels",
    "mi.merge.directory",
    "mi.merge.normal",
    "mi.recipients.new",
    "mi.recipients.existing",
    "mi.rule.IF",
    "mi.rule.MERGEREC",
    "mi.rule.NEXT",
    "mi.rule.SKIPIF",
    "mi.finish.edit",
    "mi.finish.print",
    "mi.markup.all",
    "mi.markup.noMarkup",
    "mi.accept.next",
    "mi.accept.this",
    "mi.accept.all",
    "mi.accept.allStop",
    "mi.reject.next",
    "mi.reject.this",
    "mi.reject.all",
    "mi.reject.allStop",
];
