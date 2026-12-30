use std::fmt::Display;
use std::io::ErrorKind;
use std::ops::RangeInclusive;
use std::path::Path;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use vitrale_engine::storage::write_atomic;

use crate::CoreError;

const SCHEMA_VERSION: i64 = 1;
const INTERVAL_MS: RangeInclusive<u64> = 250..=60_000;
const TOP_PROCESSES: RangeInclusive<usize> = 0..=100;

/// Language of the interface.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Language {
    /// Follow the system.
    #[default]
    #[serde(rename = "auto")]
    Auto,
    /// English.
    #[serde(rename = "en")]
    En,
    /// Spanish.
    #[serde(rename = "es")]
    Es,
    /// Brazilian Portuguese.
    #[serde(rename = "pt-BR")]
    PtBr,
}

/// Detail of the log file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum FileLogLevel {
    /// No log file. Default, so the application leaves nothing behind.
    #[default]
    Off,
    /// Problems only.
    Warn,
    /// Normal operation.
    Info,
    /// Everything.
    Debug,
}

/// Sampling settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(default, deny_unknown_fields)]
pub struct MonitoringConfig {
    /// Milliseconds between samples.
    pub interval_ms: u64,
    /// Processes included in each snapshot.
    pub top_processes: usize,
    /// Query NVIDIA sensors, which may keep a hybrid laptop GPU awake.
    pub nvidia_sensors: bool,
}

impl Default for MonitoringConfig {
    fn default() -> Self {
        Self {
            interval_ms: 1_000,
            top_processes: 5,
            nvidia_sensors: false,
        }
    }
}

/// Appearance of the graphical interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(default, deny_unknown_fields)]
pub struct InterfaceConfig {
    /// Draw glass. Otherwise, surfaces have solid colors.
    pub transparency: bool,
}

impl Default for InterfaceConfig {
    fn default() -> Self {
        Self { transparency: true }
    }
}

/// Updates of the installed desktop application.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(default, deny_unknown_fields)]
pub struct UpdatesConfig {
    /// Look for new versions and install them when the application closes.
    pub automatic: bool,
}

impl Default for UpdatesConfig {
    fn default() -> Self {
        Self { automatic: true }
    }
}

/// Logging settings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(default, deny_unknown_fields)]
pub struct LoggingConfig {
    /// Detail of the log file.
    pub file: FileLogLevel,
}

/// User configuration, stored as TOML.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Version of the file format.
    pub schema_version: i64,
    /// Interface language.
    pub language: Language,
    /// Appearance.
    pub interface: InterfaceConfig,
    /// Sampling.
    pub monitoring: MonitoringConfig,
    /// Logging.
    pub logging: LoggingConfig,
    /// Updates.
    pub updates: UpdatesConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            language: Language::default(),
            interface: InterfaceConfig::default(),
            monitoring: MonitoringConfig::default(),
            logging: LoggingConfig::default(),
            updates: UpdatesConfig::default(),
        }
    }
}

/// Name and accepted values of a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Setting {
    /// Dotted name.
    pub name: &'static str,
    /// Accepted values, in a notation that needs no translation.
    pub accepts: &'static str,
}

/// Every setting that can be changed by name.
pub const SETTINGS: [Setting; 7] = [
    Setting {
        name: "language",
        accepts: "auto | en | es | pt-BR",
    },
    Setting {
        name: "monitoring.interval_ms",
        accepts: "250..60000",
    },
    Setting {
        name: "monitoring.top_processes",
        accepts: "0..100",
    },
    Setting {
        name: "monitoring.nvidia_sensors",
        accepts: "true | false",
    },
    Setting {
        name: "logging.file",
        accepts: "off | warn | info | debug",
    },
    Setting {
        name: "interface.transparency",
        accepts: "true | false",
    },
    Setting {
        name: "updates.automatic",
        accepts: "true | false",
    },
];

impl Config {
    /// Reads the file, or returns the defaults when it does not exist.
    ///
    /// A damaged file is an error and is never replaced, so nothing is lost.
    pub fn load(path: &Path) -> Result<Self, CoreError> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(CoreError::io(path)(error)),
        };
        let invalid = |detail: String| CoreError::ConfigInvalid {
            path: path.to_owned(),
            detail,
        };

        // Checked first: a newer file may contain fields this version rejects.
        let table: toml::Table = text
            .parse()
            .map_err(|error: toml::de::Error| invalid(error.to_string()))?;
        if let Some(found) = table
            .get("schema_version")
            .and_then(toml::Value::as_integer)
            && found > SCHEMA_VERSION
        {
            return Err(CoreError::ConfigTooNew {
                path: path.to_owned(),
                found,
                supported: SCHEMA_VERSION,
            });
        }

        let config: Self = toml::from_str(&text).map_err(|error| invalid(error.to_string()))?;
        config.validate()?;
        Ok(config)
    }

    /// Validates and writes the file atomically.
    pub fn save(&self, path: &Path) -> Result<(), CoreError> {
        self.validate()?;
        let text = toml::to_string_pretty(self).map_err(|error| CoreError::ConfigInvalid {
            path: path.to_owned(),
            detail: error.to_string(),
        })?;
        write_atomic(path, text.as_bytes()).map_err(CoreError::io(path))
    }

    /// Changes one setting by its dotted name.
    pub fn set(&mut self, name: &str, value: &str) -> Result<(), CoreError> {
        let setting = SETTINGS
            .iter()
            .find(|setting| setting.name == name)
            .ok_or_else(|| CoreError::UnknownSetting(name.to_owned()))?;
        let mut updated = self.clone();
        match setting.name {
            "language" => updated.language = parse_name(setting, value)?,
            "monitoring.interval_ms" => updated.monitoring.interval_ms = parse(setting, value)?,
            "monitoring.top_processes" => {
                updated.monitoring.top_processes = parse(setting, value)?;
            }
            "monitoring.nvidia_sensors" => {
                updated.monitoring.nvidia_sensors = parse(setting, value)?;
            }
            "interface.transparency" => {
                updated.interface.transparency = parse(setting, value)?;
            }
            "updates.automatic" => updated.updates.automatic = parse(setting, value)?,
            "logging.file" => updated.logging.file = parse_name(setting, value)?,
            _ => return Err(CoreError::UnknownSetting(name.to_owned())),
        }
        updated.validate()?;
        *self = updated;
        Ok(())
    }

    fn validate(&self) -> Result<(), CoreError> {
        in_range(&SETTINGS[1], &INTERVAL_MS, self.monitoring.interval_ms)?;
        in_range(&SETTINGS[2], &TOP_PROCESSES, self.monitoring.top_processes)
    }
}

fn invalid_value(setting: &Setting, value: impl Display) -> CoreError {
    CoreError::InvalidValue {
        setting: setting.name.to_owned(),
        value: value.to_string(),
        expected: setting.accepts.to_owned(),
    }
}

fn parse<T: FromStr>(setting: &Setting, value: &str) -> Result<T, CoreError> {
    value.parse().map_err(|_| invalid_value(setting, value))
}

/// Parses an enumeration using the same names as the configuration file.
fn parse_name<T: for<'de> Deserialize<'de>>(
    setting: &Setting,
    value: &str,
) -> Result<T, CoreError> {
    toml::Value::String(value.to_owned())
        .try_into()
        .map_err(|_| invalid_value(setting, value))
}

fn in_range<T: PartialOrd + Display + Copy>(
    setting: &Setting,
    range: &RangeInclusive<T>,
    value: T,
) -> Result<(), CoreError> {
    if range.contains(&value) {
        Ok(())
    } else {
        Err(invalid_value(setting, value))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn load(text: &str) -> (Result<Config, CoreError>, String) {
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("config.toml");
        fs::write(&path, text).expect("write");
        let result = Config::load(&path);
        (result, fs::read_to_string(&path).expect("read back"))
    }

    #[test]
    fn missing_file_means_defaults_and_creates_nothing() {
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("config.toml");
        assert_eq!(Config::load(&path).expect("defaults"), Config::default());
        assert!(!path.exists());
    }

    #[test]
    fn changes_survive_a_round_trip() {
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("config.toml");
        let mut config = Config::default();
        config.set("language", "pt-BR").expect("language");
        config
            .set("monitoring.interval_ms", "500")
            .expect("interval");
        config.set("monitoring.top_processes", "9").expect("top");
        config
            .set("monitoring.nvidia_sensors", "true")
            .expect("sensors");
        config.set("logging.file", "debug").expect("logging");
        config
            .set("interface.transparency", "false")
            .expect("transparency");
        config.set("updates.automatic", "false").expect("updates");
        config.save(&path).expect("save");
        assert_eq!(Config::load(&path).expect("load"), config);
    }

    #[test]
    fn partial_file_keeps_the_other_defaults() {
        let config = load("[monitoring]\ninterval_ms = 2000\n").0.expect("load");
        assert_eq!(config.monitoring.interval_ms, 2_000);
        assert_eq!(config.monitoring.top_processes, 5);
    }

    #[test]
    fn damaged_file_is_reported_and_kept() {
        let (result, after) = load("language = \"en");
        assert!(matches!(result, Err(CoreError::ConfigInvalid { .. })));
        assert_eq!(after, "language = \"en");
    }

    #[test]
    fn misspelled_setting_is_not_ignored() {
        let result = load("[monitoring]\nintervall_ms = 2000\n").0;
        assert!(matches!(result, Err(CoreError::ConfigInvalid { .. })));
    }

    #[test]
    fn newer_file_is_recognised_despite_unknown_fields() {
        let result = load("schema_version = 99\nfuture = true\n").0;
        assert!(matches!(
            result,
            Err(CoreError::ConfigTooNew { found: 99, .. })
        ));
    }

    #[test]
    fn out_of_range_values_are_rejected_everywhere() {
        let mut config = Config::default();
        for value in ["249", "60001", "-1", "fast"] {
            let error = config.set("monitoring.interval_ms", value);
            assert!(
                matches!(error, Err(CoreError::InvalidValue { .. })),
                "{value}"
            );
        }
        assert_eq!(config, Config::default());
        let result = load("[monitoring]\ninterval_ms = 1\n").0;
        assert!(matches!(result, Err(CoreError::InvalidValue { .. })));
    }

    #[test]
    fn every_listed_setting_can_be_reached() {
        for setting in SETTINGS {
            let error = Config::default().set(setting.name, "\u{0}");
            assert!(
                matches!(error, Err(CoreError::InvalidValue { .. })),
                "{}",
                setting.name
            );
        }
        let error = Config::default().set("nope", "1");
        assert!(matches!(error, Err(CoreError::UnknownSetting(_))));
    }
}
