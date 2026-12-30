//! Themes of the user's own (themes roadmap, stage 3): the theme file, and the folder of them in
//! the settings folder.
//!
//! A theme file (`*.warkah-theme`) is a small JSON text:
//!
//! ```json
//! {"warkahTheme": 1, "name": "Teal Kantor", "base": "light", "colors": {"accent": "#457679"}}
//! ```
//!
//! `base` is the built-in palette it starts from (`light` or `dark`); `colors` names the colours
//! it changes ([`crate::theme::COLOR_FIELDS`]), as `#RRGGBB` or `#RRGGBBAA`. A colour it doesn't
//! name is the base's, so a file written before a colour existed still reads; a name this
//! version doesn't know is skipped, so a newer file reads too. It holds colours only.
//!
//! A file comes from anywhere (it is made to be shared), so it is read as hostile input: its
//! size is bounded, a wrong colour or shape is an error that says what is wrong, and nothing in
//! it is run or used as a path.

use std::path::{Path, PathBuf};

use egui::Color32;
use serde_json::{Map, Value, json};

use crate::theme::{COLOR_FIELDS, Tokens};

/// The extension of a theme file, without the dot.
pub const EXTENSION: &str = "warkah-theme";
/// The version of the format this build writes, and the newest it reads.
pub const FORMAT: u64 = 1;
/// The most a theme file may hold. A whole palette is under 3 KB.
const MAX_BYTES: u64 = 64 * 1024;
/// The longest name of a theme, in characters.
pub const MAX_NAME: usize = 60;
/// The most theme files read from the folder; the rest are not listed.
const MAX_THEMES: usize = 200;

/// A theme of the user's own: its name and its palette (whose `dark` says its base).
#[derive(Clone, Debug)]
pub struct CustomTheme {
    pub name: String,
    pub palette: Tokens,
}

fn base(dark: bool) -> Tokens {
    if dark { Tokens::dark() } else { Tokens::light() }
}

/// `#RRGGBB` or `#RRGGBBAA` (any case) as a colour.
pub fn parse_color(text: &str) -> Option<Color32> {
    let hex = text.trim().strip_prefix('#')?;
    if !hex.is_ascii() || !(hex.len() == 6 || hex.len() == 8) {
        return None;
    }
    let byte = |i: usize| hex.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok());
    let (r, g, b) = (byte(0)?, byte(2)?, byte(4)?);
    let a = if hex.len() == 8 { byte(6)? } else { 255 };
    Some(Color32::from_rgba_unmultiplied(r, g, b, a))
}

/// A colour as `#RRGGBB`, or `#RRGGBBAA` when it is not opaque.
pub fn color_text(c: Color32) -> String {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    if a == 255 { format!("#{r:02X}{g:02X}{b:02X}") } else { format!("#{r:02X}{g:02X}{b:02X}{a:02X}") }
}

/// A theme's name as given, if it can be one: trimmed, one to [`MAX_NAME`] characters, none of
/// them a control character.
pub fn valid_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("a theme needs a name".into());
    }
    if name.chars().count() > MAX_NAME {
        return Err(format!("a theme's name is at most {MAX_NAME} characters"));
    }
    if name.chars().any(char::is_control) {
        return Err("a theme's name can't hold control characters".into());
    }
    Ok(name.to_string())
}

/// Read a theme from the text of a theme file.
pub fn parse(text: &str) -> Result<CustomTheme, String> {
    if text.len() as u64 > MAX_BYTES {
        return Err("the theme file is too large".into());
    }
    let value: Value = serde_json::from_str(text).map_err(|e| format!("not a theme file: {e}"))?;
    let root = value.as_object().ok_or("not a theme file: it is not a JSON object")?;
    match root.get("warkahTheme").and_then(Value::as_u64) {
        Some(v) if (1..=FORMAT).contains(&v) => {}
        Some(v) => return Err(format!("this theme file is of a newer format ({v}); this Warkah reads up to {FORMAT}")),
        None => return Err("not a theme file: it has no \"warkahTheme\" version".into()),
    }
    let name = valid_name(root.get("name").and_then(Value::as_str).ok_or("the theme file has no name")?)?;
    let dark = match root.get("base").and_then(Value::as_str) {
        Some("light") => false,
        Some("dark") => true,
        _ => return Err("the theme file's \"base\" must be \"light\" or \"dark\"".into()),
    };
    let mut palette = base(dark);
    if let Some(colors) = root.get("colors") {
        let colors = colors.as_object().ok_or("the theme file's \"colors\" must be an object")?;
        for field in &COLOR_FIELDS {
            // A name this build doesn't know is left alone; one it knows must be a colour.
            if let Some(v) = colors.get(field.name) {
                let c = v.as_str().and_then(parse_color).ok_or_else(|| format!("the colour \"{}\" must be like \"#457679\"", field.name))?;
                (field.set)(&mut palette, c);
            }
        }
    }
    Ok(CustomTheme { name, palette })
}

/// The text of a theme file for `theme`: the colours that differ from its base.
pub fn to_text(theme: &CustomTheme) -> String {
    let from = base(theme.palette.dark);
    let mut colors = Map::new();
    for field in &COLOR_FIELDS {
        let c = (field.get)(&theme.palette);
        if c != (field.get)(&from) {
            colors.insert(field.name.to_string(), Value::String(color_text(c)));
        }
    }
    let root = json!({
        "warkahTheme": FORMAT,
        "name": theme.name,
        "base": if theme.palette.dark { "dark" } else { "light" },
        "colors": colors,
    });
    let mut text = serde_json::to_string_pretty(&root).unwrap_or_default();
    text.push('\n');
    text
}

/// Read the theme file at `path`; the error names the file.
pub fn read(path: &Path) -> Result<CustomTheme, String> {
    let named = |e: String| format!("{}: {e}", path.display());
    let size = std::fs::metadata(path).map_err(|e| named(e.to_string()))?.len();
    if size > MAX_BYTES {
        return Err(named("the theme file is too large".into()));
    }
    let text = std::fs::read_to_string(path).map_err(|e| named(e.to_string()))?;
    parse(&text).map_err(named)
}

/// The file name a theme called `name` is kept under: its letters, digits, spaces, `-` and `_`
/// (anything else becomes `_`), so a name is never a path.
fn file_name(name: &str) -> String {
    let stem: String = name.trim().chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') { c } else { '_' }).collect();
    let stem = stem.trim();
    format!("{}.{EXTENSION}", if stem.is_empty() { "theme" } else { stem })
}

pub fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// The themes in `dir` with the file each is in, by name, and how many files there could not
/// be read. A second file with a name already listed is not listed.
pub fn list_files(dir: &Path) -> (Vec<(CustomTheme, PathBuf)>, usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (Vec::new(), 0);
    };
    let mut paths: Vec<PathBuf> =
        entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION)) && p.is_file()).collect();
    paths.sort();
    paths.truncate(MAX_THEMES);
    let (mut themes, mut skipped): (Vec<(CustomTheme, PathBuf)>, usize) = (Vec::new(), 0);
    for path in paths {
        match read(&path) {
            Ok(theme) if !themes.iter().any(|(t, _)| same_name(&t.name, &theme.name)) => themes.push((theme, path)),
            Ok(_) => {}
            Err(e) => {
                log::warn!("theme not listed: {e}");
                skipped += 1;
            }
        }
    }
    themes.sort_by_key(|(t, _)| t.name.to_lowercase());
    (themes, skipped)
}

/// The themes in `dir`, by name.
pub fn list(dir: &Path) -> Vec<CustomTheme> {
    list_files(dir).0.into_iter().map(|(t, _)| t).collect()
}

/// Keep `theme` in `dir`, in place of the theme of that name there if there is one. Returns
/// its file.
pub fn save(dir: &Path, theme: &CustomTheme) -> Result<PathBuf, String> {
    let name = valid_name(&theme.name)?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let (existing, _) = list_files(dir);
    let path = match existing.into_iter().find(|(t, _)| same_name(&t.name, &name)) {
        Some((_, path)) => path,
        None => {
            // A file name no other theme has: two names can differ only in what a file name drops.
            let first = file_name(&name);
            let stem = first.strip_suffix(&format!(".{EXTENSION}")).unwrap_or(&first).to_string();
            (1..=999)
                .map(|n| if n == 1 { dir.join(&first) } else { dir.join(format!("{stem} ({n}).{EXTENSION}")) })
                .find(|p| !p.exists())
                .ok_or("too many themes of that name")?
        }
    };
    let theme = CustomTheme { name, palette: theme.palette };
    std::fs::write(&path, to_text(&theme)).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

/// Import the theme file at `from` into `dir`: under its own name, or that name with a number
/// when a theme there has it (a theme there is never replaced). Returns the theme as kept.
pub fn import(dir: &Path, from: &Path) -> Result<CustomTheme, String> {
    let mut theme = read(from)?;
    let existing = list(dir);
    let taken = |name: &str| existing.iter().any(|t| same_name(&t.name, name));
    if taken(&theme.name) {
        let base: String = theme.name.chars().take(MAX_NAME - 6).collect();
        theme.name = (2..=999).map(|n| format!("{base} ({n})")).find(|n| !taken(n)).ok_or("too many themes of that name")?;
    }
    save(dir, &theme)?;
    Ok(theme)
}

/// Write `theme` as a theme file at `to`, for someone else to import.
pub fn export(theme: &CustomTheme, to: &Path) -> Result<(), String> {
    std::fs::write(to, to_text(theme)).map_err(|e| format!("{}: {e}", to.display()))
}

/// Take the theme called `name` out of `dir`. Whether there was one.
pub fn delete(dir: &Path, name: &str) -> Result<bool, String> {
    let (existing, _) = list_files(dir);
    match existing.into_iter().find(|(t, _)| same_name(&t.name, name)) {
        Some((_, path)) => std::fs::remove_file(&path).map(|()| true).map_err(|e| format!("{}: {e}", path.display())),
        None => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("warkah-theme-test-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A theme file names what it changes: the rest is its base's, light or dark. Written out
    /// and read back it is the same palette, in every colour a theme can set.
    #[test]
    fn a_theme_file_changes_its_base_and_round_trips() {
        let t = parse(r##"{"warkahTheme":1,"name":" Teal Kantor ","base":"light","colors":{"accent":"#457679","selection":"#67a7aa60","header_text":"#1B3133"}}"##).unwrap();
        assert_eq!(t.name, "Teal Kantor");
        let light = Tokens::light();
        assert_eq!(t.palette.accent, Color32::from_rgb(0x45, 0x76, 0x79));
        assert_eq!(t.palette.selection, Color32::from_rgba_unmultiplied(0x67, 0xA7, 0xAA, 0x60));
        assert_eq!(t.palette.header_ink.text, Color32::from_rgb(0x1B, 0x31, 0x33));
        assert_eq!((t.palette.dark, t.palette.ribbon, t.palette.text), (false, light.ribbon, light.text));
        let text = to_text(&t);
        assert!(text.contains("\"accent\": \"#457679\"") && !text.contains("ribbon"), "only what differs: {text}");
        let again = parse(&text).unwrap();
        for f in &COLOR_FIELDS {
            assert_eq!((f.get)(&again.palette), (f.get)(&t.palette), "{}", f.name);
        }
        // Muted Teal as a file: every colour of it comes back.
        let teal = CustomTheme { name: "Teal".into(), palette: Tokens::teal() };
        let back = parse(&to_text(&teal)).unwrap();
        for f in &COLOR_FIELDS {
            assert_eq!((f.get)(&back.palette), (f.get)(&teal.palette), "{}", f.name);
        }
        let dark = parse(r##"{"warkahTheme":1,"name":"Malam","base":"dark"}"##).unwrap();
        assert!(dark.palette.dark && dark.palette.ribbon == Tokens::dark().ribbon);
        assert!(to_text(&dark).contains("\"base\": \"dark\""));
    }

    /// What is not a theme's can't be set by a file, and a name from a newer Warkah is skipped.
    #[test]
    fn a_theme_file_cannot_set_what_is_not_a_themes() {
        let t = parse(r##"{"warkahTheme":1,"name":"X","base":"light","colors":{"find_highlight":"#000000","author_colors":"#000000","dark":"#000000","a_colour_of_2028":"#123456"}}"##).unwrap();
        let light = Tokens::light();
        assert_eq!((t.palette.find_highlight, t.palette.author_colors, t.palette.dark), (light.find_highlight, light.author_colors, false));
        assert!(COLOR_FIELDS.iter().all(|f| !matches!(f.name, "find_highlight" | "author_colors" | "leader_colors")));
        let mut names: Vec<&str> = COLOR_FIELDS.iter().map(|f| f.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), COLOR_FIELDS.len(), "every colour has its own name");
    }

    /// A file from anywhere: junk, a wrong shape, a bad colour, a missing or too-new version, a
    /// bad name and an oversized file are errors that say why, never a panic.
    #[test]
    fn hostile_theme_files_are_refused() {
        let big = format!(r##"{{"warkahTheme":1,"name":"X","base":"light","pad":"{}"}}"##, "x".repeat(70_000));
        let long = format!(r##"{{"warkahTheme":1,"name":"{}","base":"light"}}"##, "n".repeat(61));
        let cases: [(&str, &str); 12] = [
            ("", "not a theme file"),
            ("[1,2]", "not a JSON object"),
            (r##"{"name":"X","base":"light"}"##, "no \"warkahTheme\""),
            (r##"{"warkahTheme":2,"name":"X","base":"light"}"##, "newer format"),
            (r##"{"warkahTheme":1,"base":"light"}"##, "no name"),
            (r##"{"warkahTheme":1,"name":"  ","base":"light"}"##, "needs a name"),
            (r##"{"warkahTheme":1,"name":"a\u0007b","base":"light"}"##, "control characters"),
            (r##"{"warkahTheme":1,"name":"X","base":"sepia"}"##, "\"base\""),
            (r##"{"warkahTheme":1,"name":"X","base":"light","colors":[]}"##, "\"colors\""),
            (r##"{"warkahTheme":1,"name":"X","base":"light","colors":{"accent":"teal"}}"##, "\"accent\""),
            (&long, "at most 60"),
            (&big, "too large"),
        ];
        for (text, why) in cases {
            let err = parse(text).unwrap_err();
            assert!(err.contains(why), "{:?}: {err}", text.chars().take(60).collect::<String>());
        }
        for bad in ["#12345", "457679", "#GG0000", "#1234567", "#ééé", "#12345678 9"] {
            assert_eq!(parse_color(bad), None, "{bad}");
        }
        assert_eq!(parse_color(" #a1B2c3 "), Some(Color32::from_rgb(0xA1, 0xB2, 0xC3)));
    }

    /// The themes folder: a theme is kept under a file name made from its name (never a path),
    /// an import never replaces a theme (it takes a numbered name), a broken file is skipped
    /// and counted, export writes a file that imports elsewhere, and delete takes the file out.
    #[test]
    fn themes_are_kept_imported_exported_and_deleted_in_a_folder() {
        let d = dir("folder");
        let teal = CustomTheme { name: "../Teal: Kantor".into(), palette: Tokens::teal() };
        let path = save(&d, &teal).unwrap();
        assert_eq!(path.parent(), Some(d.as_path()), "inside the folder: {path:?}");
        assert_eq!(path.file_name().unwrap().to_string_lossy(), "___Teal_ Kantor.warkah-theme");
        // Saved again under the same name: the same file, changed.
        let mut darker = teal.clone();
        darker.palette.accent = Color32::from_rgb(1, 2, 3);
        assert_eq!(save(&d, &darker).unwrap(), path);
        std::fs::write(d.join("broken.warkah-theme"), "{").unwrap();
        std::fs::write(d.join("notes.txt"), "not a theme").unwrap();
        let (listed, skipped) = list_files(&d);
        assert_eq!((listed.len(), skipped), (1, 1));
        assert_eq!(listed[0].0.palette.accent, Color32::from_rgb(1, 2, 3));

        let out = dir("out").join("shared.warkah-theme");
        export(&darker, &out).unwrap();
        let imported = import(&d, &out).unwrap();
        assert_eq!(imported.name, "../Teal: Kantor (2)", "a theme there is never replaced");
        assert_eq!(list(&d).iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["../Teal: Kantor", "../Teal: Kantor (2)"]);
        assert!(import(&d, &d.join("broken.warkah-theme")).unwrap_err().contains("broken.warkah-theme"));

        assert!(delete(&d, "../teal: kantor").unwrap(), "names match whatever their case");
        assert!(!delete(&d, "../teal: kantor").unwrap());
        assert_eq!(list(&d).len(), 1);
        assert!(list(&d.join("missing")).is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}
