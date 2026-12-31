//! A theme of the user's own while it is being made (the Theme Editor, themes roadmap stage 4):
//! the colours in their six groups, the colours that follow the accent, and the draft itself.
//!
//! A draft holds only what its maker picked. Every other colour is worked out: one of the
//! accent's followers from the accent, once an accent is picked; the rest from the base theme.
//! So picking one accent gives a whole theme, and a colour picked by hand stays as picked.

use std::collections::BTreeMap;

use egui::Color32;
use warkah_doc::Rgb;

use crate::theme::{COLOR_FIELDS, Tokens};
use crate::theme_file::{self, CustomTheme};

/// A colour as the editor shows it: its name in a theme file, its label, and where it is seen.
pub struct Entry {
    pub name: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
}

/// One of the editor's pages.
pub struct Group {
    pub title: &'static str,
    pub hint: &'static str,
    pub entries: &'static [Entry],
}

const fn e(name: &'static str, label: &'static str, hint: &'static str) -> Entry {
    Entry { name, label, hint }
}

/// Every colour a theme can set ([`COLOR_FIELDS`]), each once, in the editor's six groups
/// (`the_groups_hold_every_colour_once`).
pub const GROUPS: [Group; 6] = [
    Group {
        title: "Accent & selection",
        hint: "The colour of what is chosen, active or in focus",
        entries: &[
            e("accent", "Accent", "File tab, OK, slider"),
            e("accent_text", "Accent text", "Active tab, headings"),
            e("on_accent", "On accent", "Text on the accent"),
            e("checked", "Active button", "Bold when on, tiles"),
            e("selection", "Text selection", "Selected words"),
            e("hover", "Hover", "Under the pointer"),
            e("pressed", "Pressed", "While clicked"),
            e("nav", "Side menu", "File page, dialogs"),
            e("nav_selected", "Side menu item", "The chosen page"),
            e("nav_dim", "Side menu note", "Its second line"),
            e("heading", "Section heading", "Small headings"),
            e("menu_hover", "Menu hover", "Item under the pointer"),
        ],
    },
    Group {
        title: "Window & ribbon",
        hint: "The window's frame, the tabs and the ribbon",
        entries: &[
            e("header", "Header", "Title bars"),
            e("header_text", "Header text", "Titles"),
            e("header_text_dim", "Header text, dim", "Second-rank text"),
            e("header_text_disabled", "Header text, off", "Unavailable"),
            e("header_hover", "Header hover", "Under the pointer"),
            e("header_border", "Header outline", "Boxes on the header"),
            e("header_accent", "Header accent", "Marks on the header"),
            e("title_bar", "Title row", "Quick access, search"),
            e("tab_strip", "Tab strip", "Behind the tabs"),
            e("ribbon", "Ribbon", "Behind the buttons"),
            e("group_label", "Group label", "Clipboard, Font…"),
            e("status_bar", "Status bar", "Foot of the window"),
            e("panel", "Panel", "Side panes, bars"),
            e("border", "Border", "Thin rules"),
            e("border_strong", "Strong border", "Frames, menus"),
        ],
    },
    Group {
        title: "Text & icons",
        hint: "What you read on the interface",
        entries: &[
            e("text", "Text", "Labels, menus"),
            e("text_dim", "Dim text", "Hints, notes"),
            e("text_disabled", "Disabled text", "Unavailable"),
            e("text_faint", "Faint text", "Smallest notes"),
            e("label", "Field label", "Beside a box"),
            e("icon", "Icon", "Ribbon icons"),
        ],
    },
    Group {
        title: "Boxes & buttons",
        hint: "Where you type and what you click",
        entries: &[
            e("input", "Box", "Text boxes, lists"),
            e("input_border", "Box outline", "Around a box"),
            e("field_border", "Field outline", "In dialogs"),
            e("tile_border", "Tile outline", "Effect tiles"),
            e("menu", "Menu", "Drop-down menus"),
            e("rule_light", "Light rule", "Between sections"),
            e("placeholder", "Placeholder", "Bars for text"),
            e("preview_bg", "Preview", "Behind a preview"),
            e("close_hover", "Close, hover", "Under the pointer"),
            e("close_pressed", "Close, pressed", "While clicked"),
            e("on_close", "Close mark", "The mark on it"),
        ],
    },
    Group {
        title: "Document area",
        hint: "Around the page; the page itself stays white",
        entries: &[
            e("canvas", "Workspace", "Behind the page"),
            e("page_shadow", "Page shadow", "Around the page"),
            e("ruler", "Ruler", "Inside the margins"),
            e("ruler_margin", "Ruler margin", "Outside the margins"),
            e("ruler_tick", "Ruler marks", "Ticks and numbers"),
            e("handle", "Handle", "Picture corners"),
            e("handle_shadow", "Handle shadow", "Under a handle"),
            e("guide", "Guide", "Alignment lines"),
            e("equation_box", "Equation frame", "Around an equation"),
            e("crop_handle", "Crop handle", "While cropping"),
            e("crop_dim", "Crop shade", "The part cut away"),
        ],
    },
    Group {
        title: "Review & markup",
        hint: "Comments, changes and status colours",
        entries: &[
            e("balloon", "Balloon", "Comment cards"),
            e("markup_area", "Markup area", "Beside the page"),
            e("markup_edge", "Markup edge", "Its border"),
            e("resolved_text", "Resolved", "On a balloon"),
            e("blue", "Blue", "Links, information"),
            e("red", "Red", "Errors"),
            e("green", "Green", "Done"),
            e("orange", "Orange", "Warnings"),
        ],
    },
];

/// A colour to start a theme from: its name and its accent on a light base, as `#RRGGBB`.
pub const PRESETS: [(&str, &str); 5] =
    [("Muted teal", "#457679"), ("Steel blue", "#3F6C9B"), ("Maroon", "#8A4A4F"), ("Dusty purple", "#6B5B95"), ("Warkah green", "#5B7559")];

/// The accent a preset gives on a base: as written on a light one, lightened on a dark one
/// (a dark theme's accent is drawn on dark grey).
pub fn preset_accent(index: usize, dark: bool) -> Option<Color32> {
    let c = theme_file::parse_color(PRESETS.get(index)?.1)?;
    if !dark {
        return Some(c);
    }
    let (h, s, _) = hsl(c);
    Some(from_hsl(h, (s * 1.3).min(0.6), 0.68))
}

fn hsl(c: Color32) -> (f32, f32, f32) {
    crate::colors::to_hsl(Rgb(c.r(), c.g(), c.b()))
}

fn from_hsl(h: f32, s: f32, l: f32) -> Color32 {
    let Rgb(r, g, b) = crate::colors::from_hsl(h, s, l);
    Color32::from_rgb(r, g, b)
}

/// The colours that follow `accent` on a light or a dark base, by name: the accent's own hue,
/// at the lightness and strength the built-in theme of that base has each of them at. What is
/// not here doesn't follow the accent (greys, the status colours, a dark theme's header).
pub fn followers(accent: Color32, dark: bool) -> Vec<(&'static str, Color32)> {
    let (h, s, l) = hsl(accent);
    let at = |sat: f32, light: f32| from_hsl(h, sat.clamp(0.0, 1.0), light);
    if dark {
        let text = at(s, (l + 0.045).min(0.9));
        return vec![
            ("nav", at(s.min(0.35), 0.19)),
            ("accent_text", text),
            ("heading", text),
            ("checked", at(s.min(0.35), 0.22)),
            ("selection", Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 0x55)),
            ("on_accent", at((s * 1.4).min(0.5), 0.13)),
            ("header_accent", accent),
        ];
    }
    let ink = at((s * 1.25).min(0.6), l * 0.64);
    let tint = at((s * 1.3).min(0.6), 0.52);
    vec![
        ("nav", accent),
        ("accent_text", ink),
        ("nav_selected", ink),
        ("checked", at((s * 1.2).min(0.5), 0.88)),
        ("selection", Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), 0x60)),
        ("header", at(s.min(0.5), 0.68)),
        ("heading", at(s, l * 0.84)),
        ("nav_dim", at(s.min(0.4), 0.895)),
        ("preview_bg", at((s * 0.8).min(0.3), 0.936)),
        ("menu_hover", at(s.min(0.35), 0.949)),
        ("equation_box", at(s * 0.9, 0.53)),
        ("header_text", at((s * 1.3).min(0.6), 0.157)),
        ("header_text_dim", at((s * 1.3).min(0.6), 0.193)),
        ("header_text_disabled", at(s * 0.8, 0.455)),
        ("header_hover", at(s.min(0.5), 0.776)),
        ("header_border", at((s * 1.15).min(0.6), 0.29)),
        ("header_accent", ink),
    ]
}

/// Whether the colour `name` follows the accent on that base.
pub fn follows(name: &str, dark: bool) -> bool {
    // The names don't depend on the accent given.
    followers(Color32::GRAY, dark).iter().any(|(n, _)| *n == name)
}

/// Where a draft's colour comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Picked by hand.
    Picked,
    /// Worked out from the picked accent.
    Auto,
    /// The base theme's.
    Base,
}

/// A theme being made: its name, its base, and the colours picked by hand.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub name: String,
    pub dark: bool,
    picked: BTreeMap<&'static str, Color32>,
}

fn field(name: &str) -> Option<&'static crate::theme::ColorField> {
    COLOR_FIELDS.iter().find(|f| f.name == name)
}

impl Draft {
    /// A draft with nothing picked: the base theme under `name`.
    pub fn new(name: &str, dark: bool) -> Draft {
        Draft { name: name.to_string(), dark, picked: BTreeMap::new() }
    }

    pub fn base(&self) -> Tokens {
        if self.dark { Tokens::dark() } else { Tokens::light() }
    }

    /// The draft of a theme as kept: what differs from its base is picked, except a follower
    /// that is just what its accent gives.
    pub fn of(theme: &CustomTheme) -> Draft {
        let mut d = Draft::new(&theme.name, theme.palette.dark);
        let base = d.base();
        if theme.palette.accent != base.accent {
            d.picked.insert("accent", theme.palette.accent);
        }
        let auto = d.palette();
        for f in &COLOR_FIELDS {
            let c = (f.get)(&theme.palette);
            if c != (f.get)(&auto) {
                d.picked.insert(f.name, c);
            }
        }
        d
    }

    /// The draft as a theme: every colour worked out.
    pub fn theme(&self) -> CustomTheme {
        CustomTheme { name: self.name.clone(), palette: self.palette() }
    }

    /// Every colour of the draft: the base's, the picked accent's followers over it, and the
    /// picked colours over those.
    pub fn palette(&self) -> Tokens {
        let mut t = self.base();
        if let Some(accent) = self.picked.get("accent") {
            for (name, c) in followers(*accent, self.dark) {
                if let Some(f) = field(name) {
                    (f.set)(&mut t, c);
                }
            }
        }
        for (name, c) in &self.picked {
            if let Some(f) = field(name) {
                (f.set)(&mut t, *c);
            }
        }
        t
    }

    pub fn color(&self, name: &str) -> Option<Color32> {
        field(name).map(|f| (f.get)(&self.palette()))
    }

    pub fn source(&self, name: &str) -> Source {
        if self.picked.contains_key(name) {
            Source::Picked
        } else if self.picked.contains_key("accent") && follows(name, self.dark) {
            Source::Auto
        } else {
            Source::Base
        }
    }

    /// Pick `color` for `name` (a colour a theme can set; another name does nothing).
    pub fn pick(&mut self, name: &str, color: Color32) {
        if let Some(f) = field(name) {
            self.picked.insert(f.name, color);
        }
    }

    /// Give `name` back to the accent or the base.
    pub fn unpick(&mut self, name: &str) {
        self.picked.remove(name);
    }

    /// Start from `accent`: it is picked, and its followers follow it again. The base's own
    /// accent picks nothing, so the theme is its base once more.
    pub fn start_from(&mut self, accent: Color32) {
        let names: Vec<&'static str> = followers(accent, self.dark).into_iter().map(|(n, _)| n).collect();
        for n in names {
            self.picked.remove(n);
        }
        if accent == self.base().accent {
            self.picked.remove("accent");
        } else {
            self.picked.insert("accent", accent);
        }
    }

    /// Nothing picked: the base theme.
    pub fn reset(&mut self) {
        self.picked.clear();
    }

    /// Every colour that differs from the base's, picked or following the accent, by name, as
    /// theme-file text: what a theme file of the draft holds.
    pub fn colors(&self) -> BTreeMap<&'static str, String> {
        let (base, now) = (self.base(), self.palette());
        COLOR_FIELDS.iter().filter(|f| (f.get)(&now) != (f.get)(&base)).map(|f| (f.name, theme_file::color_text((f.get)(&now)))).collect()
    }

    /// The picked colours, by name, as theme-file text (`#RRGGBB` or `#RRGGBBAA`).
    pub fn picked(&self) -> BTreeMap<&'static str, String> {
        self.picked.iter().map(|(n, c)| (*n, theme_file::color_text(*c))).collect()
    }
}

/// A pair of a theme's colours that has to be told apart to be read: what is drawn (`fg`, or
/// white where the interface always draws white) on what (`bg`), and the least contrast.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Check {
    /// `None`: white, which the side menus' text always is.
    pub fg: Option<&'static str>,
    pub bg: &'static str,
    /// The least contrast ratio: 4.5 for text, 3 for icons and outlines (WCAG 2 AA).
    pub min: f32,
}

const fn check(fg: &'static str, bg: &'static str, min: f32) -> Check {
    Check { fg: Some(fg), bg, min }
}

/// What is checked on a light or a dark base. Every built-in theme passes all of it
/// (`the_built_in_themes_are_readable`).
pub fn checks(dark: bool) -> Vec<Check> {
    let mut list = vec![
        check("on_accent", "accent", 4.5),
        check("accent_text", "checked", 4.5),
        check("accent_text", "ribbon", 4.5),
        Check { fg: None, bg: "nav", min: 4.5 },
        // A side menu's second line: 3, not 4.5, because the built-in Light theme has it at
        // 4.2 and a warning must be about what the user changed.
        check("nav_dim", "nav", 3.0),
        check("heading", "panel", 4.5),
        check("text", "ribbon", 4.5),
        check("text", "panel", 4.5),
        check("text", "input", 4.5),
        check("text", "menu", 4.5),
        check("text", "title_bar", 4.5),
        check("text_dim", "panel", 4.5),
        check("text_dim", "status_bar", 4.5),
        check("group_label", "ribbon", 4.5),
        check("icon", "ribbon", 3.0),
        check("icon", "tab_strip", 3.0),
        check("input_border", "input", 3.0),
        check("on_close", "close_hover", 3.0),
        check("text", "balloon", 4.5),
        check("resolved_text", "balloon", 4.5),
    ];
    // A light theme's header has colours of its own; a dark one's holds the theme's text.
    list.push(if dark { check("text", "header", 4.5) } else { check("header_text", "header", 4.5) });
    list
}

/// A colour's label in the editor, and the group it is in.
pub fn entry(name: &str) -> Option<(usize, &'static Entry)> {
    GROUPS.iter().enumerate().find_map(|(i, g)| g.entries.iter().find(|e| e.name == name).map(|e| (i, e)))
}

fn linear(v: u8) -> f32 {
    let v = f32::from(v) / 255.0;
    if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn luminance(c: Color32) -> f32 {
    0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
}

/// `top` as it looks drawn over `under`: itself when it lets nothing show through.
fn over(top: Color32, under: Color32) -> Color32 {
    let [r, g, b, a] = top.to_srgba_unmultiplied();
    let a = f32::from(a) / 255.0;
    let mix = |t: u8, u: u8| (f32::from(t) * a + f32::from(u) * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(mix(r, under.r()), mix(g, under.g()), mix(b, under.b()))
}

/// The contrast ratio of `fg` drawn on `bg` (1 to 21, WCAG 2).
pub fn contrast(fg: Color32, bg: Color32) -> f32 {
    let (a, b) = (luminance(over(fg, bg)), luminance(bg));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `color` made lighter or darker, its hue kept, until it has contrast `min` with `other`: the
/// nearer of the two ways that gets there, or black or white when neither does.
fn readable(color: Color32, other: Color32, min: f32) -> Color32 {
    let (h, s, l) = hsl(over(color, other));
    let reach = |step: f32| {
        (1..=100).map(|n| (l + step * n as f32).clamp(0.0, 1.0)).map(|l| (l, from_hsl(h, s, l))).find(|(_, c)| contrast(*c, other) >= min)
    };
    match (reach(-0.01), reach(0.01)) {
        (Some((dl, darker)), Some((ll, lighter))) => {
            if (l - dl) <= (ll - l) {
                darker
            } else {
                lighter
            }
        }
        (Some((_, c)), None) | (None, Some((_, c))) => c,
        (None, None) => {
            if contrast(Color32::BLACK, other) >= contrast(Color32::WHITE, other) {
                Color32::BLACK
            } else {
                Color32::WHITE
            }
        }
    }
}

impl Draft {
    /// The contrast `check` has in the draft now.
    pub fn ratio(&self, check: &Check) -> f32 {
        let fg = check.fg.map_or(Some(Color32::WHITE), |n| self.color(n));
        match (fg, self.color(check.bg)) {
            (Some(fg), Some(bg)) => contrast(fg, bg),
            _ => 21.0,
        }
    }

    /// Every check with its contrast, those that fail first.
    pub fn readability(&self) -> Vec<(Check, f32)> {
        let mut all: Vec<(Check, f32)> = checks(self.dark).into_iter().map(|c| (c, self.ratio(&c))).collect();
        all.sort_by_key(|(c, r)| *r >= c.min);
        all
    }

    /// Make `check` pass: pick, for what is drawn (or for what it is drawn on, where that is
    /// always white), the nearest lighter or darker colour of its hue that can be read.
    pub fn fix(&mut self, check: &Check) {
        let Some(bg) = self.color(check.bg) else { return };
        match check.fg {
            Some(name) => {
                if let Some(fg) = self.color(name) {
                    self.pick(name, readable(fg, bg, check.min));
                }
            }
            None => self.pick(check.bg, readable(bg, Color32::WHITE, check.min)),
        }
    }
}

/// A name no theme in `taken` has: `wanted`, or it with a number.
pub fn free_name(wanted: &str, taken: &[String]) -> String {
    let has = |n: &str| taken.iter().any(|t| t.trim().to_lowercase() == n.to_lowercase());
    if !has(wanted) {
        return wanted.to_string();
    }
    (2..=999).map(|n| format!("{wanted} {n}")).find(|n| !has(n)).unwrap_or_else(|| wanted.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The editor shows every colour a theme can set, each once, and nothing else.
    #[test]
    fn the_groups_hold_every_colour_once() {
        let mut shown: Vec<&str> = GROUPS.iter().flat_map(|g| g.entries.iter().map(|e| e.name)).collect();
        let mut all: Vec<&str> = COLOR_FIELDS.iter().map(|f| f.name).collect();
        shown.sort_unstable();
        all.sort_unstable();
        assert_eq!(shown, all);
        // The followers are colours of a theme too.
        for dark in [false, true] {
            for (name, _) in followers(Color32::GRAY, dark) {
                assert!(field(name).is_some(), "{name}");
            }
        }
    }

    fn near(a: Color32, b: Color32, by: i32) -> bool {
        a.to_array().iter().zip(b.to_array()).all(|(x, y)| (i32::from(*x) - i32::from(y)).abs() <= by)
    }

    /// The followers of a built-in theme's accent are close to that theme's own colours: one
    /// picked accent gives a theme like the built-in ones.
    #[test]
    fn an_accent_gives_colours_like_the_built_in_themes() {
        for (name, t) in [("light", Tokens::light()), ("teal", Tokens::teal()), ("dark", Tokens::dark())] {
            for (follower, c) in followers(t.accent, t.dark) {
                let Some(f) = field(follower) else { panic!("{follower}") };
                let own = (f.get)(&t);
                assert!(near(c, own, 14), "{name} {follower}: {} for {}", theme_file::color_text(c), theme_file::color_text(own));
            }
        }
    }

    /// `docs/theme-file.md` is the format as it is: its example reads, and its tables name
    /// every colour of a theme with the editor's label and what follows the Accent.
    #[test]
    fn the_theme_file_page_matches_the_format() {
        // A Windows checkout may end the page's lines with CR LF.
        let page = &include_str!("../../../docs/theme-file.md").replace("\r\n", "\n");
        let example = page.split("```json").nth(1).and_then(|s| s.split("```").next()).unwrap();
        let theme = theme_file::parse(example).unwrap();
        assert_eq!(
            (theme.name.as_str(), theme.palette.dark, theme_file::color_text(theme.palette.accent)),
            ("Marun Kantor", false, "#8A4A4F".to_string())
        );
        assert_eq!(theme_file::color_text(theme.palette.selection), "#B5555D60");
        let mut rows = 0;
        for g in &GROUPS {
            assert!(page.contains(&format!("### {}\n\n{}.", g.title, g.hint)), "{}", g.title);
            for e in g.entries {
                let follows = [("L", follows(e.name, false)), ("D", follows(e.name, true))]
                    .iter()
                    .filter(|(_, f)| *f)
                    .map(|(m, _)| *m)
                    .collect::<Vec<_>>()
                    .join(" ");
                let row = format!("| `{}` | {} | {} | {follows} |", e.name, e.label, e.hint);
                assert!(page.contains(&row), "missing or out of date: {row}");
                rows += 1;
            }
        }
        assert_eq!(rows, COLOR_FIELDS.len());
        assert!(page.contains(&format!("all {}", COLOR_FIELDS.len())) && page.contains(&format!("\"warkahTheme\": {}", theme_file::FORMAT)));
    }

    /// Every built-in theme passes the readability check, so a warning in the editor is about
    /// what its user changed.
    #[test]
    fn the_built_in_themes_are_readable() {
        for (name, t) in Tokens::builtin() {
            let d = Draft::of(&CustomTheme { name: name.to_string(), palette: t });
            for (c, ratio) in d.readability() {
                assert!(ratio >= c.min, "{name}: {:?} on {} is {ratio:.2}, under {}", c.fg, c.bg, c.min);
            }
        }
        assert!((contrast(Color32::WHITE, Color32::BLACK) - 21.0).abs() < 0.01);
        // What lets the colour under it show is judged as it looks there.
        assert!(contrast(Color32::from_white_alpha(40), Color32::BLACK) < 2.0);
    }

    /// A pair too faint to read is found, listed first, and Fix picks a colour of the same hue
    /// that passes; where the text is always white, the colour under it is changed.
    #[test]
    fn a_faint_pair_is_found_and_fixed() {
        let mut d = Draft::new("Pucat", false);
        d.pick("group_label", Color32::from_rgb(0xB0, 0xB8, 0xC8));
        d.pick("accent", Color32::from_rgb(0xE8, 0xD0, 0x60));
        d.pick("nav", Color32::from_rgb(0xE8, 0xD0, 0x60));
        let found = d.readability();
        let failing: Vec<(Option<&str>, &str)> = found.iter().filter(|(c, r)| *r < c.min).map(|(c, _)| (c.fg, c.bg)).collect();
        assert!(
            failing.contains(&(Some("group_label"), "ribbon"))
                && failing.contains(&(None, "nav"))
                && failing.contains(&(Some("on_accent"), "accent")),
            "{failing:?}"
        );
        assert!(found[0].1 < found[0].0.min && found[found.len() - 1].1 >= found[found.len() - 1].0.min, "failing first");
        for (c, _) in found.iter().filter(|(c, r)| *r < c.min) {
            d.fix(c);
        }
        assert!(d.readability().iter().all(|(c, r)| *r >= c.min), "{:?}", d.readability());
        // The label kept its bluish hue; the side menu was darkened, the white text left alone.
        let (h, _, _) = hsl(d.palette().group_label);
        assert!((200.0..=240.0).contains(&h), "{h}");
        assert!(luminance(d.palette().nav) < luminance(Color32::from_rgb(0xE8, 0xD0, 0x60)));
        assert_eq!(entry("group_label").map(|(g, e)| (g, e.label)), Some((1, "Group label")));
    }

    /// A draft: one picked accent changes its followers, a colour picked by hand stays, a
    /// follower picked by hand goes back to following, and the theme it makes reads back as the
    /// same draft.
    #[test]
    fn a_draft_follows_its_accent_and_keeps_what_was_picked() {
        let mut d = Draft::new("Marun", false);
        assert_eq!(d.palette().accent, Tokens::light().accent);
        assert_eq!(d.source("accent_text"), Source::Base);
        let maroon = Color32::from_rgb(0x8A, 0x4A, 0x4F);
        d.start_from(maroon);
        let p = d.palette();
        assert_eq!((p.accent, p.nav), (maroon, maroon));
        assert_ne!(p.accent_text, Tokens::light().accent_text);
        assert_eq!((d.source("accent"), d.source("accent_text"), d.source("text")), (Source::Picked, Source::Auto, Source::Base));
        assert_eq!(p.text, Tokens::light().text, "greys are the base's");
        // Picked by hand: kept when the accent changes.
        let ink = Color32::from_rgb(0x10, 0x20, 0x30);
        d.pick("accent_text", ink);
        d.pick("accent", Color32::from_rgb(0x3F, 0x6C, 0x9B));
        assert_eq!((d.palette().accent_text, d.source("accent_text")), (ink, Source::Picked));
        d.unpick("accent_text");
        assert_eq!(d.source("accent_text"), Source::Auto);
        d.pick("no_such_colour", ink);
        d.pick("ribbon", Color32::from_rgb(0xFB, 0xF7, 0xF7));
        // Through a theme file and back.
        let theme = theme_file::parse(&theme_file::to_text(&d.theme())).unwrap();
        assert_eq!(Draft::of(&theme), d);
        // The base's own accent: the base again.
        d.unpick("ribbon");
        d.start_from(Tokens::light().accent);
        assert_eq!(d.picked().len(), 0);
        // A dark draft's accent is lighter, and so is a preset's.
        let dark = preset_accent(0, true).unwrap();
        assert!(hsl(dark).2 > hsl(preset_accent(0, false).unwrap()).2);
        assert!(preset_accent(9, false).is_none());
        assert_eq!(free_name("My theme", &["my theme".into(), "My theme 2".into()]), "My theme 3");
    }
}
