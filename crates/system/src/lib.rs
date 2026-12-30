//! Detection of the operating system, its session and the installed hardware.
//!
//! Everything here is read-only.

#[cfg(windows)]
mod displays;
pub mod linux;
mod smbios;
#[cfg(windows)]
mod windows;

use sysinfo::{CpuRefreshKind, DiskKind, DiskRefreshKind, Disks, MemoryRefreshKind, System};
use vitrale_shared::{
    CpuInfo, GpuInfo, InstalledApp, MemoryInfo, MonitorInfo, OsFamily, OsInfo, PowerStatus,
    Reading, StorageKind, SystemInfo, UnavailableReason, VolumeInfo,
};

/// Failure to read basic system information.
pub type SystemError = sysinfo::Error;

/// Collects the static description of the machine.
pub fn system_info() -> Result<SystemInfo, SystemError> {
    let mut system = System::new()?;
    system.refresh_cpu_list(CpuRefreshKind::nothing());
    system.refresh_memory_specifics(MemoryRefreshKind::everything());

    let first_cpu = system.cpus().first();
    let cpu = CpuInfo {
        model: first_cpu.map_or_else(String::new, |cpu| cpu.brand().trim().to_owned()),
        vendor: first_cpu.map_or_else(String::new, |cpu| cpu.vendor_id().to_owned()),
        physical_cores: Reading::from_option(
            System::physical_core_count()
                .ok()
                .and_then(|count| u32::try_from(count).ok()),
            UnavailableReason::QueryFailed,
        ),
        logical_cores: u32::try_from(system.cpus().len()).unwrap_or(u32::MAX),
    };

    Ok(SystemInfo {
        os: os_info(),
        cpu,
        memory: MemoryInfo {
            total_bytes: system.total_memory(),
            swap_total_bytes: system.total_swap(),
            speed: smbios::memory_speed(),
        },
        gpus: gpus(),
        monitors: monitors(),
        volumes: volumes()?,
        power: power_status(),
        uptime_seconds: System::uptime()?,
    })
}

/// Identifies the operating system and, on Linux, the session.
pub fn os_info() -> OsInfo {
    #[cfg(windows)]
    let (family, name, windows, linux) = {
        let details = windows::version_details();
        let name = windows::product_name(details.build, windows::is_server());
        (OsFamily::Windows, name.to_owned(), Some(details), None)
    };
    #[cfg(target_os = "linux")]
    let (family, name, windows, linux) = (
        OsFamily::Linux,
        System::name().unwrap_or_else(|_| "Linux".to_owned()),
        None,
        Some(linux::session_info()),
    );
    #[cfg(not(any(windows, target_os = "linux")))]
    let (family, name, windows, linux) = (
        OsFamily::Other,
        System::name().unwrap_or_default(),
        None,
        None,
    );

    OsInfo {
        family,
        name,
        version: System::os_version().unwrap_or_default(),
        kernel: System::kernel_version().unwrap_or_default(),
        architecture: System::cpu_arch(),
        windows,
        linux,
    }
}

/// Lists the hardware graphics adapters.
pub fn gpus() -> Vec<GpuInfo> {
    #[cfg(windows)]
    return windows::gpus();
    #[cfg(target_os = "linux")]
    return linux::gpus(std::path::Path::new("/"));
    #[cfg(not(any(windows, target_os = "linux")))]
    return Vec::new();
}

/// Lists the monitors in use.
pub fn monitors() -> Reading<Vec<MonitorInfo>> {
    #[cfg(windows)]
    return displays::monitors();
    // Each Linux desktop has its own interface for this.
    #[cfg(not(windows))]
    return Reading::unavailable(UnavailableReason::NotSupportedByPlatform);
}

/// Reads the power source and battery.
pub fn power_status() -> PowerStatus {
    #[cfg(target_os = "linux")]
    return linux::power_status(std::path::Path::new("/"));
    #[cfg(not(target_os = "linux"))]
    {
        #[cfg(windows)]
        let status = windows::power_status();
        #[cfg(not(windows))]
        let status = None;
        status.unwrap_or(PowerStatus {
            source: vitrale_shared::PowerSource::Unknown,
            battery: None,
        })
    }
}

/// Applications registered in the system, sorted by name.
pub fn installed_apps() -> Vec<InstalledApp> {
    #[cfg(windows)]
    let mut apps = windows::installed_apps();
    #[cfg(target_os = "linux")]
    let mut apps = linux::installed_apps();
    #[cfg(not(any(windows, target_os = "linux")))]
    let mut apps = Vec::new();
    apps.sort_by_cached_key(|app: &InstalledApp| (app.name.to_lowercase(), app.version.clone()));
    // Some installers register the same application twice.
    apps.dedup_by(|a, b| a.name == b.name && a.version == b.version);
    apps
}

/// Preferred language announced by the system, for example `es-CL`.
pub fn system_locale() -> Option<String> {
    #[cfg(windows)]
    return windows::user_locale();
    #[cfg(not(windows))]
    return ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty());
}

fn volumes() -> Result<Vec<VolumeInfo>, SystemError> {
    let disks = Disks::new_with_refreshed_list_specifics(
        DiskRefreshKind::nothing().with_kind().with_storage(),
    )?;
    Ok(disks
        .iter()
        // Pseudo file systems and empty card readers have no capacity.
        .filter(|disk| disk.total_space() > 0)
        .map(|disk| VolumeInfo {
            name: disk.name().to_string_lossy().into_owned(),
            mount_point: disk.mount_point().to_string_lossy().into_owned(),
            file_system: disk.file_system().to_string_lossy().into_owned(),
            kind: match disk.kind() {
                DiskKind::SSD => StorageKind::Ssd,
                DiskKind::HDD => StorageKind::Hdd,
                DiskKind::Unknown(_) => StorageKind::Unknown,
            },
            removable: disk.is_removable(),
            total_bytes: disk.total_space(),
            available_bytes: disk.available_space(),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describes_the_machine_running_the_tests() {
        let info = system_info().expect("system information");
        assert!(info.cpu.logical_cores > 0);
        assert!(info.memory.total_bytes > 0);
        assert!(!info.os.name.is_empty());
        assert!(!info.volumes.is_empty());
        for volume in &info.volumes {
            assert!(volume.available_bytes <= volume.total_bytes, "{volume:?}");
        }
    }

    #[test]
    fn family_details_match_the_platform() {
        let os = os_info();
        assert_eq!(os.windows.is_some(), cfg!(windows));
        assert_eq!(os.linux.is_some(), cfg!(target_os = "linux"));
    }
}
