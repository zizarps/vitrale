use serde::{Deserialize, Serialize};

/// Group an optimization belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum OptimizationCategory {
    /// Games.
    Gaming,
    /// Speed or responsiveness.
    Performance,
    /// Battery life.
    Battery,
    /// Data shared with the system vendor or applications.
    Privacy,
}

impl OptimizationCategory {
    /// Translation key of the name.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Gaming => "category.gaming",
            Self::Performance => "category.performance",
            Self::Battery => "category.battery",
            Self::Privacy => "category.privacy",
        }
    }
}

/// Possible side effects of an optimization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Risk {
    /// A preference with no loss of function beyond the described one.
    Low,
    /// Noticeable cost, such as heat, noise or battery life.
    Medium,
}

impl Risk {
    /// Translation key of the name.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Low => "risk.low",
            Self::Medium => "risk.medium",
        }
    }
}

/// Current situation of an optimization, read from the system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum OptimizationState {
    /// At least one value differs from the optimized one.
    NotApplied,
    /// Every value already is the optimized one, whoever set it.
    Applied,
    /// This system lacks the setting or it cannot be read.
    Unsupported,
}

impl OptimizationState {
    /// Translation key of the name.
    pub const fn key(self) -> &'static str {
        match self {
            Self::NotApplied => "state.not_applied",
            Self::Applied => "state.applied",
            Self::Unsupported => "state.unsupported",
        }
    }
}

/// One value that a change replaces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ValueChange {
    /// Technical name of the setting. Not translated.
    pub target: String,
    /// Value before the change. `null` means that it does not exist.
    pub from: Option<String>,
    /// Value after the change. `null` means that it does not exist.
    pub to: Option<String>,
}

/// An optimization and its situation on this machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Optimization {
    /// Stable identifier. Its texts are `optimization.<id>.name` and
    /// `optimization.<id>.description`.
    pub id: String,
    /// Group.
    pub category: OptimizationCategory,
    /// Side effects.
    pub risk: Risk,
    /// Situation on this machine.
    pub state: OptimizationState,
    /// What applying it would change now. Empty when there is nothing to do.
    pub changes: Vec<ValueChange>,
    /// Pages of the system vendor about the setting.
    pub references: Vec<String>,
    /// Record that can undo it, if this program applied it.
    pub record: Option<String>,
}

/// Situation of a recorded change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RecordStatus {
    /// Started but not confirmed: the program or the system stopped midway.
    Pending,
    /// In effect, and can be restored.
    Applied,
    /// The previous values are back.
    Restored,
    /// Replaced by a later change of the same setting.
    Superseded,
}

impl RecordStatus {
    /// Every status, used to check translations.
    pub const ALL: [Self; 4] = [
        Self::Pending,
        Self::Applied,
        Self::Restored,
        Self::Superseded,
    ];

    /// Translation key of the name.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Pending => "record.pending",
            Self::Applied => "record.applied",
            Self::Restored => "record.restored",
            Self::Superseded => "record.superseded",
        }
    }

    /// Whether the change may still be in effect.
    pub const fn is_active(self) -> bool {
        matches!(self, Self::Pending | Self::Applied)
    }
}

/// A change made by this program, with what is needed to undo it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ChangeRecord {
    /// Identifier used to restore it.
    pub id: String,
    /// Optimization identifier, or `startup:<entry>`.
    pub subject: String,
    /// Unix time in milliseconds.
    pub timestamp_ms: u64,
    /// Situation.
    pub status: RecordStatus,
    /// Made for a game session, which restores it at the end.
    pub temporary: bool,
    /// Values replaced.
    pub changes: Vec<ValueChange>,
}

/// A named set of optimizations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Profile {
    /// Identifier. Its name is `profile.<id>`.
    pub id: String,
    /// Optimizations that exist on this operating system.
    pub optimizations: Vec<String>,
}

/// A program that starts with the session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StartupEntry {
    /// Identifier used to change it.
    pub id: String,
    /// Name given by the program.
    pub name: String,
    /// What it runs. Written by third parties: show it as plain text.
    pub command: String,
    /// Whether it runs at the next start.
    pub enabled: bool,
    /// False when it belongs to every user and needs an administrator.
    pub can_change: bool,
}

/// An application registered in the system.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct InstalledApp {
    /// Name.
    pub name: String,
    /// Version, if registered.
    pub version: Option<String>,
    /// Publisher, if registered.
    pub publisher: Option<String>,
    /// Size declared by its installer. It is an estimate.
    pub size_bytes: Option<u64>,
}

/// Files of one kind that can be removed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CleanupReport {
    /// Identifier. Its texts are `cleanup.<id>.name` and
    /// `cleanup.<id>.description`.
    pub id: String,
    /// Whether it is included when the user does not choose.
    pub default: bool,
    /// Directories examined.
    pub locations: Vec<String>,
    /// Days an item must have been unused.
    pub minimum_age_days: u32,
    /// Items that can be removed, or that were removed.
    pub items: u64,
    /// Their size.
    pub bytes: u64,
    /// Items left alone because they are recent, contain links or cannot be read.
    pub skipped: u64,
    /// Items that could not be removed, usually because they are in use.
    pub failed: u64,
}

/// Importance of a finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// Worth knowing.
    Info,
    /// Likely to be noticed.
    Warning,
    /// Needs attention soon.
    Critical,
}

impl Severity {
    /// Translation key of the name.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Info => "severity.info",
            Self::Warning => "severity.warning",
            Self::Critical => "severity.critical",
        }
    }
}

/// A conclusion drawn from measurements.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Finding {
    /// Importance.
    pub severity: Severity,
    /// What was measured, with the values.
    pub message: crate::LocalizedText,
}

/// A game and the optimizations active while it runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct GameProfile {
    /// Process name, for example `game.exe`.
    pub process: String,
    /// Optimizations to apply.
    pub optimizations: Vec<String>,
}
