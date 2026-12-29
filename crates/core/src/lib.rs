//! UI-independent facade of the optimizer.
//!
//! The CLI and any graphical interface use [`Engine`] and nothing below it.

mod config;
mod error;
mod i18n;
mod logging;
mod paths;
mod storage;

use std::thread;
use std::time::Duration;

pub use config::{
    Config, FileLogLevel, Language, LoggingConfig, MonitoringConfig, SETTINGS, Setting,
};
pub use error::CoreError;
pub use i18n::{Catalog, Locale};
pub use logging::init_logging;
pub use optimizer_monitoring::{Monitor, ProcessSort, SamplerOptions, build_tree, sort_processes};
pub use paths::{DataPaths, InstallMode, PORTABLE_MARKER};

use optimizer_monitoring::Sampler;
use optimizer_shared::{Capability, ProcessInfo, Snapshot, SystemInfo};

/// Entry point to every feature.
#[derive(Debug, Clone)]
pub struct Engine {
    paths: DataPaths,
    config: Config,
}

impl Engine {
    /// Locates the data directory and loads the configuration.
    ///
    /// Nothing is written: a missing configuration file means defaults.
    pub fn open() -> Result<Self, CoreError> {
        Self::with_paths(DataPaths::detect()?)
    }

    /// Same as [`Self::open`] with an explicit location.
    pub fn with_paths(paths: DataPaths) -> Result<Self, CoreError> {
        let config = Config::load(&paths.config_file())?;
        Ok(Self { paths, config })
    }

    /// Where data is stored.
    pub const fn paths(&self) -> &DataPaths {
        &self.paths
    }

    /// Current configuration.
    pub const fn config(&self) -> &Config {
        &self.config
    }

    /// Changes one setting by name and saves the file.
    pub fn set_setting(&mut self, name: &str, value: &str) -> Result<(), CoreError> {
        let mut updated = self.config.clone();
        updated.set(name, value)?;
        updated.save(&self.paths.config_file())?;
        self.config = updated;
        Ok(())
    }

    /// Locale chosen by the user, or the closest one to the system language.
    pub fn locale(&self) -> Locale {
        match self.config.language {
            Language::Auto => optimizer_system::system_locale()
                .map_or(Locale::English, |tag| Locale::from_tag(&tag)),
            Language::En => Locale::English,
            Language::Es => Locale::Spanish,
            Language::PtBr => Locale::BrazilianPortuguese,
        }
    }

    /// Static description of the machine.
    pub fn system_info(&self) -> Result<SystemInfo, CoreError> {
        optimizer_system::system_info().map_err(CoreError::system)
    }

    /// One sample with rates. Blocks for `window` to measure them.
    pub fn snapshot(&self, window: Duration) -> Result<Snapshot, CoreError> {
        let mut sampler = self.sampler()?;
        sampler.sample();
        thread::sleep(window.max(Sampler::MINIMUM_INTERVAL));
        Ok(sampler.sample())
    }

    /// Every process with rates. Blocks for `window` to measure them.
    pub fn processes(&self, window: Duration) -> Result<Vec<ProcessInfo>, CoreError> {
        let mut sampler = self.sampler()?;
        sampler.processes();
        thread::sleep(window.max(Sampler::MINIMUM_INTERVAL));
        Ok(sampler.processes())
    }

    /// What this machine can measure. Takes a real sample, so it blocks briefly.
    pub fn capabilities(&self, window: Duration) -> Result<Vec<Capability>, CoreError> {
        let snapshot = self.snapshot(window)?;
        Ok(optimizer_monitoring::capabilities(
            &snapshot,
            self.config.monitoring.nvidia_sensors,
        ))
    }

    /// Starts periodic sampling. Without an interval, the configured one is used.
    pub fn start_monitor(
        &self,
        interval: Option<Duration>,
        on_sample: impl FnMut(Snapshot) + Send + 'static,
    ) -> Result<Monitor, CoreError> {
        Monitor::start(
            self.sampler_options(),
            interval.unwrap_or(Duration::from_millis(self.config.monitoring.interval_ms)),
            on_sample,
        )
        .map_err(CoreError::system)
    }

    fn sampler(&self) -> Result<Sampler, CoreError> {
        Sampler::new(self.sampler_options()).map_err(CoreError::system)
    }

    const fn sampler_options(&self) -> SamplerOptions {
        SamplerOptions {
            top_processes: self.config.monitoring.top_processes,
            nvidia_sensors: self.config.monitoring.nvidia_sensors,
        }
    }
}
