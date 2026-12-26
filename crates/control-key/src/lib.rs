//! The control channel's key file, one rule for the app (which writes it) and the MCP bridge
//! (which reads it): `<settings>/control-key.<instance>`. See `docs/control-protocol.md`, Keys.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::path::{Path, PathBuf};

/// The app's settings folder (preferences, logs, key files): macOS
/// `~/Library/Application Support/Warkah`, Windows `%APPDATA%\Warkah`, otherwise
/// `$XDG_CONFIG_HOME/warkah` or `~/.config/warkah`. `WORDCRAFT_PROFILE_DIR` overrides the entire
/// folder for isolated runs.
pub fn settings_dir() -> Option<PathBuf> {
    if let Some(path) = profile_override() {
        return Some(path);
    }
    named_dir("Warkah", "warkah")
}

/// The settings folder of WordKu 2.1.0 and earlier, the name this program had: what
/// [`adopt_old_settings`] copies from. `None` in an isolated run (`WORDCRAFT_PROFILE_DIR`), which
/// has no earlier folder.
pub fn old_settings_dir() -> Option<PathBuf> {
    if profile_override().is_some() {
        return None;
    }
    named_dir("WordKu", "wordku")
}

fn profile_override() -> Option<PathBuf> {
    std::env::var_os("WORDCRAFT_PROFILE_DIR").filter(|p| !p.is_empty()).map(PathBuf::from)
}

/// The per-user settings folder called `proper` on macOS and Windows and `lower` elsewhere.
fn named_dir(proper: &str, lower: &str) -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support").join(proper))
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(proper))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .map(|c| c.join(lower))
    }
}

/// What [`adopt_old_settings`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Adopted {
    /// Files copied.
    pub files: usize,
    /// Files left behind: over a limit, unreadable, or not a plain file.
    pub skipped: usize,
}

/// The most files, bytes and folder depth one adoption copies: a settings folder is small, and
/// one that is not is somebody's mistake, not something to fill the disk with twice.
const ADOPT_FILES: usize = 10_000;
const ADOPT_BYTES: u64 = 512 * 1024 * 1024;
const ADOPT_DEPTH: usize = 8;

/// Brings the settings of WordKu, the name this program had, to its folder under the new name:
/// when `new` does not exist yet and `old` does, everything in `old` is copied into `new`. The old
/// folder is left as it is, so going back to WordKu loses nothing. Returns `None` when there was
/// nothing to do (the new folder exists, or there is no old one).
///
/// Not copied: what belongs to one run (`running.lock`, `control-key.*`, the `logs` folder),
/// links and other things that are not plain files or folders, and whatever is past the limits.
pub fn adopt_old_settings(new: &Path, old: &Path) -> Option<Adopted> {
    if new.exists() || !old.is_dir() {
        return None;
    }
    let mut done = Adopted::default();
    let mut bytes = 0u64;
    copy_dir(old, new, 0, &mut done, &mut bytes);
    Some(done)
}

fn copy_dir(from: &Path, to: &Path, depth: usize, done: &mut Adopted, bytes: &mut u64) {
    if std::fs::create_dir_all(to).is_err() {
        done.skipped += 1;
        return;
    }
    let Ok(entries) = std::fs::read_dir(from) else {
        done.skipped += 1;
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let text = name.to_string_lossy();
        if depth == 0 && (text == "running.lock" || text == "logs" || text.starts_with("control-key.")) {
            continue;
        }
        // `file_type` does not follow links: a link is neither a file nor a folder here.
        let Ok(kind) = entry.file_type() else {
            done.skipped += 1;
            continue;
        };
        let (source, target) = (entry.path(), to.join(&name));
        if kind.is_dir() {
            if depth + 1 < ADOPT_DEPTH {
                copy_dir(&source, &target, depth + 1, done, bytes);
            } else {
                done.skipped += 1;
            }
        } else if kind.is_file() {
            let size = entry.metadata().map(|m| m.len()).unwrap_or(u64::MAX);
            let fits = done.files < ADOPT_FILES && bytes.checked_add(size).is_some_and(|total| total <= ADOPT_BYTES);
            if fits && std::fs::copy(&source, &target).is_ok() {
                done.files += 1;
                *bytes = bytes.saturating_add(size);
            } else {
                done.skipped += 1;
            }
        } else {
            done.skipped += 1;
        }
    }
}

/// The `instance-id=` value of a `/.flatpak-info` file, only when it is `[A-Za-z0-9_-]+` (it
/// becomes part of a file name).
pub fn parse_instance_id(info: &str) -> Option<String> {
    let v = info.lines().find_map(|l| l.strip_prefix("instance-id="))?.trim();
    (!v.is_empty() && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')).then(|| v.to_string())
}

/// The Flatpak instance id, or `None` outside Flatpak.
pub fn instance_id() -> Option<String> {
    parse_instance_id(&std::fs::read_to_string("/.flatpak-info").ok()?)
}

/// `<settings>/control-key.<instance>`, with `<instance>` the Flatpak instance id or
/// `local-<port>`.
pub fn key_path(settings: &Path, port: u16) -> PathBuf {
    key_path_for(settings, instance_id().as_deref(), port)
}

fn key_path_for(settings: &Path, instance: Option<&str>, port: u16) -> PathBuf {
    match instance {
        Some(id) => settings.join(format!("control-key.{id}")),
        None => settings.join(format!("control-key.local-{port}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn instance_id_only_safe_values() {
        assert_eq!(parse_instance_id("[Instance]\ninstance-id=abc_123-X\n").as_deref(), Some("abc_123-X"));
        assert_eq!(parse_instance_id("instance-id= 42 \n").as_deref(), Some("42"));
        // It ends up in a file name.
        assert_eq!(parse_instance_id("instance-id=../etc\n"), None);
        assert_eq!(parse_instance_id("instance-id=a/b\n"), None);
        assert_eq!(parse_instance_id("instance-id=a b\n"), None);
        assert_eq!(parse_instance_id("instance-id=..\n"), None);
        assert_eq!(parse_instance_id("instance-id=\n"), None);
        assert_eq!(parse_instance_id("app=io.github.andriyanto.warkah\n"), None);
    }

    #[test]
    fn key_file_per_instance() {
        let dir = Path::new("/settings/wordcraft");
        assert_eq!(key_path_for(dir, Some("1234"), 7981), dir.join("control-key.1234"));
        assert_eq!(key_path_for(dir, None, 7981), dir.join("control-key.local-7981"));
        assert_eq!(key_path_for(dir, None, 7982), dir.join("control-key.local-7982"));
        if instance_id().is_none() {
            assert_eq!(key_path(dir, 7981), dir.join("control-key.local-7981"));
        }
    }

    #[test]
    fn settings_dir_is_the_apps_folder() {
        if let Some(d) = settings_dir() {
            let name = d.file_name().and_then(|n| n.to_str()).unwrap_or("");
            assert!(name == "warkah" || name == "Warkah", "{}", d.display());
        }
        if let Some(d) = old_settings_dir() {
            let name = d.file_name().and_then(|n| n.to_str()).unwrap_or("");
            assert!(name == "wordku" || name == "WordKu", "{}", d.display());
        }
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("warkah-adopt-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// WordKu's settings come along the first time, whole, and stay where they were; what belongs
    /// to one run is left out.
    #[test]
    fn the_old_folders_settings_are_copied_once() {
        let root = temp("copy");
        let (old, new) = (root.join("WordKu"), root.join("Warkah"));
        std::fs::create_dir_all(old.join("Templates/Laporan")).unwrap();
        std::fs::create_dir_all(old.join("logs")).unwrap();
        std::fs::write(old.join("ui.json"), "{\"theme\":\"dark\"}").unwrap();
        std::fs::write(old.join("Templates/Laporan/surat.dotx"), "a template").unwrap();
        std::fs::write(old.join("logs/wordku.log"), "a log").unwrap();
        std::fs::write(old.join("running.lock"), "").unwrap();
        std::fs::write(old.join("control-key.local-7981"), "a key").unwrap();
        assert_eq!(adopt_old_settings(&new, &old), Some(Adopted { files: 2, skipped: 0 }));
        assert_eq!(std::fs::read_to_string(new.join("ui.json")).unwrap(), "{\"theme\":\"dark\"}");
        assert_eq!(std::fs::read_to_string(new.join("Templates/Laporan/surat.dotx")).unwrap(), "a template");
        assert!(!new.join("logs").exists() && !new.join("running.lock").exists() && !new.join("control-key.local-7981").exists());
        assert!(old.join("ui.json").is_file(), "the old folder is left as it was");
        // The new folder exists now: what is changed in it is never overwritten from the old one.
        std::fs::write(new.join("ui.json"), "{\"theme\":\"light\"}").unwrap();
        assert_eq!(adopt_old_settings(&new, &old), None);
        assert_eq!(std::fs::read_to_string(new.join("ui.json")).unwrap(), "{\"theme\":\"light\"}");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// With no old folder there is nothing to do, and no new folder is made.
    #[test]
    fn without_an_old_folder_nothing_happens() {
        let root = temp("none");
        assert_eq!(adopt_old_settings(&root.join("Warkah"), &root.join("WordKu")), None);
        assert!(!root.join("Warkah").exists());
    }

    /// A link in the old folder is not followed, and a folder nested too deep is not walked.
    #[test]
    fn links_and_bottomless_folders_are_left_behind() {
        let root = temp("hostile");
        let (old, new) = (root.join("WordKu"), root.join("Warkah"));
        let mut deep = old.clone();
        for i in 0..20 {
            deep = deep.join(format!("d{i}"));
        }
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(deep.join("far.txt"), "too deep").unwrap();
        std::fs::write(old.join("near.txt"), "kept").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("/etc", old.join("elsewhere")).unwrap();
        let done = adopt_old_settings(&new, &old).unwrap();
        assert_eq!(done.files, 1, "{done:?}");
        assert!(done.skipped >= 1, "{done:?}");
        assert!(new.join("near.txt").is_file() && !new.join("elsewhere").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
