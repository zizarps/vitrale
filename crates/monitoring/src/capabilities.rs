use optimizer_shared::{Capability, CapabilityId, Reading, Snapshot, UnavailableReason};

/// Derives what this machine can measure from a real sample.
///
/// The sample must not be the first one, or every rate will look unavailable.
pub fn capabilities(snapshot: &Snapshot, nvidia_sensors: bool) -> Vec<Capability> {
    let sensor_fallback = if cfg!(target_os = "linux") || nvidia_sensors {
        UnavailableReason::NotExposedByHardware
    } else {
        UnavailableReason::DisabledByConfig
    };
    let sensors = &snapshot.sensors;

    CapabilityId::ALL
        .into_iter()
        .map(|id| {
            let state = match id {
                CapabilityId::CpuUsage => state_of([&snapshot.cpu.usage_percent]),
                CapabilityId::CpuFrequency => state_of([&snapshot.cpu.frequency_mhz]),
                CapabilityId::GpuUsage => {
                    state_of(snapshot.gpus.iter().map(|gpu| &gpu.usage_percent))
                }
                CapabilityId::GpuMemory => {
                    state_of(snapshot.gpus.iter().map(|gpu| &gpu.dedicated_used_bytes))
                }
                CapabilityId::DiskActivity => state_of(
                    snapshot
                        .disks
                        .iter()
                        .map(|disk| &disk.read_bytes_per_second),
                ),
                CapabilityId::NetworkActivity => state_of(
                    snapshot
                        .networks
                        .iter()
                        .map(|network| &network.received_bytes_per_second),
                ),
                CapabilityId::Temperatures => or_reason(
                    state_of(sensors.iter().map(|sensor| &sensor.temperature_celsius)),
                    sensors.is_empty(),
                    sensor_fallback,
                ),
                CapabilityId::Fans => or_reason(
                    either(
                        state_of(sensors.iter().map(|sensor| &sensor.fan_rpm)),
                        state_of(sensors.iter().map(|sensor| &sensor.fan_percent)),
                    ),
                    sensors.is_empty(),
                    sensor_fallback,
                ),
                CapabilityId::PowerDraw => or_reason(
                    state_of(sensors.iter().map(|sensor| &sensor.power_watts)),
                    sensors.is_empty(),
                    sensor_fallback,
                ),
                CapabilityId::Battery => Reading::from_option(
                    snapshot.power.battery.map(|_| true),
                    UnavailableReason::NotExposedByHardware,
                ),
            };
            Capability { id, state }
        })
        .collect()
}

/// Available when any reading is; otherwise the first reason found.
fn state_of<'a, T: 'a>(readings: impl IntoIterator<Item = &'a Reading<T>>) -> Reading<bool> {
    let mut first_reason = None;
    for reading in readings {
        match reading.reason() {
            None => return Reading::available(true),
            Some(reason) => first_reason = first_reason.or(Some(reason)),
        }
    }
    Reading::unavailable(first_reason.unwrap_or(UnavailableReason::NotExposedByHardware))
}

const fn either(left: Reading<bool>, right: Reading<bool>) -> Reading<bool> {
    match left {
        Reading::Available { .. } => left,
        Reading::Unavailable { .. } => right,
    }
}

const fn or_reason(
    state: Reading<bool>,
    no_sensors: bool,
    reason: UnavailableReason,
) -> Reading<bool> {
    if no_sensors {
        Reading::unavailable(reason)
    } else {
        state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_working_source_is_enough() {
        let missing = Reading::<u64>::unavailable(UnavailableReason::PermissionDenied);
        let present = Reading::available(1);
        assert_eq!(state_of([&missing, &present]), Reading::available(true));
        assert_eq!(
            state_of([&missing]).reason(),
            Some(UnavailableReason::PermissionDenied)
        );
        assert_eq!(
            state_of::<u64>([]).reason(),
            Some(UnavailableReason::NotExposedByHardware)
        );
    }
}
