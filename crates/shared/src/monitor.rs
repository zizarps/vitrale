use serde::{Deserialize, Serialize};

use crate::{PowerStatus, Reading};

/// Processor load.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CpuSample {
    /// Load of the whole processor, 0 to 100.
    pub usage_percent: Reading<f32>,
    /// Load of each logical processor, 0 to 100. Empty on the first sample.
    pub per_core_percent: Vec<f32>,
    /// Average effective frequency.
    pub frequency_mhz: Reading<u64>,
}

/// Memory use in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct MemorySample {
    /// Usable physical memory.
    pub total_bytes: u64,
    /// Memory in use.
    pub used_bytes: u64,
    /// Memory that can be allocated without swapping.
    pub available_bytes: u64,
    /// Page file or swap capacity.
    pub swap_total_bytes: u64,
    /// Page file or swap in use.
    pub swap_used_bytes: u64,
}

/// Graphics adapter load.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct GpuSample {
    /// Matches `GpuInfo::adapter_id`.
    pub adapter_id: String,
    /// Load of the busiest engine, 0 to 100.
    pub usage_percent: Reading<f32>,
    /// Dedicated memory in use by the whole system.
    pub dedicated_used_bytes: Reading<u64>,
    /// System memory in use by the adapter.
    pub shared_used_bytes: Reading<u64>,
}

/// Volume throughput.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DiskSample {
    /// Matches `VolumeInfo::mount_point`.
    pub mount_point: String,
    /// Bytes read per second.
    pub read_bytes_per_second: Reading<u64>,
    /// Bytes written per second.
    pub write_bytes_per_second: Reading<u64>,
}

/// Network interface throughput.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NetworkSample {
    /// Interface name.
    pub interface: String,
    /// Bytes received per second.
    pub received_bytes_per_second: Reading<u64>,
    /// Bytes sent per second.
    pub sent_bytes_per_second: Reading<u64>,
}

/// Interface that provided a sensor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SensorSource {
    /// Linux hwmon.
    Hwmon,
    /// NVIDIA Management Library.
    Nvml,
}

/// Readings of one device.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SensorSample {
    /// Identifier unique within a snapshot.
    pub id: String,
    /// Name given by the driver.
    pub label: String,
    /// Origin of the values.
    pub source: SensorSource,
    /// Temperature in degrees Celsius.
    pub temperature_celsius: Reading<f32>,
    /// Limit published by the device itself.
    pub critical_celsius: Reading<f32>,
    /// Power draw in watts.
    pub power_watts: Reading<f32>,
    /// Fan speed in revolutions per minute.
    pub fan_rpm: Reading<u32>,
    /// Fan speed as a share of its maximum, 0 to 100.
    pub fan_percent: Reading<u32>,
}

/// One running process.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ProcessInfo {
    /// Process identifier.
    pub pid: u32,
    /// Parent identifier, only when that parent is still the original one.
    pub parent_pid: Option<u32>,
    /// Executable name.
    pub name: String,
    /// Executable path, when the system allows reading it.
    pub executable: Option<String>,
    /// Share of the whole processor, 0 to 100.
    pub cpu_percent: Reading<f32>,
    /// Physical memory in bytes.
    pub memory_bytes: u64,
    /// Bytes read per second.
    pub read_bytes_per_second: Reading<u64>,
    /// Bytes written per second.
    pub write_bytes_per_second: Reading<u64>,
    /// Start time in seconds since the Unix epoch.
    pub started_at: u64,
}

/// Process with its descendants.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ProcessNode {
    /// The process.
    pub process: ProcessInfo,
    /// Its direct children.
    pub children: Vec<ProcessNode>,
}

/// State of the machine at one instant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Snapshot {
    /// Milliseconds since the Unix epoch.
    pub timestamp_ms: u64,
    /// Seconds since boot.
    pub uptime_seconds: u64,
    /// Processor.
    pub cpu: CpuSample,
    /// Memory.
    pub memory: MemorySample,
    /// Graphics adapters.
    pub gpus: Vec<GpuSample>,
    /// Volumes.
    pub disks: Vec<DiskSample>,
    /// Network interfaces.
    pub networks: Vec<NetworkSample>,
    /// Temperature, power and fan sensors.
    pub sensors: Vec<SensorSample>,
    /// Power state.
    pub power: PowerStatus,
    /// Number of running processes.
    pub process_count: u32,
    /// Processes using the most processor time, busiest first.
    pub top_processes: Vec<ProcessInfo>,
}

/// Measurable feature whose availability depends on the machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CapabilityId {
    /// Processor load.
    CpuUsage,
    /// Processor frequency.
    CpuFrequency,
    /// Graphics load.
    GpuUsage,
    /// Dedicated video memory in use.
    GpuMemory,
    /// Volume throughput.
    DiskActivity,
    /// Network throughput.
    NetworkActivity,
    /// Any temperature sensor.
    Temperatures,
    /// Any fan sensor.
    Fans,
    /// Any power sensor.
    PowerDraw,
    /// Battery state.
    Battery,
}

impl CapabilityId {
    /// Every capability, used to check translations.
    pub const ALL: [Self; 10] = [
        Self::CpuUsage,
        Self::CpuFrequency,
        Self::GpuUsage,
        Self::GpuMemory,
        Self::DiskActivity,
        Self::NetworkActivity,
        Self::Temperatures,
        Self::Fans,
        Self::PowerDraw,
        Self::Battery,
    ];

    /// Translation key of the capability name.
    pub const fn key(self) -> &'static str {
        match self {
            Self::CpuUsage => "capability.cpu_usage",
            Self::CpuFrequency => "capability.cpu_frequency",
            Self::GpuUsage => "capability.gpu_usage",
            Self::GpuMemory => "capability.gpu_memory",
            Self::DiskActivity => "capability.disk_activity",
            Self::NetworkActivity => "capability.network_activity",
            Self::Temperatures => "capability.temperatures",
            Self::Fans => "capability.fans",
            Self::PowerDraw => "capability.power_draw",
            Self::Battery => "capability.battery",
        }
    }
}

/// Whether a feature works on this machine, proven by actually using it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Capability {
    /// Feature.
    pub id: CapabilityId,
    /// Available, or the reason it is not.
    pub state: Reading<bool>,
}
