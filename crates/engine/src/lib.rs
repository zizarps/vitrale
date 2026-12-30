//! Everything that modifies the system, and how to undo it.
//!
//! Callers name an item of a closed list. There is no way to pass a command,
//! a registry path or a file. Only settings and files of the current user are
//! touched, so nothing here needs or accepts administrator rights.

/// Closed list of optimizations and profiles.
pub mod catalog;
mod changes;
pub mod cleanup;
#[cfg(any(target_os = "linux", test))]
mod linux;
pub mod startup;
/// Safe replacement of files.
pub mod storage;
mod store;
#[cfg(windows)]
mod windows;

use std::io;
use std::path::{Path, PathBuf};

pub use changes::Changes;
pub use store::{Store, Target, Value};

/// Failure of an operation.
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    /// The process has administrator rights.
    #[error("refusing to run with administrator rights")]
    Elevated,
    /// The identifier is not in the closed list of this system.
    #[error("unknown item {0:?}")]
    UnknownItem(String),
    /// The setting does not exist here.
    #[error("{target}: not supported: {detail}")]
    NotSupported {
        /// Setting.
        target: String,
        /// Cause.
        detail: String,
    },
    /// Another active change affects the same setting.
    #[error("record {record} ({subject}) already changes the same setting")]
    Conflict {
        /// What was changed.
        subject: String,
        /// Record to restore first.
        record: String,
    },
    /// Someone modified the value afterwards.
    #[error("{target}: modified after the change")]
    ChangedExternally {
        /// Setting.
        target: String,
    },
    /// Another process is making a change.
    #[error("another change is in progress")]
    Busy,
    /// A value was not written.
    #[error("{target}: {detail}")]
    ChangeFailed {
        /// Setting.
        target: String,
        /// Cause.
        detail: String,
    },
    /// File access failed.
    #[error("{path}: {source}", path = path.display())]
    Io {
        /// File involved.
        path: PathBuf,
        /// Cause.
        source: io::Error,
    },
}

impl EngineError {
    fn io(path: &Path, source: io::Error) -> Self {
        Self::Io {
            path: path.to_owned(),
            source,
        }
    }

    fn failed(target: &Target, error: &io::Error) -> Self {
        Self::ChangeFailed {
            target: target.describe(),
            detail: error.to_string(),
        }
    }
}

/// Access to the real settings of this system.
pub fn system_store() -> Box<dyn Store> {
    #[cfg(windows)]
    return Box::new(windows::WindowsStore);
    #[cfg(not(windows))]
    return Box::new(linux::LinuxStore::new());
}

/// Refuses administrator rights.
///
/// Everything here belongs to one user. With elevation the settings could be
/// those of another account, and deleting files in directories the user can
/// modify would let other programs redirect the deletion.
pub fn ensure_not_elevated() -> Result<(), EngineError> {
    #[cfg(windows)]
    let elevated = windows::is_elevated();
    #[cfg(target_os = "linux")]
    let elevated = linux::is_elevated();
    #[cfg(not(any(windows, target_os = "linux")))]
    let elevated = false;
    if elevated {
        Err(EngineError::Elevated)
    } else {
        Ok(())
    }
}
