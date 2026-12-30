//! Typed contract between the Vitrale core and anything that presents it.
//!
//! These types carry data and translation keys, never user-facing sentences.
//! TypeScript declarations are generated from them with `cargo contracts`.

mod change;
mod error;
mod monitor;
mod reading;
mod system;
mod text;

pub use change::{
    ChangeRecord, CleanupReport, Finding, GameProfile, InstalledApp, Optimization,
    OptimizationCategory, OptimizationState, Profile, RecordStatus, Risk, Severity, StartupEntry,
    ValueChange,
};
pub use error::{ErrorCode, ErrorReport};
pub use monitor::{
    Capability, CapabilityId, CpuSample, DiskSample, GpuSample, MemorySample, NetworkSample,
    ProcessInfo, ProcessNode, SensorSample, SensorSource, Snapshot,
};
pub use reading::{Reading, UnavailableReason};
pub use system::{
    Battery, CpuInfo, DesktopSession, DisplayServer, DistroFamily, GpuInfo, GpuKind, LinuxInfo,
    MemoryInfo, MemorySpeed, MonitorInfo, OsFamily, OsInfo, PowerSource, PowerStatus, StorageKind,
    SystemInfo, VolumeInfo, WindowsInfo,
};
pub use text::LocalizedText;

/// Version of the serialized contract. Increased on every breaking change.
pub const CONTRACT_VERSION: u32 = 1;
