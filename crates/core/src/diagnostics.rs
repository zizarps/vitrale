use vitrale_shared::{
    Finding, GpuInfo, GpuKind, LocalizedText, MonitorInfo, PowerSource, Reading, Severity,
    Snapshot, SystemInfo,
};

const GIB: u64 = 1 << 30;

fn percent(part: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        part as f64 * 100.0 / total as f64
    }
}

fn gib(bytes: u64) -> String {
    format!("{:.1} GiB", bytes as f64 / GIB as f64)
}

/// Whether `maximum` is above `current` by more than rounding.
fn exceeds(maximum: u32, current: u32) -> bool {
    u64::from(maximum) * 20 > u64::from(current) * 21
}

/// Finds a desktop computer whose discrete adapter has no monitor.
///
/// Laptops are left out: their screen and often their connectors belong to the
/// integrated adapter, and the user cannot change that.
fn monitor_on_wrong_gpu<'a>(
    info: &'a SystemInfo,
    monitors: &'a [MonitorInfo],
) -> Option<(&'a MonitorInfo, &'a GpuInfo)> {
    if info.power.battery.is_some() || monitors.iter().any(|monitor| monitor.internal) {
        return None;
    }
    let gpu_of = |monitor: &MonitorInfo| {
        info.gpus
            .iter()
            .find(|gpu| gpu.adapter_id == monitor.adapter_id)
    };
    if !monitors
        .iter()
        .all(|monitor| gpu_of(monitor).is_some_and(|gpu| gpu.kind == GpuKind::Integrated))
    {
        return None;
    }
    let discrete = info.gpus.iter().find(|gpu| gpu.kind == GpuKind::Discrete)?;
    Some((monitors.first()?, discrete))
}

/// Draws conclusions from one description and one sample of the machine.
///
/// Every finding states the measured values, and a missing reading never
/// produces one. The most important come first.
pub(crate) fn diagnose(info: &SystemInfo, sample: &Snapshot) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut add = |severity, message| findings.push(Finding { severity, message });

    for volume in &info.volumes {
        // Read-only images such as snaps are always full.
        if volume.total_bytes < 8 * GIB {
            continue;
        }
        let free = percent(volume.available_bytes, volume.total_bytes);
        let severity = if volume.available_bytes < 5 * GIB && free < 5.0 {
            Severity::Critical
        } else if volume.available_bytes < 20 * GIB && free < 10.0 {
            Severity::Warning
        } else {
            continue;
        };
        add(
            severity,
            LocalizedText::new("finding.low_disk_space")
                .with("volume", &volume.mount_point)
                .with("free", gib(volume.available_bytes))
                .with("total", gib(volume.total_bytes)),
        );
    }

    let memory = percent(sample.memory.used_bytes, sample.memory.total_bytes);
    if memory >= 90.0 {
        let mut message = LocalizedText::new("finding.high_memory")
            .with("percent", format!("{memory:.0}"))
            .with("process", "—")
            .with("used", "—");
        if let Some(process) = sample
            .top_processes
            .iter()
            .max_by_key(|process| process.memory_bytes)
        {
            message = message
                .with("process", &process.name)
                .with("used", gib(process.memory_bytes));
        }
        add(Severity::Warning, message);
    }

    if let Reading::Available { value } = sample.cpu.usage_percent
        && value >= 90.0
    {
        let process = sample
            .top_processes
            .iter()
            .max_by(|a, b| {
                let usage =
                    |p: &vitrale_shared::ProcessInfo| p.cpu_percent.value().copied().unwrap_or(0.0);
                usage(a).total_cmp(&usage(b))
            })
            .map_or("—", |process| process.name.as_str());
        add(
            Severity::Info,
            LocalizedText::new("finding.high_cpu")
                .with("percent", format!("{value:.0}"))
                .with("process", process),
        );
    }

    if let Some(battery) = &info.power.battery
        && info.power.source == PowerSource::Battery
    {
        if let Some(charge) = battery.percent.filter(|charge| *charge <= 15) {
            add(
                Severity::Warning,
                LocalizedText::new("finding.low_battery").with("percent", charge),
            );
        } else {
            add(Severity::Info, LocalizedText::new("finding.on_battery"));
        }
    }

    let speed = info.memory.speed.value();
    // The two readings can differ by rounding: 2933 and 2934.
    if let Some(speed) = speed.filter(|speed| exceeds(speed.rated_mts, speed.configured_mts)) {
        add(
            Severity::Info,
            LocalizedText::new("finding.slow_memory")
                .with("speed", speed.configured_mts)
                .with("rated", speed.rated_mts),
        );
    }

    let monitors = info.monitors.value().map_or(&[][..], Vec::as_slice);
    // On battery, a laptop lowers the refresh rate on purpose.
    if info.power.source != PowerSource::Battery {
        for monitor in monitors {
            if !monitor.dynamic_refresh && exceeds(monitor.max_refresh_hz, monitor.refresh_hz) {
                add(
                    Severity::Info,
                    LocalizedText::new("finding.low_refresh_rate")
                        .with("monitor", &monitor.name)
                        .with("refresh", monitor.refresh_hz)
                        .with("maximum", monitor.max_refresh_hz),
                );
            }
        }
    }

    if let Some((monitor, gpu)) = monitor_on_wrong_gpu(info, monitors) {
        add(
            Severity::Warning,
            LocalizedText::new("finding.monitor_on_integrated_gpu")
                .with("monitor", &monitor.name)
                .with("gpu", &gpu.name),
        );
    }

    let days = info.uptime_seconds / 86_400;
    if days >= 14 {
        add(
            Severity::Info,
            LocalizedText::new("finding.long_uptime").with("days", days),
        );
    }

    findings.sort_by_key(|finding| std::cmp::Reverse(finding.severity));
    findings
}

#[cfg(test)]
mod tests {
    use vitrale_monitoring::{Sampler, SamplerOptions};
    use vitrale_shared::{Battery, MemorySpeed, StorageKind, UnavailableReason, VolumeInfo};

    use super::*;

    /// The real machine, changed to have nothing to report.
    fn healthy() -> (SystemInfo, Snapshot) {
        let mut info = vitrale_system::system_info().expect("system");
        info.volumes.clear();
        info.power.source = PowerSource::Ac;
        info.power.battery = None;
        info.uptime_seconds = 60;
        info.gpus.clear();
        info.monitors = Reading::available(Vec::new());
        info.memory.speed = Reading::unavailable(UnavailableReason::NotExposedByHardware);
        let mut sample = Sampler::new(SamplerOptions {
            top_processes: 3,
            nvidia_sensors: false,
        })
        .expect("sampler")
        .sample();
        sample.memory.total_bytes = 100;
        sample.memory.used_bytes = 50;
        sample.cpu.usage_percent = Reading::unavailable(UnavailableReason::NotYetSampled);
        (info, sample)
    }

    fn volume(total: u64, available: u64) -> VolumeInfo {
        VolumeInfo {
            name: String::new(),
            mount_point: "X:".to_owned(),
            file_system: String::new(),
            kind: StorageKind::Unknown,
            removable: false,
            total_bytes: total * GIB,
            available_bytes: available * GIB,
        }
    }

    fn gpu(adapter_id: &str, kind: GpuKind) -> GpuInfo {
        GpuInfo {
            adapter_id: adapter_id.to_owned(),
            name: adapter_id.to_owned(),
            vendor_id: 0,
            device_id: 0,
            kind,
            dedicated_memory_bytes: Reading::available(0),
            driver: Reading::available(String::new()),
        }
    }

    fn monitor(adapter_id: &str, refresh_hz: u32, max_refresh_hz: u32) -> MonitorInfo {
        MonitorInfo {
            name: "Monitor".to_owned(),
            adapter_id: adapter_id.to_owned(),
            internal: false,
            width: 1920,
            height: 1080,
            refresh_hz,
            max_refresh_hz,
            dynamic_refresh: false,
        }
    }

    fn keys(findings: &[Finding]) -> Vec<&str> {
        findings.iter().map(|f| f.message.key.as_str()).collect()
    }

    #[test]
    fn a_healthy_machine_has_no_findings() {
        let (info, sample) = healthy();
        assert!(diagnose(&info, &sample).is_empty());
    }

    #[test]
    fn disk_space_considers_size_and_share() {
        let (mut info, sample) = healthy();
        // 5 % of a large disk is plenty, and small images are always full.
        info.volumes = vec![volume(4_000, 200), volume(1, 0), volume(30, 15)];
        assert!(diagnose(&info, &sample).is_empty());
        info.volumes = vec![volume(500, 15), volume(500, 2)];
        let findings = diagnose(&info, &sample);
        assert_eq!(findings[0].severity, Severity::Critical);
        assert_eq!(findings[0].message.params["free"], "2.0 GiB");
        assert_eq!(findings[1].severity, Severity::Warning);
    }

    #[test]
    fn load_battery_and_uptime() {
        let (mut info, mut sample) = healthy();
        sample.memory.used_bytes = 95;
        sample.cpu.usage_percent = Reading::available(99.0);
        info.uptime_seconds = 20 * 86_400;
        info.power.source = PowerSource::Battery;
        info.power.battery = Some(Battery {
            percent: Some(10),
            charging: false,
        });
        let findings = diagnose(&info, &sample);
        assert_eq!(
            keys(&findings),
            [
                "finding.high_memory",
                "finding.low_battery",
                "finding.high_cpu",
                "finding.long_uptime"
            ]
        );
    }

    #[test]
    fn memory_below_its_speed() {
        let (mut info, sample) = healthy();
        let mut found = |configured_mts, rated_mts| {
            info.memory.speed = Reading::available(MemorySpeed {
                configured_mts,
                rated_mts,
            });
            diagnose(&info, &sample).len()
        };
        assert_eq!(found(2133, 3200), 1);
        assert_eq!(found(3200, 3200), 0);
        assert_eq!(found(2933, 2934), 0);
        // Above its declared speed.
        assert_eq!(found(3600, 3200), 0);
    }

    #[test]
    fn refresh_rate_below_the_maximum() {
        let (mut info, sample) = healthy();
        let mut dynamic = monitor("a", 60, 120);
        dynamic.dynamic_refresh = true;
        info.monitors =
            Reading::available(vec![monitor("a", 60, 144), monitor("a", 143, 144), dynamic]);
        let findings = diagnose(&info, &sample);
        assert_eq!(keys(&findings), ["finding.low_refresh_rate"]);
        assert_eq!(findings[0].message.params["maximum"], "144");

        info.power.source = PowerSource::Battery;
        assert!(diagnose(&info, &sample).is_empty());
    }

    #[test]
    fn monitor_connected_to_the_motherboard() {
        let (mut info, sample) = healthy();
        info.gpus = vec![
            gpu("integrated", GpuKind::Integrated),
            gpu("discrete", GpuKind::Discrete),
        ];
        info.monitors = Reading::available(vec![monitor("integrated", 60, 60)]);
        let findings = diagnose(&info, &sample);
        assert_eq!(keys(&findings), ["finding.monitor_on_integrated_gpu"]);
        assert_eq!(findings[0].message.params["gpu"], "discrete");

        // A laptop.
        let mut laptop = info.clone();
        laptop.power.battery = Some(Battery {
            percent: Some(100),
            charging: false,
        });
        assert!(diagnose(&laptop, &sample).is_empty());

        // One of the monitors is well connected.
        let mut both = info.clone();
        both.monitors = Reading::available(vec![
            monitor("integrated", 60, 60),
            monitor("discrete", 60, 60),
        ]);
        assert!(diagnose(&both, &sample).is_empty());

        // The system does not say which adapter is which.
        let mut unknown = info.clone();
        unknown.gpus[0].kind = GpuKind::Unknown;
        assert!(diagnose(&unknown, &sample).is_empty());

        // Without a discrete adapter there is nothing better.
        info.gpus.pop();
        assert!(diagnose(&info, &sample).is_empty());
    }
}
