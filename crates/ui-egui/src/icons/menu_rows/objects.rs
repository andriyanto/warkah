//! The icons of the Table, Chart and Shape Format tabs' drop-down rows. Original artwork, drawn
//! in code like the rest of the set.

use super::M;
use super::insert::block;

fn rect(m: &M, x0: f32, y0: f32, x1: f32, y1: f32) {
    m.closed(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)]);
}

fn accent_rect(m: &M, x0: f32, y0: f32, x1: f32, y1: f32) {
    m.pen.closed(&M::scaled(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)]), m.pen.a);
}

fn ink_block(m: &M, x0: f32, y0: f32, x1: f32, y1: f32) {
    m.pen.frect(x0 * super::K, y0 * super::K, x1 * super::K, y1 * super::K, m.pen.c);
}

/// An arrow in the accent from `from` to `to` (along one axis).
fn arrow(m: &M, from: (f32, f32), to: (f32, f32)) {
    m.a(&[from, to]);
    let h = 1.5;
    let (dx, dy) = ((to.0 - from.0).signum(), (to.1 - from.1).signum());
    if from.1 == to.1 {
        m.a(&[(to.0 - dx * h, to.1 - h), to, (to.0 - dx * h, to.1 + h)]);
    } else {
        m.a(&[(to.0 - h, to.1 - dy * h), to, (to.0 + h, to.1 - dy * h)]);
    }
}

/// A table of three by three cells.
fn grid(m: &M) {
    rect(m, 2.0, 2.0, 14.0, 14.0);
    for v in [6.0, 10.0] {
        m.l(&[(2.0, v), (14.0, v)]);
        m.l(&[(v, 2.0), (v, 14.0)]);
    }
}

/// The part of the table a row is about: one cell, the middle column, the middle row, or all.
fn part(kind: &str) -> Option<(f32, f32, f32, f32)> {
    Some(match kind {
        "cell" | "cells" => (6.0, 6.0, 10.0, 10.0),
        "column" => (6.0, 2.0, 10.0, 14.0),
        "row" => (2.0, 6.0, 14.0, 10.0),
        "table" => (2.0, 2.0, 14.0, 14.0),
        _ => return None,
    })
}

fn table_select(m: &M, kind: &str) -> bool {
    let Some((x0, y0, x1, y1)) = part(kind) else { return false };
    m.tint(x0, y0, x1, y1);
    grid(m);
    accent_rect(m, x0, y0, x1, y1);
    true
}

fn table_delete(m: &M, kind: &str) -> bool {
    let Some((x0, y0, x1, y1)) = part(kind) else { return false };
    m.tint(x0, y0, x1, y1);
    grid(m);
    // Struck out, from corner to corner of the part.
    let inset = 1.0;
    m.a(&[(x0 + inset, y0 + inset), (x1 - inset, y1 - inset)]);
    m.a(&[(x1 - inset, y0 + inset), (x0 + inset, y1 - inset)]);
    true
}

fn autofit(m: &M, kind: &str) -> bool {
    rect(m, 2.0, 3.0, 14.0, 13.0);
    match kind {
        // The columns close on what is in them.
        "contents" => {
            m.l(&[(8.0, 3.0), (8.0, 13.0)]);
            arrow(m, (3.2, 8.0), (6.6, 8.0));
            arrow(m, (12.8, 8.0), (9.4, 8.0));
        }
        // The table reaches the margins.
        "window" => {
            m.l(&[(8.0, 3.0), (8.0, 5.5)]);
            m.l(&[(8.0, 10.5), (8.0, 13.0)]);
            arrow(m, (7.0, 8.0), (3.0, 8.0));
            arrow(m, (9.0, 8.0), (13.0, 8.0));
        }
        // The widths stay as they are.
        "fixed" => {
            m.l(&[(8.0, 3.0), (8.0, 13.0)]);
            m.a(&[(3.6, 8.0), (6.4, 8.0)]);
            m.a(&[(9.6, 8.0), (12.4, 8.0)]);
            m.a(&[(3.6, 6.6), (3.6, 9.4)]);
            m.a(&[(12.4, 6.6), (12.4, 9.4)]);
        }
        _ => return false,
    }
    true
}

/// A chart's bars on their axes, no higher than `top`.
fn bars(m: &M, top: f32) {
    m.l(&[(2.5, top - 1.0), (2.5, 13.5), (14.0, 13.5)]);
    for (x, share) in [(4.5, 0.45), (8.0, 1.0), (11.5, 0.65)] {
        rect(m, x, 13.5 - (13.5 - top) * share, x + 2.0, 13.5);
    }
}

fn chart_title(m: &M, kind: &str) -> bool {
    match kind {
        "none" => bars(m, 3.5),
        "above" => {
            block(m, 5.0, 1.5, 12.0, 3.3);
            bars(m, 6.5);
        }
        _ => return false,
    }
    true
}

/// A chart's plot area, and its legend's three keys on the side the row names.
fn legend(m: &M, kind: &str) -> bool {
    let (plot, keys): ((f32, f32, f32, f32), [(f32, f32); 3]) = match kind {
        "none" => ((2.0, 3.0, 14.0, 13.0), [(0.0, 0.0); 3]),
        "right" => ((2.0, 3.0, 10.0, 13.0), [(11.8, 4.5), (11.8, 7.2), (11.8, 9.9)]),
        "left" => ((6.0, 3.0, 14.0, 13.0), [(2.6, 4.5), (2.6, 7.2), (2.6, 9.9)]),
        "top" => ((2.0, 6.0, 14.0, 14.0), [(4.5, 2.3), (7.2, 2.3), (9.9, 2.3)]),
        "bottom" => ((2.0, 2.0, 14.0, 10.0), [(4.5, 12.1), (7.2, 12.1), (9.9, 12.1)]),
        _ => return false,
    };
    let (x0, y0, x1, y1) = plot;
    rect(m, x0, y0, x1, y1);
    // A line of the chart across the plot.
    let (w, h) = (x1 - x0, y1 - y0);
    m.l(&[(x0 + w * 0.15, y1 - h * 0.25), (x0 + w * 0.45, y0 + h * 0.4), (x0 + w * 0.65, y1 - h * 0.4), (x1 - w * 0.12, y0 + h * 0.22)]);
    if kind != "none" {
        for (x, y) in keys {
            block(m, x, y, x + 1.6, y + 1.6);
        }
    }
    true
}

fn data_labels(m: &M, kind: &str) -> bool {
    let cols = [(3.0, 8.5), (7.0, 5.5), (11.0, 10.0)];
    match kind {
        "none" => {
            for (x, top) in cols {
                rect(m, x, top, x + 2.5, 14.0);
            }
        }
        // Each bar's value above it.
        "show" => {
            for (x, top) in cols {
                rect(m, x, top, x + 2.5, 14.0);
                block(m, x + 0.3, top - 3.0, x + 2.2, top - 1.4);
            }
        }
        _ => return false,
    }
    true
}

/// Text in a shape, at its top, middle or bottom.
fn vertical_align(m: &M, kind: &str) -> bool {
    let y = match kind {
        "top" => 4.6,
        "middle" => 6.7,
        "bottom" => 8.8,
        _ => return false,
    };
    rect(m, 2.0, 2.0, 14.0, 14.0);
    m.a(&[(4.5, y), (11.5, y)]);
    m.a(&[(4.5, y + 2.6), (9.5, y + 2.6)]);
    true
}

fn canvas(m: &M, kind: &str) -> bool {
    match kind {
        // The canvas closes on what is drawn in it.
        "fit" => {
            m.tint(5.5, 5.5, 10.5, 10.5);
            rect(m, 4.0, 4.0, 12.0, 12.0);
            arrow(m, (0.8, 8.0), (3.0, 8.0));
            arrow(m, (15.2, 8.0), (13.0, 8.0));
        }
        // And gets room around it.
        "expand" => {
            m.tint(6.0, 6.0, 10.0, 10.0);
            rect(m, 2.0, 2.0, 14.0, 14.0);
            arrow(m, (5.4, 8.0), (3.0, 8.0));
            arrow(m, (10.6, 8.0), (13.0, 8.0));
        }
        // The drawing, larger or smaller.
        "scale" => {
            rect(m, 2.0, 7.0, 9.0, 14.0);
            m.dots((2.0, 2.0), (14.0, 2.0));
            m.dots((14.0, 2.0), (14.0, 14.0));
            m.a(&[(8.5, 7.5), (12.5, 3.5)]);
            m.a(&[(10.2, 3.5), (12.5, 3.5), (12.5, 5.8)]);
        }
        _ => return false,
    }
    true
}

/// Paints the row icon `name` (without its `mi.`); false when it is not one of these.
pub(super) fn paint(m: &M, name: &str) -> bool {
    if let Some(kind) = name.strip_prefix("tsel.") {
        return table_select(m, kind);
    }
    if let Some(kind) = name.strip_prefix("tdel.") {
        return table_delete(m, kind);
    }
    if let Some(kind) = name.strip_prefix("autofit.") {
        return autofit(m, kind);
    }
    if let Some(kind) = name.strip_prefix("chartTitle.") {
        return chart_title(m, kind);
    }
    if let Some(kind) = name.strip_prefix("legend.") {
        return legend(m, kind);
    }
    if let Some(kind) = name.strip_prefix("dataLabels.") {
        return data_labels(m, kind);
    }
    if let Some(kind) = name.strip_prefix("valign.") {
        return vertical_align(m, kind);
    }
    if let Some(kind) = name.strip_prefix("canvas.") {
        return canvas(m, kind);
    }
    match name {
        // Letters one under the other.
        "textDir.stacked" => {
            m.text(8.0, 4.4, 7.5, "a", m.pen.c, true);
            m.text(8.0, 11.4, 7.5, "b", m.pen.c, true);
            m.a(&[(13.0, 2.5), (13.0, 13.5)]);
        }
        // A fill that goes from one colour to another.
        "fill.gradient" => {
            m.tint(2.5, 2.5, 13.5, 13.5);
            block(m, 2.5, 2.5, 6.0, 13.5);
            rect(m, 2.5, 2.5, 13.5, 13.5);
        }
        // Lines, each heavier than the one above.
        "outline.weight" => {
            ink_block(m, 2.0, 3.6, 14.0, 4.3);
            ink_block(m, 2.0, 7.2, 14.0, 8.6);
            ink_block(m, 2.0, 11.0, 14.0, 13.4);
        }
        // An object whose edge fades.
        "fx.softEdges" => {
            m.tint(4.0, 4.0, 12.0, 12.0);
            m.dots((2.5, 2.5), (13.5, 2.5));
            m.dots((13.5, 2.5), (13.5, 13.5));
            m.dots((13.5, 13.5), (2.5, 13.5));
            m.dots((2.5, 13.5), (2.5, 2.5));
        }
        _ => return false,
    }
    true
}

/// Every one of these icons' names, for the tests that draw them all.
#[cfg(test)]
pub(crate) const NAMES: [&str; 30] = [
    "mi.tsel.cell",
    "mi.tsel.column",
    "mi.tsel.row",
    "mi.tsel.table",
    "mi.tdel.cells",
    "mi.tdel.column",
    "mi.tdel.row",
    "mi.tdel.table",
    "mi.autofit.contents",
    "mi.autofit.window",
    "mi.autofit.fixed",
    "mi.chartTitle.none",
    "mi.chartTitle.above",
    "mi.legend.none",
    "mi.legend.right",
    "mi.legend.top",
    "mi.legend.left",
    "mi.legend.bottom",
    "mi.dataLabels.none",
    "mi.dataLabels.show",
    "mi.valign.top",
    "mi.valign.middle",
    "mi.valign.bottom",
    "mi.textDir.stacked",
    "mi.canvas.fit",
    "mi.canvas.expand",
    "mi.canvas.scale",
    "mi.fill.gradient",
    "mi.outline.weight",
    "mi.fx.softEdges",
];
