//! Embeds the problem-sheet templates File › New offers.
//!
//! `CRAFT_I18N_DIR` is a checkout of andriyanto/warkah-support (at the commit in
//! `warkah-support.rev`); its `templates/` folder holds the sheets, each a .docx.
//! `sheet_templates.rs` holds `SHEET_TEMPLATES`, one (name, bytes) entry per file, by name.
//! Unset, or without that folder, the list is empty and File › New shows no sheets.

use std::fmt::Write as _;

/// The most sheets embedded, and the largest one, so a wrong folder cannot bloat the binary.
const MAX_SHEETS: usize = 64;
const MAX_BYTES: u64 = 4 << 20;

fn main() {
    println!("cargo::rerun-if-env-changed=CRAFT_I18N_DIR");
    let mut sheets: Vec<(String, std::path::PathBuf)> = Vec::new();
    if let Some(dir) = std::env::var_os("CRAFT_I18N_DIR").filter(|d| !d.is_empty()) {
        // Not canonicalized: on Windows that gives `\\?\C:\…`, which `include_bytes!` can't read.
        let dir = std::path::PathBuf::from(dir).join("templates");
        if !dir.is_absolute() {
            println!("cargo::warning=CRAFT_I18N_DIR is not an absolute path; no problem sheets are embedded");
        } else if let Ok(list) = std::fs::read_dir(&dir) {
            println!("cargo::rerun-if-changed={}", dir.display());
            for entry in list.flatten() {
                let path = entry.path();
                let is_docx = path.extension().and_then(std::ffi::OsStr::to_str).is_some_and(|e| e.eq_ignore_ascii_case("docx"));
                let Some(name) = path.file_stem().and_then(std::ffi::OsStr::to_str).map(str::to_string) else { continue };
                // `~$name.docx` is the lock file Word leaves beside an open document.
                if !is_docx || name.starts_with("~$") || !entry.metadata().is_ok_and(|m| m.is_file() && m.len() <= MAX_BYTES) {
                    continue;
                }
                println!("cargo::rerun-if-changed={}", path.display());
                sheets.push((name, path));
            }
        }
    }
    sheets.sort();
    sheets.truncate(MAX_SHEETS);
    let mut o = String::from("/// (name, the .docx), one entry per problem sheet, by name.\n");
    o.push_str("pub static SHEET_TEMPLATES: &[(&str, &[u8])] = &[\n");
    for (name, path) in sheets {
        // `{:?}` escapes the path (Windows backslashes) as a Rust string literal.
        let _ = writeln!(o, "    ({name:?}, include_bytes!({path:?})),");
    }
    o.push_str("];\n");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default()).join("sheet_templates.rs");
    if let Err(e) = std::fs::write(&out, o) {
        println!("cargo::error=writing {}: {e}", out.display());
    }
}
