use serde::{Deserialize, Serialize};

/// Why a value could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum UnavailableReason {
    /// This operating system offers no supported way to read it.
    NotSupportedByPlatform,
    /// The hardware or its driver does not report it.
    NotExposedByHardware,
    /// Reading it needs privileges the process does not have.
    PermissionDenied,
    /// The user has not enabled this source in the configuration.
    DisabledByConfig,
    /// It is a rate and needs a second sample.
    NotYetSampled,
    /// The system call failed.
    QueryFailed,
}

impl UnavailableReason {
    /// Every reason, used to check translations.
    pub const ALL: [Self; 6] = [
        Self::NotSupportedByPlatform,
        Self::NotExposedByHardware,
        Self::PermissionDenied,
        Self::DisabledByConfig,
        Self::NotYetSampled,
        Self::QueryFailed,
    ];

    /// Translation key describing the reason.
    pub const fn key(self) -> &'static str {
        match self {
            Self::NotSupportedByPlatform => "reason.not_supported_by_platform",
            Self::NotExposedByHardware => "reason.not_exposed_by_hardware",
            Self::PermissionDenied => "reason.permission_denied",
            Self::DisabledByConfig => "reason.disabled_by_config",
            Self::NotYetSampled => "reason.not_yet_sampled",
            Self::QueryFailed => "reason.query_failed",
        }
    }
}

/// A measured value, or the reason there is none.
///
/// Missing measurements are never reported as zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Reading<T> {
    /// The value was measured.
    Available {
        /// Measured value.
        value: T,
    },
    /// The value could not be measured.
    Unavailable {
        /// Why it is missing.
        reason: UnavailableReason,
    },
}

impl<T> Reading<T> {
    /// Wraps a measured value.
    pub const fn available(value: T) -> Self {
        Self::Available { value }
    }

    /// Records a missing value.
    pub const fn unavailable(reason: UnavailableReason) -> Self {
        Self::Unavailable { reason }
    }

    /// Converts an option, using `reason` when it is empty.
    pub fn from_option(value: Option<T>, reason: UnavailableReason) -> Self {
        value.map_or(Self::Unavailable { reason }, Self::available)
    }

    /// Borrows the value when there is one.
    pub const fn value(&self) -> Option<&T> {
        match self {
            Self::Available { value } => Some(value),
            Self::Unavailable { .. } => None,
        }
    }

    /// Returns why the value is missing, if it is.
    pub const fn reason(&self) -> Option<UnavailableReason> {
        match self {
            Self::Available { .. } => None,
            Self::Unavailable { reason } => Some(*reason),
        }
    }
}
