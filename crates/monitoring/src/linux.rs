//! Linux counters read from sysfs. The root is a parameter to allow fixtures.

use std::path::Path;

use optimizer_shared::{GpuSample, Reading, SensorSample, SensorSource, UnavailableReason};
use optimizer_system::linux::{entries, read_attribute, read_number};

const NOT_EXPOSED: UnavailableReason = UnavailableReason::NotExposedByHardware;

/// Average of the current frequency of every online processor.
pub(crate) fn cpu_frequency_mhz(root: &Path) -> Option<u64> {
    let frequencies: Vec<u64> = entries(&root.join("sys/devices/system/cpu"))
        .iter()
        .filter_map(|cpu| read_number(&cpu.join("cpufreq/scaling_cur_freq")))
        .collect();
    let count = u64::try_from(frequencies.len()).ok()?;
    let total: u64 = frequencies.iter().sum();
    (total / 1_000).checked_div(count)
}

/// Load and memory of one DRM device. Only amdgpu publishes these attributes.
pub(crate) fn gpu_sample(root: &Path, adapter_id: &str) -> GpuSample {
    let device = root.join("sys/class/drm").join(adapter_id).join("device");
    let number = |name: &str| read_number(&device.join(name));
    GpuSample {
        adapter_id: adapter_id.to_owned(),
        usage_percent: Reading::from_option(
            number("gpu_busy_percent").map(|percent| percent.min(100) as f32),
            NOT_EXPOSED,
        ),
        dedicated_used_bytes: Reading::from_option(number("mem_info_vram_used"), NOT_EXPOSED),
        shared_used_bytes: Reading::from_option(number("mem_info_gtt_used"), NOT_EXPOSED),
    }
}

/// Every hwmon channel with a temperature, fan or power value.
///
/// Units follow Documentation/hwmon/sysfs-interface: millidegrees, RPM, microwatts.
pub(crate) fn sensors(root: &Path) -> Vec<SensorSample> {
    let mut found = Vec::new();
    for chip in entries(&root.join("sys/class/hwmon")) {
        let chip_name = read_attribute(&chip.join("name")).unwrap_or_default();
        let chip_id = chip.file_name().unwrap_or_default().to_string_lossy();
        for file in entries(&chip) {
            let file = file.file_name().unwrap_or_default().to_string_lossy();
            let Some(channel) = channel_name(&file) else {
                continue;
            };
            let Some(value) =
                read_attribute(&chip.join(&*file)).and_then(|text| text.parse::<f64>().ok())
            else {
                continue;
            };
            let label = read_attribute(&chip.join(format!("{channel}_label")))
                .unwrap_or_else(|| channel.to_owned());
            let mut sample = SensorSample {
                id: format!("{chip_id}:{channel}"),
                label: format!("{chip_name} {label}").trim().to_owned(),
                source: SensorSource::Hwmon,
                temperature_celsius: Reading::unavailable(NOT_EXPOSED),
                critical_celsius: Reading::unavailable(NOT_EXPOSED),
                power_watts: Reading::unavailable(NOT_EXPOSED),
                fan_rpm: Reading::unavailable(NOT_EXPOSED),
                fan_percent: Reading::unavailable(NOT_EXPOSED),
            };
            if channel.starts_with("temp") {
                sample.temperature_celsius = Reading::available((value / 1_000.0) as f32);
                sample.critical_celsius = Reading::from_option(
                    read_number(&chip.join(format!("{channel}_crit")))
                        .map(|millidegrees| millidegrees as f32 / 1_000.0),
                    NOT_EXPOSED,
                );
            } else if channel.starts_with("fan") {
                sample.fan_rpm = Reading::available(value.max(0.0) as u32);
            } else {
                sample.power_watts = Reading::available((value / 1_000_000.0) as f32);
            }
            found.push(sample);
        }
    }
    found
}

/// Returns `temp1` for `temp1_input`, `power1` for `power1_average`, and so on.
fn channel_name(file: &str) -> Option<&str> {
    let (channel, attribute) = file.split_once('_')?;
    let kind = channel.trim_end_matches(|digit: char| digit.is_ascii_digit());
    match (kind, attribute) {
        ("temp" | "fan" | "power", "input") | ("power", "average") => Some(channel),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn write(root: &Path, path: &str, content: &str) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().expect("parent")).expect("create directory");
        fs::write(path, content).expect("write fixture");
    }

    #[test]
    fn hwmon_units_are_converted() {
        let root = tempfile::tempdir().expect("tempdir");
        let chip = "sys/class/hwmon/hwmon2";
        write(root.path(), &format!("{chip}/name"), "amdgpu\n");
        write(root.path(), &format!("{chip}/temp1_input"), "61500\n");
        write(root.path(), &format!("{chip}/temp1_label"), "edge\n");
        write(root.path(), &format!("{chip}/temp1_crit"), "100000\n");
        write(root.path(), &format!("{chip}/fan1_input"), "1432\n");
        write(root.path(), &format!("{chip}/power1_average"), "38000000\n");
        write(root.path(), &format!("{chip}/in0_input"), "900\n");

        let found = sensors(root.path());
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].fan_rpm, Reading::available(1_432));
        assert_eq!(found[1].power_watts, Reading::available(38.0));
        assert_eq!(found[2].label, "amdgpu edge");
        assert_eq!(found[2].temperature_celsius, Reading::available(61.5));
        assert_eq!(found[2].critical_celsius, Reading::available(100.0));
    }

    #[test]
    fn subzero_temperature_is_valid() {
        let root = tempfile::tempdir().expect("tempdir");
        write(root.path(), "sys/class/hwmon/hwmon0/temp1_input", "-5000\n");
        assert_eq!(
            sensors(root.path())[0].temperature_celsius,
            Reading::available(-5.0)
        );
    }

    #[test]
    fn frequency_is_averaged() {
        let root = tempfile::tempdir().expect("tempdir");
        let cpu = "sys/devices/system/cpu";
        write(
            root.path(),
            &format!("{cpu}/cpu0/cpufreq/scaling_cur_freq"),
            "2000000\n",
        );
        write(
            root.path(),
            &format!("{cpu}/cpu1/cpufreq/scaling_cur_freq"),
            "4000000\n",
        );
        assert_eq!(cpu_frequency_mhz(root.path()), Some(3_000));
    }

    #[test]
    fn virtual_machine_without_sensors() {
        let root = tempfile::tempdir().expect("tempdir");
        assert!(sensors(root.path()).is_empty());
        assert_eq!(cpu_frequency_mhz(root.path()), None);
        assert_eq!(
            gpu_sample(root.path(), "card0").usage_percent.reason(),
            Some(NOT_EXPOSED)
        );
    }
}
