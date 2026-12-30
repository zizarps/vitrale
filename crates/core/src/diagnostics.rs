use optimizer_shared::{
    Finding, LocalizedText, PowerSource, Reading, Severity, Snapshot, SystemInfo,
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
                let usage = |p: &optimizer_shared::ProcessInfo| {
                    p.cpu_percent.value().copied().unwrap_or(0.0)
                };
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
    use optimizer_monitoring::{Sampler, SamplerOptions};
    use optimizer_shared::{Battery, StorageKind, UnavailableReason, VolumeInfo};

    use super::*;

    /// The real machine, changed to have nothing to report.
    fn healthy() -> (SystemInfo, Snapshot) {
        let mut info = optimizer_system::system_info().expect("system");
        info.volumes.clear();
        info.power.source = PowerSource::Ac;
        info.power.battery = None;
        info.uptime_seconds = 60;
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
}
