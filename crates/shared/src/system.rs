use serde::{Deserialize, Serialize};

use crate::Reading;

/// Operating system family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum OsFamily {
    /// Microsoft Windows.
    Windows,
    /// Any Linux distribution.
    Linux,
    /// A system without specific support.
    Other,
}

/// Package ecosystem a Linux distribution belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DistroFamily {
    /// Debian, Ubuntu, Linux Mint, Pop!_OS.
    Debian,
    /// Fedora and RHEL derivatives.
    Fedora,
    /// Arch Linux, CachyOS.
    Arch,
    /// Not recognised.
    Unknown,
}

/// Desktop environment of the current session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DesktopSession {
    /// GNOME.
    Gnome,
    /// KDE Plasma.
    Kde,
    /// Another desktop.
    Other,
    /// No desktop was announced, for example over SSH.
    None,
}

/// Display server of the current session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DisplayServer {
    /// Wayland.
    Wayland,
    /// X11.
    X11,
    /// No graphical session was announced.
    None,
}

/// Details that only exist on Windows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct WindowsInfo {
    /// Build number, for example 26100.
    pub build: u32,
    /// Update revision, the number after the build.
    pub revision: Option<u32>,
    /// Release label, for example `24H2`.
    pub display_version: Option<String>,
    /// Edition identifier, for example `Professional`.
    pub edition_id: Option<String>,
}

/// Details that only exist on Linux.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinuxInfo {
    /// `ID` from os-release.
    pub distro_id: String,
    /// Package ecosystem.
    pub distro_family: DistroFamily,
    /// Desktop environment.
    pub desktop: DesktopSession,
    /// Display server.
    pub display_server: DisplayServer,
    /// Whether systemd is the running init system.
    pub systemd: bool,
}

/// Operating system identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct OsInfo {
    /// Family.
    pub family: OsFamily,
    /// Commercial name, for example `Windows 11` or `Fedora Linux`.
    pub name: String,
    /// Version as the vendor writes it.
    pub version: String,
    /// Kernel version.
    pub kernel: String,
    /// CPU architecture of the machine.
    pub architecture: String,
    /// Windows details.
    pub windows: Option<WindowsInfo>,
    /// Linux details.
    pub linux: Option<LinuxInfo>,
}

/// Processor identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CpuInfo {
    /// Marketing name.
    pub model: String,
    /// Vendor identifier.
    pub vendor: String,
    /// Physical cores.
    pub physical_cores: Reading<u32>,
    /// Logical processors.
    pub logical_cores: u32,
}

/// Memory capacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct MemoryInfo {
    /// Usable physical memory in bytes.
    pub total_bytes: u64,
    /// Page file or swap capacity in bytes.
    pub swap_total_bytes: u64,
    /// Speed of the modules.
    pub speed: Reading<MemorySpeed>,
}

/// Transfer rate of the memory modules, in millions per second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct MemorySpeed {
    /// Speed in use.
    pub configured_mts: u32,
    /// Speed that every installed module supports, according to its maker.
    pub rated_mts: u32,
}

/// A monitor in use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct MonitorInfo {
    /// Model, or the name of the output when it does not declare one.
    pub name: String,
    /// Graphics adapter it is connected to, as in `GpuInfo::adapter_id`.
    pub adapter_id: String,
    /// Whether it is the screen of a laptop or an all-in-one.
    pub internal: bool,
    /// Width of the current mode in pixels.
    pub width: u32,
    /// Height of the current mode in pixels.
    pub height: u32,
    /// Current refresh rate.
    pub refresh_hz: u32,
    /// Highest refresh rate at the current resolution.
    pub max_refresh_hz: u32,
    /// Whether Windows changes the refresh rate by itself.
    pub dynamic_refresh: bool,
}

/// Relationship of a GPU with the processor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum GpuKind {
    /// Shares the processor package and system memory.
    Integrated,
    /// Has its own memory.
    Discrete,
    /// The system does not say, and it is not guessed.
    Unknown,
}

/// Graphics adapter identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct GpuInfo {
    /// Identifier that matches `GpuSample::adapter_id`. Not stable across reboots.
    pub adapter_id: String,
    /// Adapter name.
    pub name: String,
    /// PCI vendor identifier.
    pub vendor_id: u32,
    /// PCI device identifier.
    pub device_id: u32,
    /// Integrated or discrete.
    pub kind: GpuKind,
    /// Dedicated video memory in bytes.
    pub dedicated_memory_bytes: Reading<u64>,
    /// Kernel driver name or driver version.
    pub driver: Reading<String>,
}

/// Technology of a storage volume.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum StorageKind {
    /// Solid state.
    Ssd,
    /// Rotational.
    Hdd,
    /// Not reported.
    Unknown,
}

/// Mounted volume.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct VolumeInfo {
    /// Volume label or device name.
    pub name: String,
    /// Drive letter or mount point.
    pub mount_point: String,
    /// File system.
    pub file_system: String,
    /// Technology.
    pub kind: StorageKind,
    /// Whether it is removable.
    pub removable: bool,
    /// Capacity in bytes.
    pub total_bytes: u64,
    /// Free space available to the user in bytes.
    pub available_bytes: u64,
}

/// Where the machine is taking power from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PowerSource {
    /// External power.
    Ac,
    /// Running on battery.
    Battery,
    /// Not reported.
    Unknown,
}

/// Battery state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Battery {
    /// Charge from 0 to 100.
    pub percent: Option<u8>,
    /// Whether it is charging.
    pub charging: bool,
}

/// Power state of the machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PowerStatus {
    /// Current source.
    pub source: PowerSource,
    /// Battery, when the machine has one.
    pub battery: Option<Battery>,
}

/// Static description of the machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SystemInfo {
    /// Operating system.
    pub os: OsInfo,
    /// Processor.
    pub cpu: CpuInfo,
    /// Memory.
    pub memory: MemoryInfo,
    /// Graphics adapters.
    pub gpus: Vec<GpuInfo>,
    /// Monitors in use.
    pub monitors: Reading<Vec<MonitorInfo>>,
    /// Mounted volumes.
    pub volumes: Vec<VolumeInfo>,
    /// Power state.
    pub power: PowerStatus,
    /// Seconds since boot.
    pub uptime_seconds: u64,
}
