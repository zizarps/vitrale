//! Live sampling of resources and processes. Everything here is read-only.

mod capabilities;
#[cfg(any(target_os = "linux", test))]
mod linux;
mod monitor;
mod nvml;
mod processes;
mod rate;
mod sampler;
#[cfg(windows)]
mod windows;

pub use capabilities::capabilities;
pub use monitor::{MAX_INTERVAL, MIN_INTERVAL, Monitor};
pub use processes::{ProcessSort, build_tree, process_names, sort_processes};
pub use sampler::{Sampler, SamplerOptions};

/// Failure to start sampling.
pub type MonitorError = sysinfo::Error;
