//! Compress Pictures: bring pictures down to the resolution they are shown at, throw away what a
//! crop hides, and throw away the pictures corrections were made from.
//!
//! [`compress_plan`] says what a set of options would do, picture by picture, without changing
//! anything (the dialog shows it); [`compress`] does it. Both decide the same way ([`decide`]).
//! Nothing is ever enlarged, and a picture that can't be decoded (a metafile, an SVG, a broken
//! file) is left as it is.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::json;
use warkah_doc::para::InlineObject;

use super::picture::{original_of, stored};
use super::select::selected;
use crate::{CmdError, CmdResult, Session};

/// What Compress Pictures is asked to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompressOptions {
    /// Every picture in the document (false: the selected picture only).
    pub all: bool,
    /// Pixels per inch a picture is brought down to at the size it is shown; 0 keeps its pixels.
    pub ppi: u32,
    /// Cut the pixels a crop hides out of the picture.
    pub delete_cropped: bool,
    /// Throw away the picture a correction was made from (Reset Picture then has nothing to go
    /// back to).
    pub discard_originals: bool,
}

impl Default for CompressOptions {
    /// Word's: every picture, 220 ppi, cropped areas deleted. Originals are kept unless asked.
    fn default() -> Self {
        CompressOptions { all: true, ppi: 220, delete_cropped: true, discard_originals: false }
    }
}

/// One picture (one bitmap, however often it is shown) and what the options would do to it.
#[derive(Clone, Debug, PartialEq)]
pub struct PictureRow {
    pub media: String,
    /// The body block of its first use (none for a picture only in a header, footer or note).
    pub block: Option<usize>,
    /// Its pixels; none for a picture that can't be decoded.
    pub pixels: Option<(u32, u32)>,
    /// The size its first use shows, in points.
    pub shown: (f32, f32),
    /// Pixels per inch at that size, of the part a crop leaves.
    pub ppi: u32,
    pub bytes: u64,
    /// The pixels it would have, when it is resampled or cropped.
    pub new_pixels: Option<(u32, u32)>,
    /// Its size afterwards: an estimate for the plan, by pixel count.
    pub after_bytes: u64,
    pub resampled: bool,
    pub cropped: bool,
    /// The bytes of its original that would be thrown away.
    pub original_discarded: u64,
}

/// What a set of options would do to the document's pictures.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CompressPlan {
    /// Largest first.
    pub rows: Vec<PictureRow>,
    /// The pictures' bytes, originals included, now and afterwards.
    pub now: u64,
    pub after: u64,
    pub resampled: usize,
    /// Bitmaps already at or below the resolution asked for.
    pub small_enough: usize,
    pub cropped: usize,
    pub originals: usize,
}

/// One showing of a picture: its size in points and its crop.
type Use = (f32, f32, [f32; 4]);

fn uses_in(o: &InlineObject, out: &mut BTreeMap<String, Vec<Use>>) {
    match o {
        InlineObject::Image { media, w, h, crop, .. } => out.entry(media.clone()).or_default().push((*w, *h, *crop)),
        InlineObject::Group { children, .. } => children.iter().for_each(|c| uses_in(&c.obj, out)),
        _ => {}
    }
}

/// The part of a side a crop leaves (as the picture is drawn: never less than a twentieth).
fn left(lo: f32, hi: f32) -> f32 {
    (1.0 - warkah_geom::finite(lo).clamp(0.0, 1.0) - warkah_geom::finite(hi).clamp(0.0, 1.0)).max(0.05)
}

/// What happens to a picture of `natural` pixels shown as `uses`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Decision {
    /// The crop to cut out of the bitmap (every use shows the same part).
    crop: Option<[f32; 4]>,
    /// The size to resample to, after the crop.
    size: Option<(u32, u32)>,
}

fn decide(natural: (u32, u32), uses: &[Use], o: &CompressOptions) -> Decision {
    let Some(first) = uses.first() else { return Decision::default() };
    let same_crop = uses.iter().all(|u| u.2 == first.2);
    let crop = (o.delete_cropped && same_crop && first.2.iter().any(|c| *c > 0.0)).then_some(first.2);
    // The bitmap's size once the crop is cut out of it.
    let kept = match crop {
        Some(c) => (((natural.0 as f32 * left(c[0], c[2])).round() as u32).max(1), ((natural.1 as f32 * left(c[1], c[3])).round() as u32).max(1)),
        None => natural,
    };
    if o.ppi == 0 {
        return Decision { crop, size: None };
    }
    // The largest scale any use needs: its shown size at the resolution, over the pixels it shows.
    let mut scale = 0.0f32;
    for (w, h, c) in uses {
        let (vw, vh) = if crop.is_some() { (1.0, 1.0) } else { (left(c[0], c[2]), left(c[1], c[3])) };
        let need = (warkah_geom::finite(*w).max(0.0) / 72.0 * o.ppi as f32 / vw, warkah_geom::finite(*h).max(0.0) / 72.0 * o.ppi as f32 / vh);
        scale = scale.max(need.0 / kept.0 as f32).max(need.1 / kept.1 as f32);
    }
    let size =
        (scale > 0.0 && scale < 1.0).then(|| (((kept.0 as f32 * scale).round() as u32).max(1), ((kept.1 as f32 * scale).round() as u32).max(1)));
    // Not worth a re-encoding for a few pixels.
    let size = size.filter(|s| u64::from(s.0) * u64::from(s.1) * 10 <= u64::from(kept.0) * u64::from(kept.1) * 9);
    Decision { crop, size }
}

/// The pictures the options cover, by bitmap, with each one's uses.
fn covered(s: &Session, o: &CompressOptions) -> BTreeMap<String, Vec<Use>> {
    let mut uses = BTreeMap::new();
    if o.all {
        s.doc.each_object(&mut |obj| uses_in(obj, &mut uses));
    } else if let Some((_, obj)) = selected(s) {
        uses_in(&obj, &mut uses);
    }
    uses
}

/// What `o` would do, without doing it.
pub fn compress_plan(s: &Session, o: &CompressOptions) -> CompressPlan {
    let all_uses = covered(s, o);
    let mut first_block: BTreeMap<String, usize> = BTreeMap::new();
    s.doc.objects_in_reading_order_by_block(&mut |block, p, k| {
        let mut here = BTreeMap::new();
        if let Some(obj) = p.objects.get(k) {
            uses_in(obj, &mut here);
        }
        for media in here.into_keys() {
            first_block.entry(media).or_insert(block);
        }
        true
    });
    let mut plan = CompressPlan::default();
    let mut originals_seen = BTreeSet::new();
    for (media, uses) in &all_uses {
        let Some(bytes) = s.doc.media.get(media) else { continue };
        let size = bytes.len() as u64;
        let pixels = warkah_render::image_size(bytes);
        let first = uses.first().copied().unwrap_or((0.0, 0.0, [0.0; 4]));
        let mut row = PictureRow {
            media: media.clone(),
            block: first_block.get(media).copied(),
            pixels,
            shown: (first.0, first.1),
            ppi: 0,
            bytes: size,
            new_pixels: None,
            after_bytes: size,
            resampled: false,
            cropped: false,
            original_discarded: 0,
        };
        if let Some(natural) = pixels {
            let inches = warkah_geom::finite(first.0).max(1.0) / 72.0;
            row.ppi = (natural.0 as f32 * left(first.2[0], first.2[2]) / inches).round() as u32;
            let d = decide(natural, uses, o);
            row.cropped = d.crop.is_some();
            row.resampled = d.size.is_some();
            if row.cropped || row.resampled {
                let kept = match d.crop {
                    Some(c) => {
                        (((natural.0 as f32 * left(c[0], c[2])).round() as u32).max(1), ((natural.1 as f32 * left(c[1], c[3])).round() as u32).max(1))
                    }
                    None => natural,
                };
                let new = d.size.unwrap_or(kept);
                row.new_pixels = Some(new);
                let share = (u64::from(new.0) * u64::from(new.1)) as f64 / (u64::from(natural.0) * u64::from(natural.1)).max(1) as f64;
                row.after_bytes = ((size as f64 * share) as u64).max(1).min(size);
            } else if o.ppi > 0 {
                plan.small_enough += 1;
            }
        }
        // Its original is part of what the document carries, once however often it is shown.
        let original = original_of(s, media).filter(|orig| orig != media && !all_uses.contains_key(orig));
        let original_bytes = original
            .as_ref()
            .filter(|orig| originals_seen.insert((*orig).clone()))
            .and_then(|orig| s.doc.media.get(orig))
            .map_or(0, |b| b.len() as u64);
        if original.is_some() && o.discard_originals {
            row.original_discarded = original_bytes;
            plan.originals += 1;
        }
        plan.now += size + original_bytes;
        plan.after += row.after_bytes + if o.discard_originals { 0 } else { original_bytes };
        plan.resampled += usize::from(row.resampled);
        plan.cropped += usize::from(row.cropped);
        plan.rows.push(row);
    }
    plan.rows.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.media.cmp(&b.media)));
    plan
}

/// Whether `key` is named anywhere in the document but its media store: by a picture, a fill, a
/// page background, anything. (The document without its bytes, as text: every way a picture can
/// be named is in it.)
fn named(doc: &warkah_doc::Document, keys: &[String]) -> BTreeSet<String> {
    let mut bare = doc.clone();
    bare.media.clear();
    bare.passthrough.clear();
    bare.media_originals.clear();
    let text = serde_json::to_string(&bare).unwrap_or_default();
    keys.iter().filter(|k| text.contains(&format!("\"{k}\""))).cloned().collect()
}

/// Compress Pictures. What was done: `{"pictures", "resampled", "cropped", "originals", "before",
/// "after"}` (bytes).
pub fn compress(s: &mut Session, o: &CompressOptions) -> CmdResult {
    let uses = covered(s, o);
    if uses.is_empty() {
        return Err(CmdError::Disabled(if o.all { "the document has no pictures" } else { "select a picture first" }.into()));
    }
    let before: u64 = s.doc.media.values().map(|b| b.len() as u64).sum();
    let (mut resampled, mut cropped, mut originals) = (0usize, 0usize, 0usize);
    // Old media key → the key that replaces it, and whether its crop was cut out of it.
    let mut replaced: BTreeMap<String, (String, bool)> = BTreeMap::new();
    let mut retired: Vec<String> = Vec::new();
    for (media, uses) in &uses {
        let Some(bytes) = s.doc.media.get(media).cloned() else { continue };
        let original = original_of(s, media).filter(|orig| orig != media);
        let decision = warkah_render::image_size(&bytes).map(|natural| decide(natural, uses, o)).unwrap_or_default();
        let mut now = media.clone();
        if decision.crop.is_some() || decision.size.is_some() {
            // Within the budget pictures are drawn within, checked from the header first.
            let Ok(img) = warkah_geom::picture::decode(&bytes, warkah_geom::MAX_DECODED_BYTES) else { continue };
            let img = match decision.crop {
                Some(c) => {
                    let (w, h) = (img.width(), img.height());
                    let (x, y) = (
                        (w as f32 * warkah_geom::finite(c[0]).clamp(0.0, 1.0)).round() as u32,
                        (h as f32 * warkah_geom::finite(c[1]).clamp(0.0, 1.0)).round() as u32,
                    );
                    let (cw, ch) = (((w as f32 * left(c[0], c[2])).round() as u32).max(1), ((h as f32 * left(c[1], c[3])).round() as u32).max(1));
                    img.crop_imm(x.min(w.saturating_sub(1)), y.min(h.saturating_sub(1)), cw, ch)
                }
                None => img,
            };
            let img = match decision.size {
                Some((w, h)) => img.resize_exact(w, h, image::imageops::FilterType::Lanczos3),
                None => img,
            };
            let from = original.as_ref().and_then(|orig| s.doc.media.get(orig)).cloned().unwrap_or_else(|| bytes.clone());
            let (data, ext) = stored(&img, &from)?;
            // A re-encoding that came out larger (a small PNG of few colours) is not an improvement.
            if decision.crop.is_none() && data.len() >= bytes.len() {
                // Left as it is.
            } else {
                now = s.doc.add_media(data, ext);
                replaced.insert(media.clone(), (now.clone(), decision.crop.is_some()));
                retired.push(media.clone());
                resampled += usize::from(decision.size.is_some());
                cropped += usize::from(decision.crop.is_some());
            }
        }
        // The picture it was corrected from: thrown away, or handed on to the compressed picture.
        s.doc.media_originals.remove(media);
        s.originals.remove(media);
        match original {
            Some(orig) if o.discard_originals => {
                originals += 1;
                retired.push(orig);
            }
            Some(orig) => {
                s.doc.media_originals.insert(now.clone(), orig.clone());
                s.originals.insert(now.clone(), orig);
            }
            None => {}
        }
    }
    // Show the compressed pictures in place of the ones they were made from.
    let repoint = |obj: &mut InlineObject| repoint(obj, &replaced);
    if o.all {
        let wants = |obj: &InlineObject| matches!(obj, InlineObject::Image { .. } | InlineObject::Group { .. });
        s.doc.objects_mut(&wants, &mut |obj| repoint(obj));
    } else if let Some((pos, _)) = selected(s) {
        super::select::edit_obj(s, &pos, repoint)?;
    }
    // What nothing names any more leaves the document (a `.docx` never carried it; Warkah's own
    // file did). A picture that is still some other picture's original stays.
    let kept_as_original: BTreeSet<&String> = s.doc.media_originals.values().collect();
    let retired: Vec<String> = retired.into_iter().filter(|k| !kept_as_original.contains(k)).collect();
    let still = named(&s.doc, &retired);
    for key in retired.iter().filter(|k| !still.contains(*k)) {
        s.doc.media.remove(key);
    }
    let after: u64 = s.doc.media.values().map(|b| b.len() as u64).sum();
    Ok(json!({"pictures": uses.len(), "resampled": resampled, "cropped": cropped, "originals": originals, "before": before, "after": after}))
}

fn repoint(obj: &mut InlineObject, replaced: &BTreeMap<String, (String, bool)>) {
    match obj {
        InlineObject::Image { media, crop, .. } => {
            if let Some((now, cut)) = replaced.get(media) {
                *media = now.clone();
                if *cut {
                    *crop = [0.0; 4];
                }
            }
        }
        InlineObject::Group { children, .. } => children.iter_mut().for_each(|c| repoint(&mut c.obj, replaced)),
        _ => {}
    }
}
