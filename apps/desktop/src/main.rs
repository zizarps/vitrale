//! Desktop application: typed commands over `vitrale-core` and a window.
//!
//! Commands name items of closed lists. None accepts a command line, a path
//! or a registry key, because the interface is not trusted with them.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod updates;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};
use tracing::level_filters::LevelFilter;
use vitrale_core::{Catalog, Config, CoreError, Engine, Monitor, init_logging};
use vitrale_shared::{
    Capability, ChangeRecord, CleanupReport, ErrorReport, Finding, GameProfile, InstalledApp,
    Optimization, ProcessInfo, Profile, StartupEntry, SystemInfo,
};

use updates::Updates;

/// Time observed to compute rates.
const WINDOW: Duration = Duration::from_secs(1);

type Result<T> = std::result::Result<T, ErrorReport>;

#[expect(clippy::needless_pass_by_value, reason = "used with map_err")]
fn report(error: CoreError) -> ErrorReport {
    error.report()
}

struct App {
    engine: Mutex<Engine>,
    monitor: Mutex<Option<Monitor>>,
    games: Mutex<Option<GameWatch>>,
}

/// Running game watcher. Dropping it restores the values and waits.
struct GameWatch {
    stop: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Drop for GameWatch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            // A panic there was already reported by the thread itself.
            let _ = thread.join();
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Sends events to the interface from a thread that nobody waits for.
///
/// With its `tracing` feature, Tauri waits for the main thread to emit, and the
/// main thread waits for the workers when the application closes. A worker
/// that emitted by itself could then block both.
fn forward<T: Serialize + Clone + Send + 'static>(
    handle: AppHandle,
    event: &'static str,
    receiver: Receiver<T>,
) {
    thread::spawn(move || {
        for payload in receiver {
            // Fails only while the window closes.
            let _ = handle.emit(event, payload);
        }
    });
}

impl App {
    /// A copy, so that a slow measurement does not block other commands.
    fn engine(&self) -> Engine {
        lock(&self.engine).clone()
    }
}

// `async` runs these outside the interface thread, because they block.

#[tauri::command(async)]
fn system_info(app: State<'_, App>) -> Result<SystemInfo> {
    app.engine().system_info().map_err(report)
}

#[tauri::command(async)]
fn processes(app: State<'_, App>) -> Result<Vec<ProcessInfo>> {
    app.engine().processes(WINDOW).map_err(report)
}

#[tauri::command(async)]
fn capabilities(app: State<'_, App>) -> Result<Vec<Capability>> {
    app.engine().capabilities(WINDOW).map_err(report)
}

#[tauri::command(async)]
fn diagnose(app: State<'_, App>) -> Result<Vec<Finding>> {
    app.engine().diagnose(WINDOW).map_err(report)
}

#[tauri::command(async)]
fn optimizations(app: State<'_, App>) -> Result<Vec<Optimization>> {
    app.engine().optimizations().map_err(report)
}

#[tauri::command(async)]
fn profiles(app: State<'_, App>) -> Vec<Profile> {
    app.engine().profiles()
}

#[tauri::command(async)]
fn apply(app: State<'_, App>, id: String) -> Result<Option<ChangeRecord>> {
    app.engine().apply(&id).map_err(report)
}

#[tauri::command(async)]
fn history(app: State<'_, App>) -> Result<Vec<ChangeRecord>> {
    app.engine().history().map_err(report)
}

#[tauri::command(async)]
fn restore(app: State<'_, App>, record: String, force: bool) -> Result<ChangeRecord> {
    app.engine().restore(&record, force).map_err(report)
}

#[tauri::command(async)]
fn startup_entries(app: State<'_, App>) -> Vec<StartupEntry> {
    app.engine().startup_entries()
}

#[tauri::command(async)]
fn set_startup(app: State<'_, App>, id: String, enabled: bool) -> Result<Option<ChangeRecord>> {
    app.engine().set_startup(&id, enabled).map_err(report)
}

#[tauri::command(async)]
fn scan_cleanup(app: State<'_, App>, kinds: Vec<String>) -> Result<Vec<CleanupReport>> {
    app.engine().scan_cleanup(&kinds).map_err(report)
}

#[tauri::command(async)]
fn clean(app: State<'_, App>, kinds: Vec<String>) -> Result<Vec<CleanupReport>> {
    app.engine().clean(&kinds).map_err(report)
}

#[tauri::command(async)]
fn installed_apps(app: State<'_, App>) -> Vec<InstalledApp> {
    app.engine().installed_apps()
}

#[tauri::command(async)]
fn get_config(app: State<'_, App>) -> Config {
    app.engine().config().clone()
}

#[tauri::command(async)]
fn set_setting(
    app: State<'_, App>,
    updates: State<'_, Updates>,
    name: String,
    value: String,
) -> Result<Config> {
    let mut engine = lock(&app.engine);
    engine.set_setting(&name, &value).map_err(report)?;
    if name == "updates.automatic" {
        updates.check_now();
    }
    Ok(engine.config().clone())
}

/// Version that will be installed on closing, if there is a new one.
#[tauri::command(async)]
fn update_ready(updates: State<'_, Updates>, handle: AppHandle) -> Option<String> {
    updates.version().filter(|_| updates_enabled(&handle))
}

#[tauri::command(async)]
fn update_restart(updates: State<'_, Updates>, handle: AppHandle) {
    updates.restart(&handle);
}

/// Every text in the chosen language, by key.
#[tauri::command(async)]
fn translations(app: State<'_, App>) -> Result<BTreeMap<String, String>> {
    Catalog::load(app.engine().locale())
        .map(Catalog::into_entries)
        .map_err(report)
}

#[tauri::command(async)]
fn games(app: State<'_, App>) -> Result<Vec<GameProfile>> {
    app.engine().games().map_err(report)
}

#[tauri::command(async)]
fn set_game(app: State<'_, App>, game: GameProfile) -> Result<()> {
    app.engine().set_game(game).map_err(report)
}

#[tauri::command(async)]
fn remove_game(app: State<'_, App>, process: String) -> Result<()> {
    app.engine().remove_game(&process).map_err(report)
}

/// Starts watching games, or starts again with the current list.
#[tauri::command(async)]
fn games_watch_start(app: State<'_, App>, handle: AppHandle) {
    let mut games = lock(&app.games);
    // The previous one must finish restoring before another begins.
    drop(games.take());
    let engine = app.engine();
    let stop = Arc::new(AtomicBool::new(false));
    let signal = Arc::clone(&stop);
    let (events, receiver) = mpsc::channel();
    forward(handle.clone(), "game", receiver);
    let (failures, receiver) = mpsc::channel();
    forward(handle, "game_watch_failed", receiver);
    let thread = thread::spawn(move || {
        let result = engine.watch_games(&signal, |event| {
            let _ = events.send(event);
        });
        if let Err(error) = result {
            tracing::error!(%error, "games are no longer watched");
            let _ = failures.send(error.report());
        }
    });
    *games = Some(GameWatch {
        stop,
        thread: Some(thread),
    });
}

/// Stops watching games and restores what a running one had changed.
#[tauri::command(async)]
fn games_watch_stop(app: State<'_, App>) {
    drop(lock(&app.games).take());
}

/// Starts sending `snapshot` events with the configured interval.
#[tauri::command(async)]
fn monitor_start(app: State<'_, App>, handle: AppHandle) -> Result<()> {
    let mut monitor = lock(&app.monitor);
    drop(monitor.take());
    let (samples, receiver) = mpsc::sync_channel(1);
    forward(handle, "snapshot", receiver);
    let started = app
        .engine()
        .start_monitor(None, move |snapshot| {
            // A slow interface misses samples instead of accumulating them.
            let _ = samples.try_send(snapshot);
        })
        .map_err(report)?;
    *monitor = Some(started);
    Ok(())
}

#[tauri::command(async)]
fn monitor_pause(app: State<'_, App>) {
    if let Some(monitor) = &*lock(&app.monitor) {
        monitor.pause();
    }
}

#[tauri::command(async)]
fn monitor_resume(app: State<'_, App>) {
    if let Some(monitor) = &*lock(&app.monitor) {
        monitor.resume();
    }
}

fn updates_enabled(handle: &AppHandle) -> bool {
    lock(&handle.state::<App>().engine)
        .config()
        .updates
        .automatic
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let engine = Engine::open()?;
    init_logging(&engine, LevelFilter::ERROR)?;
    let (updates, wake) = Updates::new();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updates)
        .manage(App {
            engine: Mutex::new(engine),
            monitor: Mutex::new(None),
            games: Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            system_info,
            processes,
            capabilities,
            diagnose,
            optimizations,
            profiles,
            apply,
            history,
            restore,
            startup_entries,
            set_startup,
            scan_cleanup,
            clean,
            installed_apps,
            get_config,
            set_setting,
            update_ready,
            update_restart,
            translations,
            games,
            set_game,
            remove_game,
            games_watch_start,
            games_watch_stop,
            monitor_start,
            monitor_pause,
            monitor_resume,
        ])
        .build(tauri::generate_context!())?;
    updates::watch(app.handle().clone(), wake, updates_enabled);
    app.run(|handle, event| match event {
        RunEvent::WindowEvent {
            event: WindowEvent::CloseRequested { .. },
            ..
        } => handle.state::<Updates>().closing(),
        RunEvent::Exit => {
            // The process ends without dropping the state.
            let app = handle.state::<App>();
            drop(lock(&app.games).take());
            drop(lock(&app.monitor).take());
            handle.state::<Updates>().install(updates_enabled(handle));
        }
        _ => {}
    });
    Ok(())
}
