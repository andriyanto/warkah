//! What a check for a newer version came to, for the windows in [`crate::dialog`].
//!
//! This program only says that a newer version exists and opens its page; it never installs one.
//! The states that speak of installing are kept because the windows can show them, and nothing
//! here reaches them.

/// What a requested check came to, for a window that answers Help ▸ Check for Updates, and what
/// the last update came to, at the first start after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// Nothing to report.
    Idle,
    /// A requested check is running.
    Checking,
    /// A requested check found nothing newer.
    UpToDate,
    /// A requested check failed.
    Failed(String),
    /// A requested check found an update downloading and installing; the startup prompt shows
    /// its progress.
    Installing,
    /// A requested check found an update ready and waiting for the app to close
    /// ([`READY_TEXT`]).
    Ready,
    /// A requested check found that something else keeps this app on a version of its choosing,
    /// so it does not update itself.
    Managed,
    /// This start follows an update that installed this version.
    Updated(String),
    /// The last update could not be installed, for this reason.
    InstallFailed(String),
}

/// What [`Status::Ready`] says: on Windows the update installs after the app exits; elsewhere it
/// is already in place and takes effect when the app restarts.
pub const READY_TEXT: &str =
    if cfg!(windows) { "Update ready. Close {app} to install it." } else { "The update is installed. Close {app} to finish; it restarts by itself." };
