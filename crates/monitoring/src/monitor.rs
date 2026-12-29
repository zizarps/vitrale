use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use optimizer_shared::Snapshot;

use crate::{MonitorError, Sampler, SamplerOptions};

/// Fastest accepted refresh.
pub const MIN_INTERVAL: Duration = Duration::from_millis(250);
/// Slowest accepted refresh.
pub const MAX_INTERVAL: Duration = Duration::from_secs(60);

#[derive(Debug)]
struct Control {
    interval: Duration,
    paused: bool,
    stopped: bool,
}

#[derive(Debug)]
struct Shared {
    control: Mutex<Control>,
    changed: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Control> {
        // The guarded data is always consistent, so a poisoned lock is still usable.
        self.control.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn update(&self, change: impl FnOnce(&mut Control)) {
        change(&mut self.lock());
        self.changed.notify_all();
    }

    /// Waits for the next sample time. Returns false when the monitor must end.
    fn wait_until_due(&self, last: Instant) -> bool {
        let mut control = self.lock();
        loop {
            if control.stopped {
                return false;
            }
            if control.paused {
                control = self
                    .changed
                    .wait(control)
                    .unwrap_or_else(PoisonError::into_inner);
                continue;
            }
            let remaining = control.interval.saturating_sub(last.elapsed());
            if remaining.is_zero() {
                return true;
            }
            control = self
                .changed
                .wait_timeout(control, remaining)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }
}

/// Background sampling on its own thread. Dropping it stops the thread.
///
/// While paused, the thread sleeps and uses no processor time; a frontend
/// should pause it when its window is minimized.
#[derive(Debug)]
pub struct Monitor {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Monitor {
    /// Starts sampling and calls `on_sample` from the monitor thread.
    ///
    /// The first snapshot arrives after one interval, once rates are known.
    pub fn start(
        options: SamplerOptions,
        interval: Duration,
        mut on_sample: impl FnMut(Snapshot) + Send + 'static,
    ) -> Result<Self, MonitorError> {
        let shared = Arc::new(Shared {
            control: Mutex::new(Control {
                interval: interval.clamp(MIN_INTERVAL, MAX_INTERVAL),
                paused: false,
                stopped: false,
            }),
            changed: Condvar::new(),
        });
        let worker = Arc::clone(&shared);
        let (ready, started) = mpsc::sync_channel(1);

        // The sampler holds handles bound to one thread, so it is created there.
        let thread = thread::spawn(move || {
            let mut sampler = match Sampler::new(options) {
                Ok(sampler) => sampler,
                Err(error) => {
                    let _ = ready.send(Err(error));
                    return;
                }
            };
            sampler.sample();
            let mut last = Instant::now();
            if ready.send(Ok(())).is_err() {
                return;
            }
            while worker.wait_until_due(last) {
                last = Instant::now();
                on_sample(sampler.sample());
            }
        });

        // A closed channel means the thread panicked; joining reports it on drop.
        if let Ok(Err(error)) = started.recv() {
            return Err(error);
        }
        Ok(Self {
            shared,
            thread: Some(thread),
        })
    }

    /// Changes the refresh interval, limited to [`MIN_INTERVAL`]..=[`MAX_INTERVAL`].
    pub fn set_interval(&self, interval: Duration) {
        self.shared.update(|control| {
            control.interval = interval.clamp(MIN_INTERVAL, MAX_INTERVAL);
        });
    }

    /// Stops sampling until [`Self::resume`].
    pub fn pause(&self) {
        self.shared.update(|control| control.paused = true);
    }

    /// Continues after [`Self::pause`].
    pub fn resume(&self) {
        self.shared.update(|control| control.paused = false);
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        self.shared.update(|control| control.stopped = true);
        if let Some(thread) = self.thread.take()
            && thread.thread().id() != thread::current().id()
            && thread.join().is_err()
        {
            tracing::error!("the monitor thread panicked");
        }
    }
}
