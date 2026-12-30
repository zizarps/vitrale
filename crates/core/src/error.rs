use std::io;
use std::path::PathBuf;

use optimizer_engine::EngineError;
use optimizer_shared::{ErrorCode, ErrorReport, LocalizedText};

/// Any failure of the core. Convert it with [`CoreError::report`] to show it.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    /// No usable location for the application data.
    #[error("the data directory cannot be determined: {0}")]
    DataDirectory(String),
    /// File access failed.
    #[error("{path}: {source}", path = path.display())]
    Io {
        /// File involved.
        path: PathBuf,
        /// Cause.
        source: io::Error,
    },
    /// The configuration cannot be parsed. The file is left untouched.
    #[error("{path}: {detail}", path = path.display())]
    ConfigInvalid {
        /// Configuration file.
        path: PathBuf,
        /// Parser message.
        detail: String,
    },
    /// The configuration belongs to a newer version.
    #[error("{path}: schema {found} is newer than {supported}", path = path.display())]
    ConfigTooNew {
        /// Configuration file.
        path: PathBuf,
        /// Version in the file.
        found: i64,
        /// Newest version understood.
        supported: i64,
    },
    /// The value of a setting is not acceptable.
    #[error("{setting}: expected {expected}, got {value:?}")]
    InvalidValue {
        /// Setting name.
        setting: String,
        /// Rejected value.
        value: String,
        /// Accepted values.
        expected: String,
    },
    /// The setting does not exist.
    #[error("unknown setting {0:?}")]
    UnknownSetting(String),
    /// The operating system did not provide the information.
    #[error("system query failed: {0}")]
    System(String),
    /// A change was refused or failed.
    #[error(transparent)]
    Change(#[from] EngineError),
    /// Logging could not start.
    #[error("logging cannot start: {0}")]
    Logging(String),
}

impl CoreError {
    pub(crate) fn io(path: impl Into<PathBuf>) -> impl FnOnce(io::Error) -> Self {
        let path = path.into();
        move |source| Self::Io { path, source }
    }

    pub(crate) fn system(error: impl std::fmt::Display) -> Self {
        Self::System(error.to_string())
    }

    /// The identifier is not available on this system.
    pub fn unknown_item(id: &str) -> Self {
        EngineError::UnknownItem(id.to_owned()).into()
    }

    /// Whether the machine simply lacks the setting.
    pub const fn is_not_supported(&self) -> bool {
        matches!(self, Self::Change(EngineError::NotSupported { .. }))
    }

    /// Stable identifier of the failure.
    pub const fn code(&self) -> ErrorCode {
        match self {
            Self::DataDirectory(_) => ErrorCode::DataDirectory,
            Self::Io { .. } => ErrorCode::Io,
            Self::ConfigInvalid { .. } => ErrorCode::ConfigInvalid,
            Self::ConfigTooNew { .. } => ErrorCode::ConfigTooNew,
            Self::InvalidValue { .. } => ErrorCode::InvalidValue,
            Self::UnknownSetting(_) => ErrorCode::UnknownSetting,
            Self::System(_) => ErrorCode::System,
            Self::Change(error) => match error {
                EngineError::Elevated => ErrorCode::Elevated,
                EngineError::UnknownItem(_) => ErrorCode::UnknownItem,
                EngineError::NotSupported { .. } => ErrorCode::NotSupported,
                EngineError::Conflict { .. } => ErrorCode::Conflict,
                EngineError::ChangedExternally { .. } => ErrorCode::ChangedExternally,
                EngineError::Busy => ErrorCode::Busy,
                EngineError::ChangeFailed { .. } => ErrorCode::ChangeFailed,
                EngineError::Io { .. } => ErrorCode::Io,
            },
            Self::Logging(_) => ErrorCode::Logging,
        }
    }

    /// Form that can be serialized and translated.
    pub fn report(&self) -> ErrorReport {
        let message = LocalizedText::new(self.code().key());
        let message = match self {
            Self::Io { path, .. }
            | Self::ConfigInvalid { path, .. }
            | Self::ConfigTooNew { path, .. } => message.with("path", path.display()),
            Self::InvalidValue {
                setting,
                value,
                expected,
            } => message
                .with("setting", setting)
                .with("value", value)
                .with("expected", expected),
            Self::UnknownSetting(name) => message.with("setting", name),
            Self::Change(error) => match error {
                EngineError::Elevated | EngineError::Busy => message,
                EngineError::UnknownItem(item) => message.with("item", item),
                EngineError::NotSupported { target, .. }
                | EngineError::ChangedExternally { target }
                | EngineError::ChangeFailed { target, .. } => message.with("target", target),
                EngineError::Conflict { subject, record } => {
                    message.with("item", subject).with("record", record)
                }
                EngineError::Io { path, .. } => message.with("path", path.display()),
            },
            Self::DataDirectory(_) | Self::System(_) | Self::Logging(_) => message,
        };
        ErrorReport {
            code: self.code(),
            message,
            detail: self.to_string(),
        }
    }
}
