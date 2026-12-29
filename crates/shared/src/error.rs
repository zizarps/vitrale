use serde::{Deserialize, Serialize};

use crate::LocalizedText;

/// Stable error identifiers a frontend can match on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// The data directory cannot be determined or used.
    DataDirectory,
    /// A file could not be read or written.
    Io,
    /// The configuration file is not valid.
    ConfigInvalid,
    /// The configuration was written by a newer version.
    ConfigTooNew,
    /// A setting was given a value outside its allowed range.
    InvalidValue,
    /// The setting name does not exist.
    UnknownSetting,
    /// The operating system refused to provide information.
    System,
    /// The logging system could not start.
    Logging,
}

impl ErrorCode {
    /// Every code, used to check translations.
    pub const ALL: [Self; 8] = [
        Self::DataDirectory,
        Self::Io,
        Self::ConfigInvalid,
        Self::ConfigTooNew,
        Self::InvalidValue,
        Self::UnknownSetting,
        Self::System,
        Self::Logging,
    ];

    /// Translation key of the error message.
    pub const fn key(self) -> &'static str {
        match self {
            Self::DataDirectory => "error.data_directory",
            Self::Io => "error.io",
            Self::ConfigInvalid => "error.config_invalid",
            Self::ConfigTooNew => "error.config_too_new",
            Self::InvalidValue => "error.invalid_value",
            Self::UnknownSetting => "error.unknown_setting",
            Self::System => "error.system",
            Self::Logging => "error.logging",
        }
    }
}

/// Serializable form of any error that crosses the core boundary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ErrorReport {
    /// Stable identifier.
    pub code: ErrorCode,
    /// Translatable message.
    pub message: LocalizedText,
    /// Untranslated technical detail, meant for logs and bug reports.
    pub detail: String,
}
