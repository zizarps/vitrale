//! UI-independent facade of the optimizer.
//!
//! The CLI and any graphical interface use [`Engine`] and nothing below it.

mod config;
mod diagnostics;
mod error;
mod games;
mod i18n;
mod logging;
mod paths;

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

pub use config::{
    Config, FileLogLevel, InterfaceConfig, Language, LoggingConfig, MonitoringConfig, SETTINGS,
    Setting,
};
pub use error::CoreError;
pub use games::GameEvent;
pub use i18n::{Catalog, Locale};
pub use logging::init_logging;
pub use optimizer_monitoring::{Monitor, ProcessSort, SamplerOptions, build_tree, sort_processes};
pub use paths::{DataPaths, InstallMode, PORTABLE_MARKER};

use games::GameWatcher;
use optimizer_engine::catalog::{Platform, profiles};
use optimizer_engine::{Changes, EngineError, cleanup, ensure_not_elevated, startup};
use optimizer_monitoring::Sampler;
use optimizer_shared::{
    Capability, ChangeRecord, CleanupReport, Finding, GameProfile, InstalledApp, Optimization,
    ProcessInfo, Profile, Snapshot, StartupEntry, SystemInfo,
};

/// Time between checks for games. One check costs a few milliseconds.
const GAME_CHECK_INTERVAL: Duration = Duration::from_secs(3);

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

    /// Optimizations of this system and their situation. Changes nothing.
    pub fn optimizations(&self) -> Result<Vec<Optimization>, CoreError> {
        Ok(self.changes().optimizations()?)
    }

    /// Built-in sets of optimizations.
    pub fn profiles(&self) -> Vec<Profile> {
        profiles(Platform::CURRENT)
    }

    /// Applies one optimization and records how to undo it.
    ///
    /// Returns `None` if the values already were the desired ones.
    pub fn apply(&self, id: &str) -> Result<Option<ChangeRecord>, CoreError> {
        ensure_not_elevated()?;
        Ok(self.changes().apply(id, false)?)
    }

    /// Changes made by this program, newest first.
    pub fn history(&self) -> Result<Vec<ChangeRecord>, CoreError> {
        Ok(self.changes().history()?)
    }

    /// Puts back the values replaced by one change.
    ///
    /// If something else modified them later, it fails unless `force` is set.
    pub fn restore(&self, record: &str, force: bool) -> Result<ChangeRecord, CoreError> {
        ensure_not_elevated()?;
        Ok(self.changes().restore(record, force)?)
    }

    /// Programs that start with the session.
    pub fn startup_entries(&self) -> Vec<StartupEntry> {
        startup::entries()
    }

    /// Enables or disables a program at startup. It can be restored.
    pub fn set_startup(&self, id: &str, enabled: bool) -> Result<Option<ChangeRecord>, CoreError> {
        ensure_not_elevated()?;
        Ok(startup::set_enabled(&self.changes(), id, enabled)?)
    }

    /// Measures removable files. An empty list means every kind.
    pub fn scan_cleanup(&self, kinds: &[String]) -> Result<Vec<CleanupReport>, CoreError> {
        Ok(cleanup::scan(kinds)?)
    }

    /// Permanently removes files. An empty list means the default kinds.
    /// This cannot be undone, so the interface must ask first.
    pub fn clean(&self, kinds: &[String]) -> Result<Vec<CleanupReport>, CoreError> {
        Ok(cleanup::clean(kinds)?)
    }

    /// Applications registered in the system.
    pub fn installed_apps(&self) -> Vec<InstalledApp> {
        optimizer_system::installed_apps()
    }

    /// Conclusions drawn from real measurements. Blocks for `window`.
    pub fn diagnose(&self, window: Duration) -> Result<Vec<Finding>, CoreError> {
        Ok(diagnostics::diagnose(
            &self.system_info()?,
            &self.snapshot(window)?,
        ))
    }

    /// Games configured by the user.
    pub fn games(&self) -> Result<Vec<GameProfile>, CoreError> {
        games::load(&self.paths.games_file())
    }

    /// Adds a game, or replaces the one with the same process.
    pub fn set_game(&self, game: GameProfile) -> Result<(), CoreError> {
        // A path would never match a process name.
        if game.process.trim().is_empty() || game.process.contains(['/', '\\']) {
            return Err(CoreError::InvalidValue {
                setting: "process".to_owned(),
                value: game.process,
                expected: "a process name such as game.exe".to_owned(),
            });
        }
        let known = self.optimizations()?;
        if let Some(id) = game
            .optimizations
            .iter()
            .find(|id| !known.iter().any(|item| item.id == **id))
        {
            return Err(EngineError::UnknownItem(id.clone()).into());
        }
        let mut games = self.games()?;
        games.retain(|other| !games::same_process(&other.process, &game.process));
        games.push(game);
        games::save(&self.paths.games_file(), games)
    }

    /// Removes a game.
    pub fn remove_game(&self, process: &str) -> Result<(), CoreError> {
        let mut games = self.games()?;
        let before = games.len();
        games.retain(|game| !games::same_process(&game.process, process));
        if games.len() == before {
            return Err(EngineError::UnknownItem(process.to_owned()).into());
        }
        games::save(&self.paths.games_file(), games)
    }

    /// Applies the optimizations of each game while it runs, until `stop`.
    ///
    /// The previous values return when the game ends, when this stops, or at
    /// the next call if the program was interrupted.
    pub fn watch_games(
        &self,
        stop: &AtomicBool,
        mut on_event: impl FnMut(GameEvent),
    ) -> Result<(), CoreError> {
        ensure_not_elevated()?;
        let changes = self.changes();
        let mut watcher = GameWatcher::new(&changes, self.games()?);
        let mut events = Vec::new();
        watcher.restore(&mut events);
        events.drain(..).for_each(&mut on_event);
        while !stop.load(Ordering::Relaxed) {
            let running: HashSet<String> = optimizer_monitoring::process_names()
                .map_err(CoreError::system)?
                .into_iter()
                .collect();
            watcher.update(&running).into_iter().for_each(&mut on_event);
            let checked = Instant::now();
            while !stop.load(Ordering::Relaxed) && checked.elapsed() < GAME_CHECK_INTERVAL {
                thread::sleep(Duration::from_millis(100));
            }
        }
        // No process counts as running, so an active game ends here.
        watcher
            .update(&HashSet::new())
            .into_iter()
            .for_each(on_event);
        Ok(())
    }

    fn changes(&self) -> Changes {
        Changes::new(
            optimizer_engine::system_store(),
            Platform::CURRENT,
            self.paths.history_directory(),
        )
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
