use optimizer_core::{Config, DataPaths, InstallMode, SETTINGS};
use optimizer_shared::{
    Capability, GpuKind, LocalizedText, PowerSource, PowerStatus, ProcessInfo, ProcessNode,
    Reading, SensorSample, Snapshot, SystemInfo,
};

use crate::output::{Text, bytes, duration};

pub(crate) fn info(text: &mut Text<'_>, info: &SystemInfo) {
    let os = &info.os;
    let mut name = os.name.clone();
    if let Some(windows) = &os.windows {
        if let Some(version) = &windows.display_version {
            name.push_str(&format!(" {version}"));
        }
        let revision = windows
            .revision
            .map_or_else(String::new, |revision| format!(".{revision}"));
        name.push_str(&format!(" ({}{revision})", windows.build));
    } else {
        name.push_str(&format!(" {}", os.version));
    }
    text.field("label.system", &name);
    text.field("label.architecture", &os.architecture);
    if let Some(linux) = &os.linux {
        text.field("label.kernel", &os.kernel);
        text.field(
            "label.session",
            &format!(
                "{:?} / {:?} / systemd: {}",
                linux.desktop, linux.display_server, linux.systemd
            ),
        );
    }
    text.field("label.uptime", &duration(info.uptime_seconds));
    text.field("label.processor", &info.cpu.model);
    let physical = text.reading(&info.cpu.physical_cores, ToString::to_string);
    text.field(
        "label.cores",
        &format!("{physical} / {}", info.cpu.logical_cores),
    );
    text.field("label.memory", &bytes(info.memory.total_bytes));
    text.field("label.swap", &bytes(info.memory.swap_total_bytes));
    for gpu in &info.gpus {
        let kind = match gpu.kind {
            GpuKind::Integrated => format!(", {}", text.tr("gpu.integrated")),
            GpuKind::Discrete => format!(", {}", text.tr("gpu.discrete")),
            GpuKind::Unknown => String::new(),
        };
        let memory = text.reading(&gpu.dedicated_memory_bytes, |value| bytes(*value));
        let driver = text.reading(&gpu.driver, Clone::clone);
        let label = text.tr("label.driver");
        text.field(
            "label.gpu",
            &format!("{}{kind}, {memory}, {label} {driver}", gpu.name),
        );
    }
    for volume in &info.volumes {
        let space = text.format(
            &LocalizedText::new("status.free_of")
                .with("free", bytes(volume.available_bytes))
                .with("total", bytes(volume.total_bytes)),
        );
        text.field(
            "label.volume",
            &format!(
                "{} {} {:?}: {space}",
                volume.mount_point, volume.file_system, volume.kind
            ),
        );
    }
    let status = power(text, &info.power);
    text.field("label.power", &status);
}

fn power(text: &Text<'_>, status: &PowerStatus) -> String {
    let mut line = text.tr(match status.source {
        PowerSource::Ac => "power.ac",
        PowerSource::Battery => "power.battery",
        PowerSource::Unknown => "power.unknown",
    });
    if let Some(battery) = status.battery {
        if let Some(percent) = battery.percent {
            line.push_str(&format!(", {percent} %"));
        }
        if battery.charging {
            line.push_str(&format!(", {}", text.tr("power.charging")));
        }
    }
    line
}

pub(crate) fn snapshot(text: &mut Text<'_>, snapshot: &Snapshot) {
    let usage = text.reading(&snapshot.cpu.usage_percent, |value| format!("{value:.1} %"));
    let frequency = text.reading(&snapshot.cpu.frequency_mhz, |value| format!("{value} MHz"));
    text.field("label.processor", &format!("{usage}, {frequency}"));
    let memory = &snapshot.memory;
    let line = used_of(text, memory.used_bytes, memory.total_bytes);
    text.field("label.memory", &line);
    let line = used_of(text, memory.swap_used_bytes, memory.swap_total_bytes);
    text.field("label.swap", &line);
    for gpu in &snapshot.gpus {
        let usage = text.reading(&gpu.usage_percent, |value| format!("{value:.1} %"));
        let memory = text.reading(&gpu.dedicated_used_bytes, |value| bytes(*value));
        text.field(
            "label.gpu",
            &format!("{}: {usage}, VRAM {memory}", gpu.adapter_id),
        );
    }
    for disk in &snapshot.disks {
        let line = rates(
            text,
            &disk.read_bytes_per_second,
            &disk.write_bytes_per_second,
        );
        text.field("label.disk_io", &format!("{} {line}", disk.mount_point));
    }
    let idle = |reading: &Reading<u64>| reading.value() == Some(&0);
    for network in &snapshot.networks {
        // Windows lists many virtual filters that never carry traffic.
        if idle(&network.received_bytes_per_second) && idle(&network.sent_bytes_per_second) {
            continue;
        }
        let line = rates(
            text,
            &network.received_bytes_per_second,
            &network.sent_bytes_per_second,
        );
        text.field("label.network_io", &format!("{} {line}", network.interface));
    }
    for item in &snapshot.sensors {
        let line = sensor(text, item);
        text.field("label.sensor", &line);
    }
    let status = power(text, &snapshot.power);
    text.field("label.power", &status);
    text.field("label.processes", &snapshot.process_count.to_string());
    if !snapshot.top_processes.is_empty() {
        text.line("");
        process_list(text, &snapshot.top_processes);
    }
    text.line("");
}

fn used_of(text: &Text<'_>, used: u64, total: u64) -> String {
    let percent = if total == 0 {
        0.0
    } else {
        used as f64 / total as f64 * 100.0
    };
    text.format(
        &LocalizedText::new("status.used_of")
            .with("used", bytes(used))
            .with("total", bytes(total))
            .with("percent", format!("{percent:.0}")),
    )
}

fn rate(reading: &Reading<u64>) -> String {
    reading
        .value()
        .map_or_else(|| "—".to_owned(), |value| format!("{}/s", bytes(*value)))
}

fn rates(text: &Text<'_>, first: &Reading<u64>, second: &Reading<u64>) -> String {
    match (first.reason(), second.reason()) {
        (Some(reason), Some(_)) => format!("— ({})", text.tr(reason.key())),
        _ => format!("{} / {}", rate(first), rate(second)),
    }
}

fn sensor(text: &Text<'_>, sensor: &SensorSample) -> String {
    // A sensor chip rarely provides everything, so only real values are listed.
    let mut parts = Vec::new();
    if let Some(celsius) = sensor.temperature_celsius.value() {
        parts.push(format!("{celsius:.0} °C"));
    }
    if let Some(watts) = sensor.power_watts.value() {
        parts.push(format!("{watts:.1} W"));
    }
    if let Some(rpm) = sensor.fan_rpm.value() {
        parts.push(format!("{} {rpm} RPM", text.tr("label.fan")));
    }
    if let Some(percent) = sensor.fan_percent.value() {
        parts.push(format!("{} {percent} %", text.tr("label.fan")));
    }
    format!("{}: {}", sensor.label, parts.join(", "))
}

fn process_header(text: &mut Text<'_>) {
    let name = text.tr("label.name");
    let memory = text.tr("label.memory");
    let disk = text.tr("label.disk_io");
    text.line(&format!(
        "{:>8} {:>7} {memory:>11} {disk:>26}  {name}",
        "PID", "CPU"
    ));
}

fn process_line(process: &ProcessInfo, depth: usize) -> String {
    let cpu = process
        .cpu_percent
        .value()
        .map_or_else(|| "—".to_owned(), |value| format!("{value:.1} %"));
    let disk = format!(
        "{} / {}",
        rate(&process.read_bytes_per_second),
        rate(&process.write_bytes_per_second)
    );
    format!(
        "{:>8} {cpu:>7} {:>11} {disk:>26}  {}{}",
        process.pid,
        bytes(process.memory_bytes),
        "  ".repeat(depth),
        process.name.replace('\n', " ")
    )
}

pub(crate) fn process_list(text: &mut Text<'_>, processes: &[ProcessInfo]) {
    process_header(text);
    for process in processes {
        text.line(&process_line(process, 0));
    }
}

pub(crate) fn process_tree(text: &mut Text<'_>, tree: &[ProcessNode]) {
    process_header(text);
    let mut pending: Vec<(&ProcessNode, usize)> = tree.iter().rev().map(|node| (node, 0)).collect();
    while let Some((node, depth)) = pending.pop() {
        text.line(&process_line(&node.process, depth));
        pending.extend(node.children.iter().rev().map(|child| (child, depth + 1)));
    }
}

pub(crate) fn capabilities(text: &mut Text<'_>, capabilities: &[Capability]) {
    for capability in capabilities {
        let state = text.reading(&capability.state, |_| text.tr("status.available"));
        text.field(capability.id.key(), &state);
    }
}

pub(crate) fn config(text: &mut Text<'_>, config: &Config) {
    let values = serde_json::to_value(config).unwrap_or_default();
    for setting in SETTINGS {
        let value = values.pointer(&format!("/{}", setting.name.replace('.', "/")));
        let value = value.map_or_else(String::new, |value| {
            value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned)
        });
        text.line(&format!(
            "{:<30} {value:<8} [{}]",
            setting.name, setting.accepts
        ));
    }
}

pub(crate) fn paths(text: &mut Text<'_>, paths: &DataPaths) {
    let mode = text.tr(match paths.mode {
        InstallMode::Portable => "mode.portable",
        InstallMode::Installed => "mode.installed",
        InstallMode::Custom => "mode.custom",
    });
    let line = text.format(
        &LocalizedText::new("config.path")
            .with("path", paths.root.display())
            .with("mode", mode),
    );
    text.line(&line);
}

pub(crate) fn saved(text: &mut Text<'_>, name: &str, value: &str) {
    let line = text.format(
        &LocalizedText::new("config.saved")
            .with("setting", name)
            .with("value", value),
    );
    text.line(&line);
}
