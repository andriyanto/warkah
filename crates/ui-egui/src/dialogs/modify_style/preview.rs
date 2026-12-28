//! Modify Style's preview: paragraphs in the style as edited, between grey paragraphs in Normal,
//! laid out and drawn by the document's own layout and renderer, so the font, numbering, tab
//! leaders, borders, frame and text effects show as they will on the page.

use std::sync::Arc;

use egui::{Rect, Sense, Stroke, Ui, Vec2, pos2};
use warkah_doc::props::{NumRef, TextColor};
use warkah_doc::{Block, CharProps, Document, ParaProps, Paragraph, Rgb, StyleKind};

use super::{StyleForm, StylePage, Tokens, WordApp, semibold};

/// The preview is drawn at this fraction of its size on the page, as a zoomed-out page.
const ZOOM: f32 = 0.9;

/// The text of the grey paragraphs before and after: Word's preview shows them the same way.
fn grey(text: &str) -> Paragraph {
    Paragraph::with_text(text, CharProps { color: Some(TextColor::Rgb(Rgb(0xA6, 0xA6, 0xA6))), ..Default::default() })
}

/// The first text in the document in style `id` (up to 60 characters), for the sample.
fn sample_text(doc: &Document, id: &str) -> Option<String> {
    doc.body.iter().filter_map(|b| b.as_para()).find_map(|p| {
        let styled = p.props.style.as_deref() == Some(id) || p.runs.iter().any(|r| r.props.style.as_deref() == Some(id));
        let text: String = p.text.chars().filter(|c| !c.is_control() && *c != '\u{FFFC}').take(60).collect();
        (styled && !text.trim().is_empty()).then(|| text.trim().to_string())
    })
}

/// The document the preview lays out: the window's document's styles, with this one as edited
/// and its numbering as Numbering has it, and the sample paragraphs.
fn preview_document(doc: &Document, form: &StyleForm) -> (Document, Vec<Block>) {
    let mut base = Document::new();
    let mut sheet = form.sheet(doc);
    base.numbering = doc.numbering.clone();
    if form.numbering_changed {
        let num = match &form.numbering {
            Some(levels) => {
                Arc::make_mut(&mut base.numbering).try_add_levels(None, levels.clone()).ok().map(|num| NumRef { num, level: form.num_level })
            }
            None => {
                let inherited = form
                    .based_on
                    .as_ref()
                    .map(|b| sheet.resolve_para(&ParaProps { style: Some(b.clone()), ..Default::default() }).numbering.is_some_and(|n| n.num != 0))
                    .unwrap_or(false);
                inherited.then_some(NumRef { num: 0, level: 0 })
            }
        };
        if let Some(st) = sheet.get_mut(&form.id) {
            st.para.numbering = num;
        }
    }
    base.styles = Arc::new(sheet);
    let sample = sample_text(doc, &form.id).unwrap_or_else(|| form.name.clone());
    let before = tl!("Previous paragraph").to_string();
    let after = tl!("Following paragraph").to_string();
    let repeat = |s: &str, n: usize| vec![s; n].join(" ");
    let mut blocks = vec![Block::Para(grey(&repeat(&before, 6)))];
    if form.kind == StyleKind::Character {
        // A character style: a word in the style inside a grey sentence.
        let lead = format!("{} ", repeat(&before, 2));
        let mut p = grey(&format!("{lead}{sample} {}", repeat(&after, 3)));
        let a = lead.chars().count();
        let b = a + sample.chars().count();
        let id = form.id.clone();
        let _ = p.format(a, b, &|c| {
            c.style = Some(id.clone());
            c.color = None;
        });
        blocks.push(Block::Para(p));
    } else {
        let styled = |text: &str| Block::Para(Paragraph::with_text(text, CharProps::default()).styled(&form.id));
        match form.page {
            // Tab stops show with text at the first stop or two.
            StylePage::Tabs => {
                blocks.push(styled(&format!("{sample}\t12")));
                blocks.push(styled(&format!("{}\t\t34", tl!("Sample text"))));
            }
            _ => blocks.push(styled(&sample)),
        }
        blocks.push(Block::Para(grey(&repeat(&after, if form.page == StylePage::Frame { 24 } else { 8 }))));
        // A second one shows how numbering counts on.
        if form.page != StylePage::Tabs {
            blocks.push(styled(tl!("Sample text")));
        }
        blocks.push(Block::Para(grey(&repeat(&after, 8))));
    }
    (base, blocks)
}

/// The preview panel, `size` points.
pub(super) fn panel(app: &mut WordApp, ui: &mut Ui, form: &StyleForm, size: Vec2, t: &Tokens) {
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter_at(r);
    p.rect_filled(r, 6.0, t.panel);
    p.rect_stroke(r, 6.0, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
    p.text(pos2(r.min.x + 12.0, r.min.y + 10.0), egui::Align2::LEFT_TOP, tl!("Preview").to_uppercase(), semibold(11.0), t.accent_text);
    let page = Rect::from_min_max(pos2(r.min.x + 10.0, r.min.y + 32.0), pos2(r.max.x - 10.0, r.max.y - 10.0));
    p.rect(page, 3.0, crate::previews::preview_tint(t, false), Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
    let inner = page.shrink(6.0);
    if inner.width() < 20.0 || inner.height() < 20.0 {
        return;
    }
    let ppp = ui.ctx().pixels_per_point();
    let (w, h) = (inner.width() / ZOOM, inner.height() / ZOOM);
    let state =
        serde_json::to_string(&(&form.chr, &form.para, &form.based_on, &form.numbering, form.num_level, form.numbering_changed)).unwrap_or_default();
    let key = {
        use std::hash::{Hash, Hasher};
        let mut hs = std::collections::hash_map::DefaultHasher::new();
        (state, &form.id, form.page == StylePage::Tabs, form.page == StylePage::Frame, app.session.rev()).hash(&mut hs);
        format!("modifyStyle:{}:{w:.0}x{h:.0}:{ppp}", hs.finish())
    };
    let doc = &app.session.doc;
    let tex = app.previews.get_or(ui.ctx(), &key, || {
        let (base, blocks) = preview_document(doc, form);
        crate::previews::snippet_of(&base, blocks, w - 16.0, h - 8.0, ppp * ZOOM, 8.0)
    });
    match tex {
        Some(tex) => {
            let sz = tex.size_vec2() / ppp;
            let ir = Rect::from_min_size(inner.min, sz.min(inner.size()));
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2((ir.width() / sz.x).min(1.0), (ir.height() / sz.y).min(1.0)));
            p.with_clip_rect(inner).image(tex.id(), ir, uv, crate::previews::preview_tint(t, false));
        }
        None => {
            ui.ctx().request_repaint();
        }
    }
}
