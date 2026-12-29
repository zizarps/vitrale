use nvml_wrapper::Nvml;
use nvml_wrapper::enum_wrappers::device::{TemperatureSensor, TemperatureThreshold};
use nvml_wrapper::error::NvmlError;
use optimizer_shared::{Reading, SensorSample, SensorSource, UnavailableReason};

/// NVIDIA sensors. Only created on request: polling NVML can keep the
/// discrete GPU of a hybrid laptop awake and drain its battery.
pub(crate) struct NvidiaSensors(Nvml);

impl NvidiaSensors {
    pub(crate) fn open() -> Option<Self> {
        match initialize() {
            Ok(nvml) => Some(Self(nvml)),
            Err(error) => {
                tracing::info!(%error, "NVIDIA sensors are not available");
                None
            }
        }
    }

    pub(crate) fn sample(&self) -> Vec<SensorSample> {
        let count = self.0.device_count().unwrap_or(0);
        (0..count)
            .filter_map(|index| {
                let device = self.0.device_by_index(index).ok()?;
                Some(SensorSample {
                    id: format!("nvml:{index}"),
                    label: device.name().unwrap_or_else(|_| "NVIDIA GPU".to_owned()),
                    source: SensorSource::Nvml,
                    temperature_celsius: reading(
                        device
                            .temperature(TemperatureSensor::Gpu)
                            .map(|celsius| celsius as f32),
                    ),
                    critical_celsius: reading(
                        device
                            .temperature_threshold(TemperatureThreshold::Slowdown)
                            .map(|celsius| celsius as f32),
                    ),
                    power_watts: reading(
                        device
                            .power_usage()
                            .map(|milliwatts| milliwatts as f32 / 1_000.0),
                    ),
                    fan_rpm: reading(device.fan_speed_rpm(0)),
                    fan_percent: reading(device.fan_speed(0)),
                })
            })
            .collect()
    }
}

#[cfg(windows)]
fn initialize() -> Result<Nvml, NvmlError> {
    // An absolute path, so that a DLL planted next to a portable executable is never loaded.
    let library = std::path::PathBuf::from(
        std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()),
    )
    .join(r"System32\nvml.dll");
    Nvml::builder().lib_path(library.as_os_str()).init()
}

#[cfg(not(windows))]
fn initialize() -> Result<Nvml, NvmlError> {
    Nvml::init()
}

fn reading<T>(result: Result<T, NvmlError>) -> Reading<T> {
    match result {
        Ok(value) => Reading::available(value),
        Err(NvmlError::NoPermission) => Reading::unavailable(UnavailableReason::PermissionDenied),
        // Laptops, for instance, leave fan control to the embedded controller.
        Err(
            NvmlError::NotSupported
            | NvmlError::InvalidArg
            | NvmlError::FailedToLoadSymbol(_)
            | NvmlError::FunctionNotFound,
        ) => Reading::unavailable(UnavailableReason::NotExposedByHardware),
        Err(_) => Reading::unavailable(UnavailableReason::QueryFailed),
    }
}
