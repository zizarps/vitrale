use vitrale_core::{Config, DataPaths, GameEvent, InstallMode, SETTINGS};
use vitrale_shared::{
    Capability, ChangeRecord, CleanupReport, Finding, GameProfile, GpuKind, InstalledApp,
    LocalizedText, Optimization, PowerSource, PowerStatus, ProcessInfo, ProcessNode, Reading,
    RecordStatus, SensorSample, Snapshot, StartupEntry, SystemInfo, ValueChange,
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
    let speed = text.reading(&info.memory.speed, |speed| {
        format!("{} / {} MT/s", speed.configured_mts, speed.rated_mts)
    });
    text.field("label.memory_speed", &speed);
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
    if let Reading::Available { value: monitors } = &info.monitors {
        for monitor in monitors {
            let gpu = info
                .gpus
                .iter()
                .find(|gpu| gpu.adapter_id == monitor.adapter_id)
                .map_or_else(String::new, |gpu| format!(", {}", gpu.name));
            text.field(
                "label.monitor",
                &format!(
                    "{}, {}x{}, {} / {} Hz{gpu}",
                    monitor.name,
                    monitor.width,
                    monitor.height,
                    monitor.refresh_hz,
                    monitor.max_refresh_hz
                ),
            );
        }
    } else {
        let reason = text.reading(&info.monitors, |_| String::new());
        text.field("label.monitor", &reason);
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

pub(crate) fn findings(text: &mut Text<'_>, findings: &[Finding]) {
    if findings.is_empty() {
        text.line(&text.tr("diagnosis.none"));
    }
    for finding in findings {
        let line = format!(
            "{}: {}",
            text.tr(finding.severity.key()),
            text.format(&finding.message)
        );
        text.line(&line);
    }
}

fn value_changes(text: &mut Text<'_>, changes: &[ValueChange]) {
    for change in changes {
        let missing = text.tr("changes.missing_value");
        let from = change.from.as_ref().unwrap_or(&missing);
        let to = change.to.as_ref().unwrap_or(&missing);
        // Whole files are values too, and only their name is useful here.
        let line = if from.contains('\n') || to.contains('\n') {
            format!("    {}", change.target)
        } else {
            format!("    {}: {from} -> {to}", change.target)
        };
        text.line(&line);
    }
}

pub(crate) fn optimizations(text: &mut Text<'_>, list: &[Optimization]) {
    for item in list {
        let line = format!(
            "{} [{}]\n  {}: {}\n  {} / {}",
            item.id,
            text.tr(item.state.key()),
            text.tr(&format!("optimization.{}.name", item.id)),
            text.tr(&format!("optimization.{}.description", item.id)),
            text.tr(item.category.key()),
            text.tr(item.risk.key()),
        );
        text.line(&line);
        value_changes(text, &item.changes);
    }
}

pub(crate) fn preview(text: &mut Text<'_>, list: &[Optimization]) {
    optimizations(text, list);
    text.line(&text.tr("changes.preview"));
}

/// Name of an optimization, or the technical subject of any other change.
fn subject(text: &Text<'_>, subject: &str) -> String {
    let key = format!("optimization.{subject}.name");
    let name = text.tr(&key);
    if name == key {
        subject.to_owned()
    } else {
        name
    }
}

pub(crate) fn unchanged(text: &mut Text<'_>, id: &str) {
    let message = LocalizedText::new("changes.already").with("item", subject(text, id));
    text.line(&text.format(&message));
}

pub(crate) fn changed(text: &mut Text<'_>, record: &ChangeRecord) {
    let key = if record.status == RecordStatus::Restored {
        "changes.restored"
    } else {
        "changes.applied"
    };
    let message = LocalizedText::new(key)
        .with("item", subject(text, &record.subject))
        .with("record", &record.id);
    text.line(&text.format(&message));
}

pub(crate) fn history(text: &mut Text<'_>, history: &[ChangeRecord]) {
    if history.is_empty() {
        text.line(&text.tr("changes.none"));
    }
    for record in history {
        let line = format!(
            "{} [{}] {}",
            record.id,
            text.tr(record.status.key()),
            subject(text, &record.subject)
        );
        text.line(&line);
        value_changes(text, &record.changes);
    }
}

pub(crate) fn cleanup(text: &mut Text<'_>, reports: &[CleanupReport], deleted: bool) {
    if reports.is_empty() {
        text.line(&text.tr("cleanup.nothing"));
        return;
    }
    for report in reports {
        let count = |key: &str, count: u64| LocalizedText::new(key).with("count", count);
        let mut line = format!(
            "{} ({}{}): {}",
            text.tr(&format!("cleanup.{}.name", report.id)),
            report.id,
            if report.default {
                String::new()
            } else {
                format!(", {}", text.tr("cleanup.optional"))
            },
            text.format(&count("cleanup.found", report.items).with("size", bytes(report.bytes)))
        );
        for (key, value) in [
            ("cleanup.skipped", report.skipped),
            ("cleanup.failed", report.failed),
        ] {
            if value > 0 {
                line.push_str(", ");
                line.push_str(&text.format(&count(key, value)));
            }
        }
        text.line(&line);
        text.line(&format!(
            "    {}",
            text.tr(&format!("cleanup.{}.description", report.id))
        ));
    }
    if !deleted {
        text.line(&text.tr("cleanup.irreversible"));
    }
}

pub(crate) fn startup(text: &mut Text<'_>, entries: &[StartupEntry]) {
    for entry in entries {
        let mut state = text.tr(if entry.enabled {
            "startup.enabled"
        } else {
            "startup.disabled"
        });
        if !entry.can_change {
            state = format!("{state}; {}", text.tr("startup.needs_admin"));
        }
        text.line(&format!("{} [{state}]\n    {}", entry.id, entry.command));
    }
}

pub(crate) fn apps(text: &mut Text<'_>, apps: &[InstalledApp]) {
    for app in apps {
        text.line(&format!(
            "{:<50} {:<20} {:>10}",
            app.name,
            app.version.as_deref().unwrap_or("—"),
            app.size_bytes.map_or_else(|| "—".to_owned(), bytes)
        ));
    }
}

pub(crate) fn games(text: &mut Text<'_>, games: &[GameProfile]) {
    if games.is_empty() {
        text.line(&text.tr("games.none"));
    }
    for game in games {
        text.line(&format!(
            "{}: {}",
            game.process,
            game.optimizations.join(", ")
        ));
    }
}

pub(crate) fn game_event(text: &mut Text<'_>, event: &GameEvent) {
    let message = match event {
        GameEvent::Started { process, applied } => LocalizedText::new("games.started")
            .with("process", process)
            .with("count", applied.len()),
        GameEvent::Ended { process, restored } => LocalizedText::new("games.ended")
            .with("process", process)
            .with("count", restored.len()),
        GameEvent::Failed { item, detail } => LocalizedText::new("games.failed")
            .with("item", item)
            .with("detail", detail),
    };
    text.line(&text.format(&message));
}

/// A translated message with one value.
pub(crate) fn message(text: &mut Text<'_>, key: &str, name: &str, value: &str) {
    text.line(&text.format(&LocalizedText::new(key).with(name, value)));
}
