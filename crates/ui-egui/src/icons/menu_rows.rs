//! The icons of the Home tab's drop-down rows (Borders, Text Effects and its Shadow submenu,
//! Paste, Find, Select, Paragraph Tools), as in their approved design: named `mi.…`, drawn at
//! 16 points before a row's label. Original artwork, drawn in code like the rest of the set.
//!
//! The design is on a 16-unit grid; [`M`] takes its coordinates and maps them onto the set's
//! 20-unit grid. Line work is the theme's icon colour, the mark that tells a row from its
//! neighbours the accent, and what is only context (the sides a border command leaves alone,
//! the lines around a selection) a faint line colour.

use egui::Color32;

use super::Pen;

pub(crate) mod arrange;
pub(crate) mod design_draw;
pub(crate) mod home_more;
pub(crate) mod insert;
pub(crate) mod layout;
pub(crate) mod objects;
pub(crate) mod refs_mail_review;

/// The design's 16-unit grid on the set's 20-unit one.
const K: f32 = 1.25;

struct M<'a, 'b> {
    pen: &'a Pen<'b>,
    faint: Color32,
}

type Pts<'p> = &'p [(f32, f32)];

impl M<'_, '_> {
    fn scaled(pts: Pts) -> Vec<(f32, f32)> {
        pts.iter().map(|&(x, y)| (x * K, y * K)).collect()
    }
    /// Line work.
    fn l(&self, pts: Pts) {
        self.pen.line(&Self::scaled(pts));
    }
    /// The accent.
    fn a(&self, pts: Pts) {
        self.pen.line_c(&Self::scaled(pts), self.pen.a);
    }
    /// Context: a faint line.
    fn g(&self, pts: Pts) {
        self.pen.line_c(&Self::scaled(pts), self.faint);
    }
    /// Context: a dotted line from `from` to `to` (a side with no border).
    fn dots(&self, from: (f32, f32), to: (f32, f32)) {
        let n = 6;
        for i in 0..=n {
            let f = i as f32 / n as f32;
            self.pen.fcircle((from.0 + (to.0 - from.0) * f) * K, (from.1 + (to.1 - from.1) * f) * K, 0.55, self.faint);
        }
    }
    /// A closed outline in the line colour.
    fn closed(&self, pts: Pts) {
        self.pen.closed(&Self::scaled(pts), self.pen.c);
    }
    /// A filled convex shape in the accent.
    fn fill(&self, pts: Pts) {
        self.pen.fill(&Self::scaled(pts), self.pen.a);
    }
    /// A tint of the accent behind what is selected or lit.
    fn tint(&self, x0: f32, y0: f32, x1: f32, y1: f32) {
        self.pen.frect(x0 * K, y0 * K, x1 * K, y1 * K, self.pen.a.linear_multiply(0.28));
    }
    fn halo(&self) {
        self.pen.fcircle(8.0 * K, 8.0 * K, 6.5 * K, self.pen.a.linear_multiply(0.28));
    }
    fn circle(&self, x: f32, y: f32, r: f32) {
        self.pen.circle(x * K, y * K, r * K, self.pen.c);
    }
    /// Letters centred on (`x`, `y`).
    fn text(&self, x: f32, y: f32, size: f32, t: &str, c: Color32, bold: bool) {
        self.pen.text(x * K, y * K, size * K, t, c, bold);
    }
    /// A capital A in outline (a hollow letter), in `c`.
    fn hollow_a(&self, c: Color32) {
        let outer = [(2.4, 13.8), (6.9, 2.4), (9.1, 2.4), (13.6, 13.8), (11.4, 13.8), (10.3, 10.9), (5.7, 10.9), (4.6, 13.8)];
        let inner = [(6.5, 8.9), (8.0, 4.8), (9.5, 8.9)];
        self.pen.closed(&Self::scaled(&outer), c);
        self.pen.closed(&Self::scaled(&inner), c);
    }
    /// The clipboard every Paste row starts from.
    fn clipboard(&self) {
        self.pen.rect(3.0 * K, 3.0 * K, 13.0 * K, 15.0 * K, self.pen.c);
        self.pen.frect(6.0 * K, 1.5 * K, 10.0 * K, 4.5 * K, self.pen.c);
    }
    fn lens(&self) {
        self.circle(7.0, 7.0, 4.5);
        self.l(&[(10.3, 10.3), (14.0, 14.0)]);
    }
    /// Three lines of text, set in from the left (room for what is done at their start).
    fn set_in(&self) {
        for y in [4.0, 8.0, 12.0] {
            self.l(&[(7.0, y), (14.0, y)]);
        }
    }
    /// A page: the whole document.
    fn page(&self) {
        self.closed(&[(3.5, 1.5), (10.0, 1.5), (13.0, 4.5), (13.0, 14.5), (3.5, 14.5)]);
    }
    /// A small cross (what is deleted) centred on (`x`, `y`).
    fn cross(&self, x: f32, y: f32) {
        self.a(&[(x - 1.7, y - 1.7), (x + 1.7, y + 1.7)]);
        self.a(&[(x + 1.7, y - 1.7), (x - 1.7, y + 1.7)]);
    }
    /// Two arrow heads pointing at each other (space taken out) around (`x`, `y`).
    fn squeeze(&self, x: f32, y: f32) {
        self.a(&[(x - 2.4, y - 2.2), (x - 0.5, y), (x - 2.4, y + 2.2)]);
        self.a(&[(x + 2.4, y - 2.2), (x + 0.5, y), (x + 2.4, y + 2.2)]);
    }
}

/// The four sides and the two inside lines of a border icon's square.
const SIDES: [(&str, (f32, f32), (f32, f32)); 6] = [
    ("top", (2.0, 2.0), (14.0, 2.0)),
    ("bottom", (2.0, 14.0), (14.0, 14.0)),
    ("left", (2.0, 2.0), (2.0, 14.0)),
    ("right", (14.0, 2.0), (14.0, 14.0)),
    ("h", (2.0, 8.0), (14.0, 8.0)),
    ("v", (8.0, 2.0), (8.0, 14.0)),
];

/// A border command's icon: the lines it draws solid, the others dotted.
fn border(m: &M, kind: &str) -> bool {
    let solid: &[&str] = match kind {
        "top" => &["top"],
        "bottom" => &["bottom"],
        "left" => &["left"],
        "right" => &["right"],
        "none" => &[],
        "all" => &["top", "bottom", "left", "right", "h", "v"],
        "outside" => &["top", "bottom", "left", "right"],
        "inside" => &["h", "v"],
        _ => return false,
    };
    for (name, from, to) in SIDES {
        if solid.contains(&name) {
            m.l(&[from, to]);
        } else {
            m.dots(from, to);
        }
    }
    true
}

/// A shadow preset's icon: the letter, and its shadow towards the side the preset names.
fn shadow(m: &M, preset: &str) -> bool {
    let (dx, dy) = match preset {
        "none" => {
            m.text(8.0, 8.0, 12.0, "A", m.pen.c, true);
            m.a(&[(2.5, 13.5), (13.5, 2.5)]);
            return true;
        }
        // Straight behind the letter: a larger, soft letter shows all round it.
        "offsetCenter" => {
            m.text(8.0, 8.0, 15.0, "A", m.pen.a.linear_multiply(0.45), true);
            m.text(8.0, 8.2, 11.0, "A", m.pen.c, true);
            return true;
        }
        "offsetBottomRight" => (1.0, 1.0),
        "offsetBottom" => (0.0, 1.0),
        "offsetBottomLeft" => (-1.0, 1.0),
        "offsetRight" => (1.0, 0.0),
        "offsetLeft" => (-1.0, 0.0),
        "offsetTopRight" => (1.0, -1.0),
        "offsetTop" => (0.0, -1.0),
        "offsetTopLeft" => (-1.0, -1.0),
        _ => return false,
    };
    m.text(8.0 + dx * 2.2, 8.0 + dy * 2.2, 12.0, "A", m.pen.a.linear_multiply(0.6), true);
    m.text(8.0, 8.0, 12.0, "A", m.pen.c, true);
    true
}

/// Paints the drop-down row icon `name`; false when it is not one of them.
pub(super) fn paint(pen: &Pen, name: &str) -> bool {
    let Some(name) = name.strip_prefix("mi.") else { return false };
    let m = M { pen, faint: pen.c.gamma_multiply(0.5) };
    if insert::paint(&m, name)
        || layout::paint(&m, name)
        || home_more::paint(&m, name)
        || refs_mail_review::paint(&m, name)
        || design_draw::paint(&m, name)
        || arrange::paint(&m, name)
        || objects::paint(&m, name)
    {
        return true;
    }
    let (c, a) = (pen.c, pen.a);
    if let Some(kind) = name.strip_prefix("border.") {
        return border(&m, kind);
    }
    if let Some(preset) = name.strip_prefix("shadow.") {
        return shadow(&m, preset);
    }
    match name {
        // Borders
        "hline" => {
            m.g(&[(3.0, 4.0), (13.0, 4.0)]);
            m.g(&[(3.0, 12.0), (10.0, 12.0)]);
            m.l(&[(1.5, 8.0), (14.5, 8.0)]);
        }
        "shading" => {
            m.fill(&[(2.0, 14.0), (14.0, 2.0), (14.0, 14.0)]);
            m.closed(&[(2.0, 2.0), (14.0, 2.0), (14.0, 14.0), (2.0, 14.0)]);
        }
        // Text Effects
        "fx.fill" => {
            m.text(8.0, 6.4, 11.5, "A", a, true);
            pen.frect(2.0 * K, 12.6 * K, 14.0 * K, 15.0 * K, a);
        }
        "fx.outline" => m.hollow_a(a),
        "fx.shadow" => {
            m.text(9.9, 9.6, 12.0, "A", a.linear_multiply(0.6), true);
            m.text(7.3, 7.2, 12.0, "A", c, true);
        }
        "fx.glow" => {
            m.halo();
            m.text(8.0, 8.0, 12.0, "A", c, true);
        }
        "fx.reflection" => {
            m.l(&[(5.2, 7.2), (8.0, 1.8), (10.8, 7.2)]);
            m.l(&[(6.4, 5.2), (9.6, 5.2)]);
            m.g(&[(2.5, 8.3), (13.5, 8.3)]);
            m.g(&[(5.2, 9.4), (8.0, 14.8), (10.8, 9.4)]);
            m.g(&[(6.4, 11.4), (9.6, 11.4)]);
        }
        "fx.hollow" => m.hollow_a(c),
        "fx.hardShadow" => {
            m.text(9.6, 9.4, 12.0, "A", m.faint, true);
            m.text(7.4, 7.4, 12.0, "A", c, true);
        }
        "fx.smallCaps" => {
            m.text(5.2, 8.0, 12.5, "A", c, true);
            m.text(11.8, 9.5, 8.5, "A", c, true);
        }
        "fx.allCaps" => m.text(8.0, 8.0, 10.0, "AB", c, true),
        "fx.doubleStrike" => {
            m.text(8.0, 7.8, 11.0, "ab", c, false);
            m.a(&[(2.0, 7.1), (14.0, 7.1)]);
            m.a(&[(2.0, 9.5), (14.0, 9.5)]);
        }
        // Paste
        "paste" => {
            m.clipboard();
            for (y, x1) in [(8.0, 10.5), (10.5, 10.5), (13.0, 8.5)] {
                m.a(&[(5.5, y), (x1, y)]);
            }
        }
        "paste.text" => {
            m.clipboard();
            m.text(8.0, 10.2, 8.5, "A", a, true);
        }
        "paste.merge" => {
            m.clipboard();
            m.a(&[(5.3, 8.0), (6.8, 8.0), (8.3, 10.5), (10.9, 10.5)]);
            m.a(&[(5.3, 13.0), (6.8, 13.0), (8.3, 10.5)]);
            m.a(&[(9.7, 9.3), (10.9, 10.5), (9.7, 11.7)]);
        }
        "paste.special" => {
            m.clipboard();
            m.a(&[(8.0, 7.4), (8.0, 12.2)]);
            m.a(&[(5.9, 8.6), (10.1, 11.0)]);
            m.a(&[(10.1, 8.6), (5.9, 11.0)]);
        }
        // Find
        "find" => m.lens(),
        "find.advanced" => {
            m.lens();
            m.a(&[(5.0, 7.0), (9.0, 7.0)]);
            m.a(&[(7.0, 5.0), (7.0, 9.0)]);
        }
        "goto" => {
            m.l(&[(2.0, 8.0), (10.5, 8.0)]);
            m.l(&[(7.5, 4.8), (10.7, 8.0), (7.5, 11.2)]);
            m.a(&[(13.8, 3.0), (13.8, 13.0)]);
        }
        // Select
        "select.all" => {
            m.tint(1.5, 1.5, 14.5, 14.5);
            for (y, x1) in [(5.0, 12.0), (8.0, 12.0), (11.0, 9.5)] {
                m.l(&[(4.0, y), (x1, y)]);
            }
        }
        "select.paragraph" => {
            m.g(&[(2.0, 3.0), (14.0, 3.0)]);
            m.g(&[(2.0, 13.2), (10.0, 13.2)]);
            m.tint(1.5, 5.0, 14.5, 11.2);
            m.l(&[(3.0, 6.9), (13.0, 6.9)]);
            m.l(&[(3.0, 9.4), (10.5, 9.4)]);
        }
        "select.sentence" => {
            m.g(&[(2.0, 4.0), (14.0, 4.0)]);
            m.g(&[(11.5, 8.0), (14.0, 8.0)]);
            m.g(&[(2.0, 12.0), (9.0, 12.0)]);
            m.tint(1.5, 6.2, 10.0, 9.8);
            m.l(&[(3.0, 8.0), (8.5, 8.0)]);
        }
        "select.objects" => {
            m.dots((10.0, 4.5), (14.5, 4.5));
            m.dots((14.5, 4.5), (14.5, 14.5));
            m.dots((14.5, 14.5), (5.5, 14.5));
            // Two convex pieces: a concave arrow in one polygon would leave seams.
            pen.fill(&M::scaled(&[(3.0, 2.0), (3.0, 11.0), (10.4, 8.0)]), c);
            pen.fill(&M::scaled(&[(5.4, 8.9), (7.3, 12.7), (8.9, 12.0), (7.0, 8.2)]), c);
        }
        // Paragraph Tools
        "pt.split" => {
            m.l(&[(2.0, 3.5), (9.0, 3.5)]);
            m.l(&[(2.0, 12.5), (9.0, 12.5)]);
            m.a(&[(13.5, 5.5), (13.5, 8.0), (5.0, 8.0)]);
            m.a(&[(7.0, 6.0), (5.0, 8.0), (7.0, 10.0)]);
        }
        "pt.blankBetween" => {
            m.l(&[(2.0, 3.0), (12.0, 3.0)]);
            m.l(&[(2.0, 13.0), (12.0, 13.0)]);
            m.a(&[(7.0, 5.8), (7.0, 10.2)]);
            m.a(&[(4.8, 8.0), (9.2, 8.0)]);
        }
        "pt.separate" => {
            m.l(&[(2.0, 2.5), (14.0, 2.5)]);
            m.l(&[(2.0, 13.5), (14.0, 13.5)]);
            m.a(&[(8.0, 5.0), (8.0, 11.0)]);
            m.a(&[(6.2, 6.8), (8.0, 5.0), (9.8, 6.8)]);
            m.a(&[(6.2, 9.2), (8.0, 11.0), (9.8, 9.2)]);
        }
        "pt.removeBlank" => {
            m.l(&[(2.0, 3.0), (12.0, 3.0)]);
            m.l(&[(2.0, 13.0), (12.0, 13.0)]);
            m.cross(7.0, 8.0);
        }
        "pt.trimLeading" => {
            m.set_in();
            m.a(&[(5.5, 8.0), (1.5, 8.0)]);
            m.a(&[(3.2, 6.3), (1.5, 8.0), (3.2, 9.7)]);
        }
        "pt.extraSpaces" => {
            m.l(&[(1.5, 8.0), (4.0, 8.0)]);
            m.l(&[(12.0, 8.0), (14.5, 8.0)]);
            m.squeeze(8.0, 8.0);
        }
        "pt.spacesToIndent" => {
            m.set_in();
            m.a(&[(1.5, 8.0), (5.5, 8.0)]);
            m.a(&[(3.8, 6.3), (5.5, 8.0), (3.8, 9.7)]);
        }
        "pt.indentToSpaces" => {
            m.set_in();
            for y in [4.0, 8.0, 12.0] {
                for x in [2.0, 4.4] {
                    pen.fcircle(x * K, y * K, 0.8, a);
                }
            }
        }
        "pt.join" => {
            m.l(&[(2.0, 5.0), (9.0, 5.0)]);
            m.l(&[(2.0, 11.0), (9.0, 11.0)]);
            m.a(&[(10.8, 5.0), (12.3, 5.0), (12.3, 11.0), (10.8, 11.0)]);
            m.a(&[(12.3, 8.0), (14.5, 8.0)]);
        }
        "pt.removeBlank.all" => {
            m.page();
            m.cross(8.1, 9.2);
        }
        "pt.trimLeading.all" => {
            m.page();
            m.a(&[(10.2, 9.2), (6.0, 9.2)]);
            m.a(&[(7.6, 7.6), (6.0, 9.2), (7.6, 10.8)]);
        }
        "pt.extraSpaces.all" => {
            m.page();
            m.squeeze(8.1, 9.2);
        }
        _ => return false,
    }
    true
}

/// Every drop-down row icon's name, for the tests that draw them all.
#[cfg(test)]
pub(crate) const NAMES: [&str; 53] = [
    "mi.border.bottom",
    "mi.border.top",
    "mi.border.left",
    "mi.border.right",
    "mi.border.none",
    "mi.border.all",
    "mi.border.outside",
    "mi.border.inside",
    "mi.hline",
    "mi.shading",
    "mi.fx.fill",
    "mi.fx.outline",
    "mi.fx.shadow",
    "mi.fx.glow",
    "mi.fx.reflection",
    "mi.fx.hollow",
    "mi.fx.hardShadow",
    "mi.fx.smallCaps",
    "mi.fx.allCaps",
    "mi.fx.doubleStrike",
    "mi.shadow.none",
    "mi.shadow.offsetBottomRight",
    "mi.shadow.offsetBottom",
    "mi.shadow.offsetBottomLeft",
    "mi.shadow.offsetRight",
    "mi.shadow.offsetCenter",
    "mi.shadow.offsetLeft",
    "mi.shadow.offsetTopRight",
    "mi.shadow.offsetTop",
    "mi.shadow.offsetTopLeft",
    "mi.paste",
    "mi.paste.text",
    "mi.paste.merge",
    "mi.paste.special",
    "mi.find",
    "mi.find.advanced",
    "mi.goto",
    "mi.select.all",
    "mi.select.paragraph",
    "mi.select.sentence",
    "mi.select.objects",
    "mi.pt.split",
    "mi.pt.blankBetween",
    "mi.pt.separate",
    "mi.pt.removeBlank",
    "mi.pt.trimLeading",
    "mi.pt.extraSpaces",
    "mi.pt.spacesToIndent",
    "mi.pt.indentToSpaces",
    "mi.pt.join",
    "mi.pt.removeBlank.all",
    "mi.pt.trimLeading.all",
    "mi.pt.extraSpaces.all",
];
