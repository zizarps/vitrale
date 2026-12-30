//! Updates of the installed application.
//!
//! They come from the address and with the public key of `tauri.conf.json`. The
//! interface cannot choose either, only ask to restart.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use tauri::utils::config::BundleType;
use tauri::utils::platform::bundle_type;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

/// Time between checks while the application stays open.
const INTERVAL: Duration = Duration::from_hours(6);
/// Limit of each request, so that a stalled download is tried again later.
const TIMEOUT: Duration = Duration::from_mins(10);

/// Downloaded version, already verified.
struct Ready {
    update: Update,
    /// Installer to run when the application closes. On Linux the file of the
    /// application was already replaced.
    installer: Option<Vec<u8>>,
}

pub struct Updates {
    ready: Mutex<Option<Ready>>,
    wake: Sender<()>,
    /// The user closed the window. When the session ends instead, the system
    /// could stop an installer halfway.
    closing: AtomicBool,
    restart: AtomicBool,
    #[cfg(windows)]
    instance: Option<std::fs::File>,
}

impl Updates {
    /// The receiver goes to [`watch`].
    pub fn new() -> (Self, Receiver<()>) {
        let (wake, receiver) = mpsc::channel();
        let updates = Self {
            ready: Mutex::new(None),
            wake,
            closing: AtomicBool::new(false),
            restart: AtomicBool::new(false),
            #[cfg(windows)]
            instance: instance::open(),
        };
        (updates, receiver)
    }

    /// Version that is ready to be used after a restart.
    pub fn version(&self) -> Option<String> {
        let ready = self.ready.lock().unwrap_or_else(PoisonError::into_inner);
        ready.as_ref().map(|ready| ready.update.version.clone())
    }

    /// Checks again without waiting for the next time.
    pub fn check_now(&self) {
        // Fails only if there is nothing to update here.
        let _ = self.wake.send(());
    }

    pub fn closing(&self) {
        self.closing.store(true, Ordering::Relaxed);
    }

    /// Closes the application and opens the new version.
    pub fn restart(&self, handle: &AppHandle) {
        if self.version().is_none() {
            return;
        }
        self.restart.store(true, Ordering::Relaxed);
        if cfg!(windows) {
            // The installer opens it again.
            handle.exit(0);
        } else {
            handle.request_restart();
        }
    }

    /// Installs what is ready. Runs last, because on Windows it ends the process.
    pub fn install(&self, automatic: bool) {
        let restart = self.restart.load(Ordering::Relaxed);
        if !restart && !(automatic && self.closing.load(Ordering::Relaxed)) {
            return;
        }
        let ready = self
            .ready
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let Some(Ready {
            update,
            installer: Some(installer),
        }) = ready
        else {
            return;
        };
        // The installer would end the other windows without restoring their games.
        #[cfg(windows)]
        if !self.instance.as_ref().is_some_and(instance::is_only_one) {
            tracing::warn!("not updated: the application is open more than once");
            return;
        }
        let update = update.restart_after_install(restart);
        if let Err(error) = update.install(installer) {
            tracing::error!(%error, "the update could not be installed");
        }
    }
}

/// Every copy of the application shares a lock on the same file.
#[cfg(windows)]
mod instance {
    use std::fs::{File, OpenOptions};

    pub(super) fn open() -> Option<File> {
        let path = std::env::temp_dir().join("vitrale.lock");
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)
            .ok()?;
        file.try_lock_shared().ok()?;
        Some(file)
    }

    pub(super) fn is_only_one(file: &File) -> bool {
        file.unlock().is_ok() && file.try_lock().is_ok()
    }
}

/// Looks for updates in another thread, now and from time to time.
///
/// Only for packages that can replace themselves. The others belong to a
/// package manager or are development builds.
pub fn watch(
    handle: AppHandle,
    wake: Receiver<()>,
    enabled: impl Fn(&AppHandle) -> bool + Send + 'static,
) {
    if !matches!(bundle_type(), Some(BundleType::Nsis | BundleType::AppImage)) {
        return;
    }
    thread::spawn(move || {
        loop {
            if enabled(&handle) && handle.state::<Updates>().version().is_none() {
                match tauri::async_runtime::block_on(download(&handle)) {
                    Ok(Some(ready)) => {
                        let version = ready.update.version.clone();
                        let updates = handle.state::<Updates>();
                        *updates.ready.lock().unwrap_or_else(PoisonError::into_inner) = Some(ready);
                        let _ = handle.emit("update_ready", version);
                    }
                    Ok(None) => {}
                    // Usually there is no connection. It is tried again later.
                    Err(error) => tracing::warn!(%error, "updates could not be checked"),
                }
            }
            if wake.recv_timeout(INTERVAL) == Err(RecvTimeoutError::Disconnected) {
                return;
            }
        }
    });
}

async fn download(handle: &AppHandle) -> tauri_plugin_updater::Result<Option<Ready>> {
    let updater = handle.updater_builder().timeout(TIMEOUT).build()?;
    let Some(update) = updater.check().await? else {
        return Ok(None);
    };
    let installer = update.download(|_, _| {}, || {}).await?;
    if cfg!(windows) {
        return Ok(Some(Ready {
            update,
            installer: Some(installer),
        }));
    }
    update.install(installer)?;
    Ok(Some(Ready {
        update,
        installer: None,
    }))
}
