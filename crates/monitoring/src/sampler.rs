use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use optimizer_shared::{
    CpuSample, DiskSample, GpuSample, MemorySample, NetworkSample, ProcessInfo, Reading,
    SensorSample, Snapshot, UnavailableReason,
};
use sysinfo::{
    DiskRefreshKind, Disks, MINIMUM_CPU_UPDATE_INTERVAL, Networks, ProcessRefreshKind,
    ProcessesToUpdate, System, UpdateKind,
};

use crate::MonitorError;
use crate::nvml::NvidiaSensors;
use crate::processes::{ProcessSort, drop_stale_parents, sort_processes};
use crate::rate::{per_second, percent};

/// What to include in each sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SamplerOptions {
    /// Processes listed in `Snapshot::top_processes`.
    pub top_processes: usize,
    /// Query NVIDIA sensors. This may prevent a hybrid laptop GPU from sleeping.
    pub nvidia_sensors: bool,
}

/// Reads the state of the machine on demand.
///
/// Rates are computed between consecutive calls, so the first sample reports
/// them as [`UnavailableReason::NotYetSampled`].
pub struct Sampler {
    options: SamplerOptions,
    system: System,
    disks: Disks,
    networks: Networks,
    adapters: Vec<String>,
    nvidia: Option<NvidiaSensors>,
    last: Option<Instant>,
    /// Processor milliseconds used so far, by pid and start time.
    cpu_times: HashMap<(u32, u64), u64>,
    #[cfg(windows)]
    counters: Option<crate::windows::Counters>,
}

impl Sampler {
    /// Shortest time between samples that yields a meaningful processor load.
    pub const MINIMUM_INTERVAL: Duration = MINIMUM_CPU_UPDATE_INTERVAL;

    /// Prepares the data sources without taking a sample.
    pub fn new(options: SamplerOptions) -> Result<Self, MonitorError> {
        Ok(Self {
            system: System::new()?,
            disks: Disks::new()?,
            networks: Networks::new()?,
            adapters: optimizer_system::gpus()
                .into_iter()
                .map(|gpu| gpu.adapter_id)
                .collect(),
            nvidia: options.nvidia_sensors.then(NvidiaSensors::open).flatten(),
            last: None,
            cpu_times: HashMap::new(),
            #[cfg(windows)]
            counters: crate::windows::Counters::open(),
            options,
        })
    }

    /// Takes a sample of every resource.
    pub fn sample(&mut self) -> Snapshot {
        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| {
                u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
            });
        let elapsed = self.advance();
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.disks
            .refresh_specifics(true, DiskRefreshKind::nothing().with_io_usage());
        self.networks.refresh(true);
        #[cfg(windows)]
        if let Some(counters) = &self.counters {
            counters.collect();
        }

        let mut processes = self.refresh_processes(elapsed);
        let process_count = u32::try_from(processes.len()).unwrap_or(u32::MAX);
        sort_processes(&mut processes, ProcessSort::Cpu);
        processes.truncate(self.options.top_processes);

        Snapshot {
            timestamp_ms,
            uptime_seconds: System::uptime().unwrap_or(0),
            cpu: self.cpu(elapsed),
            memory: MemorySample {
                total_bytes: self.system.total_memory(),
                used_bytes: self.system.used_memory(),
                available_bytes: self.system.available_memory(),
                swap_total_bytes: self.system.total_swap(),
                swap_used_bytes: self.swap_used(),
            },
            gpus: self.gpus(),
            disks: self.disk_activity(elapsed),
            networks: self.network_activity(elapsed),
            sensors: self.sensors(),
            power: optimizer_system::power_status(),
            process_count,
            top_processes: processes,
        }
    }

    /// Lists every process. Rates need a previous call, like in [`Self::sample`].
    pub fn processes(&mut self) -> Vec<ProcessInfo> {
        let elapsed = self.advance();
        // Process load is relative to the processor time, which this refreshes.
        self.system.refresh_cpu_usage();
        self.refresh_processes(elapsed)
    }

    fn advance(&mut self) -> Option<Duration> {
        let now = Instant::now();
        self.last.replace(now).map(|last| now.duration_since(last))
    }

    fn refresh_processes(&mut self, elapsed: Option<Duration>) -> Vec<ProcessInfo> {
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_cpu()
                .with_memory()
                .with_disk_usage()
                .with_exe(UpdateKind::OnlyIfNotSet),
        );
        let cores = self.system.cpus().len().max(1) as f32;
        let previous = std::mem::take(&mut self.cpu_times);
        let mut current = HashMap::with_capacity(previous.len());
        let mut processes: Vec<ProcessInfo> = self
            .system
            .processes()
            .values()
            // Pid 0 on Windows is idle time, not a process.
            .filter(|process| process.pid().as_u32() != 0)
            .map(|process| {
                let disk = process.disk_usage();
                // The load reported by sysinfo on Windows is far too low, so it
                // is derived from the accumulated processor time instead.
                let key = (process.pid().as_u32(), process.start_time());
                let used = process.accumulated_cpu_time();
                current.insert(key, used);
                let before = previous.get(&key).copied().unwrap_or(used);
                let busy = used.saturating_sub(before) as f32;
                ProcessInfo {
                    pid: process.pid().as_u32(),
                    parent_pid: process.parent().map(sysinfo::Pid::as_u32),
                    name: process.name().to_string_lossy().into_owned(),
                    executable: process
                        .exe()
                        .filter(|path| !path.as_os_str().is_empty())
                        .map(|path| path.to_string_lossy().into_owned()),
                    cpu_percent: Reading::from_option(
                        elapsed.map(|elapsed| {
                            percent(busy / (elapsed.as_secs_f32() * 1_000.0) / cores * 100.0)
                        }),
                        UnavailableReason::NotYetSampled,
                    ),
                    memory_bytes: process.memory(),
                    read_bytes_per_second: per_second(disk.read_bytes, elapsed),
                    write_bytes_per_second: per_second(disk.written_bytes, elapsed),
                    started_at: process.start_time(),
                }
            })
            .collect();
        self.cpu_times = current;
        drop_stale_parents(&mut processes);
        processes
    }

    fn cpu(&self, elapsed: Option<Duration>) -> CpuSample {
        #[cfg(windows)]
        let frequency = Reading::from_option(
            self.counters
                .as_ref()
                .and_then(crate::windows::Counters::cpu_frequency_mhz),
            if elapsed.is_some() {
                UnavailableReason::QueryFailed
            } else {
                UnavailableReason::NotYetSampled
            },
        );
        #[cfg(target_os = "linux")]
        let frequency = Reading::from_option(
            crate::linux::cpu_frequency_mhz(std::path::Path::new("/")),
            UnavailableReason::NotExposedByHardware,
        );
        #[cfg(not(any(windows, target_os = "linux")))]
        let frequency = Reading::unavailable(UnavailableReason::NotSupportedByPlatform);

        CpuSample {
            usage_percent: Reading::from_option(
                elapsed.map(|_| percent(self.system.global_cpu_usage())),
                UnavailableReason::NotYetSampled,
            ),
            per_core_percent: elapsed.map_or_else(Vec::new, |_| {
                self.system
                    .cpus()
                    .iter()
                    .map(|cpu| percent(cpu.usage()))
                    .collect()
            }),
            frequency_mhz: frequency,
        }
    }

    fn swap_used(&self) -> u64 {
        // sysinfo reports committed memory beyond the physical one, not page file use.
        #[cfg(windows)]
        if let Some(share) = self
            .counters
            .as_ref()
            .and_then(crate::windows::Counters::page_file_share)
        {
            return (self.system.total_swap() as f64 * share) as u64;
        }
        self.system.used_swap()
    }

    fn gpus(&self) -> Vec<GpuSample> {
        #[cfg(windows)]
        if let Some(counters) = &self.counters {
            return counters.gpus(&self.adapters);
        }
        #[cfg(target_os = "linux")]
        return self
            .adapters
            .iter()
            .map(|id| crate::linux::gpu_sample(std::path::Path::new("/"), id))
            .collect();
        #[cfg(not(target_os = "linux"))]
        self.adapters
            .iter()
            .map(|id| GpuSample {
                adapter_id: id.clone(),
                usage_percent: Reading::unavailable(UnavailableReason::QueryFailed),
                dedicated_used_bytes: Reading::unavailable(UnavailableReason::QueryFailed),
                shared_used_bytes: Reading::unavailable(UnavailableReason::QueryFailed),
            })
            .collect()
    }

    fn disk_activity(&self, elapsed: Option<Duration>) -> Vec<DiskSample> {
        self.disks
            .iter()
            .map(|disk| {
                let usage = disk.usage();
                DiskSample {
                    mount_point: disk.mount_point().to_string_lossy().into_owned(),
                    read_bytes_per_second: per_second(usage.read_bytes, elapsed),
                    write_bytes_per_second: per_second(usage.written_bytes, elapsed),
                }
            })
            .collect()
    }

    fn network_activity(&self, elapsed: Option<Duration>) -> Vec<NetworkSample> {
        let mut networks: Vec<NetworkSample> = self
            .networks
            .iter()
            .map(|(name, data)| NetworkSample {
                interface: name.to_string_lossy().into_owned(),
                received_bytes_per_second: per_second(data.received(), elapsed),
                sent_bytes_per_second: per_second(data.transmitted(), elapsed),
            })
            .collect();
        networks.sort_by(|left, right| left.interface.cmp(&right.interface));
        networks
    }

    fn sensors(&self) -> Vec<SensorSample> {
        #[cfg(target_os = "linux")]
        let mut sensors = crate::linux::sensors(std::path::Path::new("/"));
        #[cfg(not(target_os = "linux"))]
        let mut sensors = Vec::new();
        if let Some(nvidia) = &self.nvidia {
            sensors.extend(nvidia.sample());
        }
        sensors
    }
}
