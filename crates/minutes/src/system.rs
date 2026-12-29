//! What the computer has, for the note before installing. `None` where it cannot be told.

use std::path::Path;

/// Bytes free on the drive that holds `path`.
#[cfg(windows)]
pub fn free_disk(path: &Path) -> Option<u64> {
    // The nearest folder that exists: the root is created on the first install.
    let dir = path.ancestors().find(|p| p.is_dir())?;
    let mut free = 0u64;
    winsafe::GetDiskFreeSpaceEx(Some(&dir.to_string_lossy()), Some(&mut free), None, None).ok()?;
    Some(free)
}

#[cfg(not(windows))]
pub fn free_disk(_path: &Path) -> Option<u64> {
    None
}

/// Bytes of memory the computer has.
#[cfg(windows)]
pub fn memory() -> Option<u64> {
    winsafe::GlobalMemoryStatusEx().ok().map(|status| status.ullTotalPhys)
}

#[cfg(not(windows))]
pub fn memory() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = text.lines().find(|l| l.starts_with("MemTotal:"))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb * 1024)
}

/// The user's Documents folder as Windows knows it, which is not always the one in the user's
/// own folder (OneDrive moves it).
#[cfg(windows)]
pub fn documents() -> Option<std::path::PathBuf> {
    winsafe::SHGetKnownFolderPath(&winsafe::co::KNOWNFOLDERID::Documents, winsafe::co::KF::DEFAULT, None).ok().map(std::path::PathBuf::from)
}

#[cfg(not(windows))]
pub fn documents() -> Option<std::path::PathBuf> {
    let home = std::env::var_os("HOME").filter(|h| !h.is_empty())?;
    Some(std::path::PathBuf::from(home).join("Documents"))
}
