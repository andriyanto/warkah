//! Click and Type: a double-click on an empty part of a page puts the caret there to type, as
//! in Word. Empty paragraphs are added down to the line clicked, and the paragraph is aligned
//! by where across the page the click was: at the left with a tab stop under the click, in the
//! middle centred, at the right aligned right.
//!
//! It only works where nothing is: on an empty paragraph's own line, or below the document's
//! last line. Anywhere else the answer is `{"typed": false}` and the caller does what a
//! double-click does otherwise (it selects the word).

use serde_json::{Value, json};
use warkah_doc::{Pos, StoryRef};

use crate::{CmdError, CmdResult, Selection, Session, p};

/// Most empty paragraphs one click adds: a page of the smallest lines.
const MAX_LINES: usize = 200;

/// Where across the text area a click is, as an alignment and, at the left, a tab stop.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Zone {
    /// At the left margin itself.
    Left,
    /// Left of the middle, or between the middle and the right: a tab stop this far in.
    Tab(f32),
    Center,
    Right,
}

fn zone(x: f32, left: f32, width: f32) -> Zone {
    let at = ((x - left) / width.max(1.0)).clamp(0.0, 1.0);
    if at >= 0.85 {
        Zone::Right
    } else if (0.4..=0.6).contains(&at) {
        Zone::Center
    } else if at <= 0.06 {
        Zone::Left
    } else {
        // A stop on a quarter of a point, so that two clicks a hair apart make one stop.
        Zone::Tab(((x - left) * 4.0).round() / 4.0)
    }
}

pub(super) fn click_and_type(s: &mut Session, v: &Value) -> CmdResult {
    let (Some(page), Some(x), Some(y)) = (p::u64(v, "page"), p::f32(v, "x"), p::f32(v, "y")) else {
        return Err(CmdError::Params("`page`, `x` and `y` required".into()));
    };
    let page = usize::try_from(page).unwrap_or(usize::MAX);
    let not_here = || Ok(json!({"typed": false}));
    if !(x.is_finite() && y.is_finite()) || s.view.mode != warkah_layout::ViewMode::Print {
        return not_here();
    }
    let layout = s.layout();
    let Some(area) = layout.pages.get(page).map(|p| p.body) else { return not_here() };
    // Inside the text area only: the margins belong to the header, the footer and the ruler.
    if y < area.y || y > area.y + area.h || x < area.x - 2.0 || x > area.x + area.w + 2.0 {
        return not_here();
    }
    let Some(pos) = layout.hit(page, x, y, StoryRef::Body) else { return not_here() };
    let Some(caret) = layout.caret_on(&pos, page).filter(|c| c.page == page) else { return not_here() };
    let Some(para) = s.doc.para_at(&pos) else { return not_here() };
    // Top-level paragraphs only: a table cell or a text box has its own edges.
    let [block] = pos.path.0.as_slice() else { return not_here() };
    let empty = para.text.is_empty();
    let last = *block as usize + 1 == s.doc.body.len();
    let on_line = y >= caret.top - 2.0 && y <= caret.top + caret.height + 2.0;
    let below = y > caret.top + caret.height + 2.0;
    if !((empty && on_line) || (last && below)) {
        return not_here();
    }
    // The commands below each record an undo step after this command's own: one click is one.
    let mark = s.undo_mark().saturating_sub(1);
    if below {
        // From the end of the document, a paragraph a line until the one clicked.
        let end = s.doc.end_of(StoryRef::Body);
        s.sel = Selection::caret(end);
        s.run("text.newParagraph", &json!({}))?;
        let first = s.layout().caret_on(&s.sel.focus, page).filter(|c| c.page == page);
        let Some(first) = first else {
            // The new line went to the next page: there was no room under the text.
            s.run("text.backspace", &json!({})).ok();
            s.merge_undo_since(mark);
            return not_here();
        };
        // The lines that fit between the new one and the click, and above the text area's foot.
        let pitch = (first.top - caret.top).max(first.height).max(1.0);
        let lowest = area.y + area.h - first.height;
        let more = ((y.min(lowest) - first.top) / pitch).floor().max(0.0) as usize;
        for _ in 0..more.min(MAX_LINES) {
            s.run("text.newParagraph", &json!({}))?;
        }
        // One too many, by a paragraph's spacing: back onto the page.
        for _ in 0..3 {
            if s.layout().caret_on(&s.sel.focus, page).is_some_and(|c| c.page == page) {
                break;
            }
            s.run("text.backspace", &json!({})).ok();
        }
    } else {
        s.sel = Selection::caret(Pos { off: 0, ..pos });
    }
    match zone(x, area.x, area.w) {
        Zone::Left => {
            s.run("para.align", &json!({"value": "left"}))?;
        }
        Zone::Center => {
            s.run("para.align", &json!({"value": "center"}))?;
        }
        Zone::Right => {
            s.run("para.align", &json!({"value": "right"}))?;
        }
        Zone::Tab(at) => {
            s.run("para.align", &json!({"value": "left"}))?;
            s.run("para.tabs", &json!({"set": [{"pos": at}]}))?;
            s.run("text.insert", &json!({"text": "\t", "raw": true}))?;
        }
    }
    s.merge_undo_since(mark);
    s.page_hint = page;
    Ok(json!({"typed": true}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_zone_is_where_across_the_text_the_click_was() {
        assert_eq!(zone(72.0, 72.0, 400.0), Zone::Left);
        assert_eq!(zone(80.0, 72.0, 400.0), Zone::Left, "a click just inside the margin is the margin");
        assert_eq!(zone(172.1, 72.0, 400.0), Zone::Tab(100.0));
        assert_eq!(zone(272.0, 72.0, 400.0), Zone::Center);
        assert_eq!(zone(250.0, 72.0, 400.0), Zone::Center);
        assert_eq!(zone(372.0, 72.0, 400.0), Zone::Tab(300.0), "between the middle and the right edge");
        assert_eq!(zone(460.0, 72.0, 400.0), Zone::Right);
        assert_eq!(zone(9000.0, 72.0, 400.0), Zone::Right);
    }
}
