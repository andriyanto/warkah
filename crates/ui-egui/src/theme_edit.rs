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
