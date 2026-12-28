//! Font › OpenType (`w14:numForm`, `w14:numSpacing`, `w14:stylisticSets`, `w14:cntxtAlts`):
//! the features a run asks for reach the shaper; what it leaves alone stays the font's own.

use crate::*;
use warkah_doc::Pos;
use warkah_doc::props::{CharProps, NumForm, NumSpacing};

/// A bundled font with old-style (`onum`) and proportional (`pnum`) figures and two stylistic
/// sets (`ss01`: Bulgarian Cyrillic forms, `ss02`: the Serbian be), so the tests don't depend on
/// the installed fonts.
const FONT: &str = "Source Serif 4";

/// The glyph ids `text` is drawn with in [`FONT`], formatted `f` on top.
fn glyphs(text: &str, f: impl Fn(&mut CharProps)) -> Vec<u32> {
    crate::test_fonts();
    let mut d = Document::from_text(text);
    let end = d.body.first().and_then(|b| b.as_para()).map_or(0, |p| p.text.len());
    let _ = d.format_range(&Pos::body(0, 0), &Pos::body(0, end), &|c| {
        c.font = Some(FONT.into());
        f(c);
    });
    let l = layout(&d, &mut LayoutCache::new(), &LayoutOptions::default());
    for p in &l.pages {
        for it in &p.items {
            if let Placed::Lines { para, .. } = it {
                return para.glyphs.iter().map(|g| g.gid).collect();
            }
        }
    }
    Vec::new()
}

#[test]
fn number_forms_and_spacing_change_the_figures() {
    let plain = glyphs("2026", |_| {});
    assert_eq!(plain.len(), 4);
    let old = glyphs("2026", |c| c.num_form = Some(NumForm::OldStyle));
    assert_ne!(old, plain, "old-style figures");
    let proportional = glyphs("2026", |c| c.num_spacing = Some(NumSpacing::Proportional));
    assert_ne!(proportional, plain, "proportional figures");
    // Default is the font's own: the same as saying nothing.
    assert_eq!(glyphs("2026", |c| c.num_form = Some(NumForm::Default)), plain);
    assert_eq!(glyphs("2026", |c| c.num_spacing = Some(NumSpacing::Default)), plain);
}

#[test]
fn stylistic_sets_switch_their_alternates_on() {
    let plain = glyphs("ИЛб", |_| {});
    let set1 = glyphs("ИЛб", |c| c.stylistic_sets = Some(1));
    assert_ne!(set1.get(..2), plain.get(..2), "set 1: the Bulgarian forms of И and Л");
    assert_eq!(set1.get(2), plain.get(2), "set 1 leaves б");
    let set2 = glyphs("ИЛб", |c| c.stylistic_sets = Some(1 << 1));
    assert_eq!(set2.get(..2), plain.get(..2));
    assert_ne!(set2.get(2), plain.get(2), "set 2: the Serbian б");
    // Sets past 20 aren't sets: nothing changes.
    assert_eq!(glyphs("ИЛб", |c| c.stylistic_sets = Some(1 << 25)), plain);
}

/// The features a run's OpenType settings add, after kerning and ligatures.
#[test]
fn contextual_alternates_and_sets_become_features() {
    use warkah_doc::resolve::ResolvedChar;
    let rc = |c: CharProps| warkah_doc::StyleSheet::builtin().resolve_char(None, &c);
    let tags = |r: &ResolvedChar, calt: bool| {
        let mut out = Vec::new();
        crate::para::chars::opentype_features(r, calt, &mut out);
        out.iter().map(|f| (f.tag.to_string(), f.value)).collect::<Vec<_>>()
    };
    assert!(tags(&rc(CharProps::default()), true).is_empty(), "nothing asked, nothing added");
    let all = rc(CharProps {
        num_form: Some(NumForm::Lining),
        num_spacing: Some(NumSpacing::Tabular),
        stylistic_sets: Some((1 << 0) | (1 << 19)),
        contextual_alternates: Some(false),
        ..Default::default()
    });
    assert_eq!(tags(&all, true), [("lnum", 1), ("tnum", 1), ("ss01", 1), ("ss20", 1), ("calt", 0)].map(|(t, v)| (t.to_string(), v)).to_vec());
    assert!(tags(&all, false).iter().all(|(t, _)| t != "calt"), "left to the shaper where it doesn't apply");
}
