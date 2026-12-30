//! Linux detection based on sysfs, procfs and the session environment.
//!
//! Functions take the file system root as a parameter so that tests can use a
//! prepared directory on any platform, which is why this module is always built.

use std::fs;
use std::path::Path;

use optimizer_shared::{
    Battery, DesktopSession, DisplayServer, DistroFamily, GpuInfo, GpuKind, InstalledApp,
    PowerSource, PowerStatus, Reading, UnavailableReason,
};

/// Reads a sysfs attribute without its trailing newline.
pub fn read_attribute(path: &Path) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|text| text.trim().to_owned())
}

/// Reads a sysfs attribute as a number.
pub fn read_number(path: &Path) -> Option<u64> {
    read_attribute(path)?.parse().ok()
}

fn read_hex(path: &Path) -> Option<u32> {
    let text = read_attribute(path)?;
    u32::from_str_radix(text.trim_start_matches("0x"), 16).ok()
}

/// Describes the distribution and session of the current process.
#[cfg(target_os = "linux")]
pub fn session_info() -> optimizer_shared::LinuxInfo {
    let id = sysinfo::System::distribution_id();
    let variable = |name: &str| std::env::var(name).unwrap_or_default();
    optimizer_shared::LinuxInfo {
        distro_family: distro_family(&id, &sysinfo::System::distribution_id_like()),
        distro_id: id,
        desktop: desktop_session(&variable("XDG_CURRENT_DESKTOP")),
        display_server: display_server(
            &variable("XDG_SESSION_TYPE"),
            !variable("WAYLAND_DISPLAY").is_empty(),
            !variable("DISPLAY").is_empty(),
        ),
        // Documented check: sd_booted(3) tests for this directory.
        systemd: Path::new("/run/systemd/system").is_dir(),
    }
}

/// Classifies a distribution from the `ID` and `ID_LIKE` of os-release.
pub fn distro_family(id: &str, id_like: &[String]) -> DistroFamily {
    std::iter::once(id)
        .chain(id_like.iter().map(String::as_str))
        .find_map(|name| match name {
            "debian" | "ubuntu" | "linuxmint" | "pop" => Some(DistroFamily::Debian),
            "fedora" | "rhel" | "centos" => Some(DistroFamily::Fedora),
            "arch" | "cachyos" => Some(DistroFamily::Arch),
            _ => None,
        })
        .unwrap_or(DistroFamily::Unknown)
}

/// Classifies `XDG_CURRENT_DESKTOP`, a colon separated list.
pub fn desktop_session(current_desktop: &str) -> DesktopSession {
    let mut names = current_desktop.split(':').filter(|name| !name.is_empty());
    if current_desktop.is_empty() {
        DesktopSession::None
    } else if names.clone().any(|name| name.eq_ignore_ascii_case("gnome")) {
        DesktopSession::Gnome
    } else if names.any(|name| name.eq_ignore_ascii_case("kde")) {
        DesktopSession::Kde
    } else {
        DesktopSession::Other
    }
}

/// Determines the display server from the session variables.
pub fn display_server(session_type: &str, wayland: bool, x11: bool) -> DisplayServer {
    match session_type {
        "wayland" => DisplayServer::Wayland,
        "x11" => DisplayServer::X11,
        // XWayland also sets DISPLAY, so Wayland is tested first.
        _ if wayland => DisplayServer::Wayland,
        _ if x11 => DisplayServer::X11,
        _ => DisplayServer::None,
    }
}

/// Reads power supplies, ignoring the batteries of peripherals.
pub fn power_status(root: &Path) -> PowerStatus {
    let mut mains_online = None;
    let mut battery = None;
    for entry in entries(&root.join("sys/class/power_supply")) {
        if read_attribute(&entry.join("scope")).as_deref() == Some("Device") {
            continue;
        }
        match read_attribute(&entry.join("type")).as_deref() {
            Some("Battery") if battery.is_none() => {
                battery = Some((
                    read_number(&entry.join("capacity"))
                        .and_then(|percent| u8::try_from(percent.min(100)).ok()),
                    read_attribute(&entry.join("status")).unwrap_or_default(),
                ));
            }
            Some("Mains" | "USB") => {
                let online = read_number(&entry.join("online")) == Some(1);
                mains_online = Some(mains_online.unwrap_or(false) || online);
            }
            _ => {}
        }
    }

    let discharging = battery
        .as_ref()
        .is_some_and(|(_, status)| status == "Discharging");
    PowerStatus {
        source: match mains_online {
            Some(true) => PowerSource::Ac,
            _ if discharging => PowerSource::Battery,
            _ => PowerSource::Unknown,
        },
        battery: battery.map(|(percent, status)| Battery {
            percent,
            charging: status == "Charging",
        }),
    }
}

/// Lists PCI display devices that have a DRM driver.
pub fn gpus(root: &Path) -> Vec<GpuInfo> {
    let mut found: Vec<GpuInfo> = entries(&root.join("sys/class/drm"))
        .into_iter()
        .filter_map(|card| {
            let id = card.file_name()?.to_str()?.to_owned();
            // `card0` is a device; `card0-HDMI-A-1` is one of its connectors.
            let number = id.strip_prefix("card")?;
            number.parse::<u32>().ok()?;
            describe_gpu(root, &id, &card.join("device"))
        })
        .collect();
    found.sort_by(|left, right| left.adapter_id.cmp(&right.adapter_id));
    found
}

fn describe_gpu(root: &Path, id: &str, device: &Path) -> Option<GpuInfo> {
    let vendor_id = read_hex(&device.join("vendor"))?;
    let device_id = read_hex(&device.join("device"))?;
    let vram = read_number(&device.join("mem_info_vram_total"));
    let driver = read_attribute(&device.join("uevent")).and_then(|text| {
        text.lines()
            .find_map(|line| line.strip_prefix("DRIVER="))
            .map(str::to_owned)
    });
    Some(GpuInfo {
        adapter_id: id.to_owned(),
        name: pci_name(root, vendor_id, device_id)
            .unwrap_or_else(|| format!("{} [{vendor_id:04x}:{device_id:04x}]", vendor(vendor_id))),
        vendor_id,
        device_id,
        // sysfs has no reliable integrated/discrete attribute.
        kind: GpuKind::Unknown,
        dedicated_memory_bytes: Reading::from_option(vram, UnavailableReason::NotExposedByHardware),
        driver: Reading::from_option(driver, UnavailableReason::QueryFailed),
    })
}

const fn vendor(id: u32) -> &'static str {
    match id {
        0x1002 => "AMD",
        0x10de => "NVIDIA",
        0x8086 => "Intel",
        _ => "GPU",
    }
}

/// Looks a device up in the database shipped by the `hwdata` or `pciutils` packages.
fn pci_name(root: &Path, vendor_id: u32, device_id: u32) -> Option<String> {
    let database = ["usr/share/hwdata/pci.ids", "usr/share/misc/pci.ids"]
        .iter()
        .find_map(|path| fs::read(root.join(path)).ok())?;
    let database = String::from_utf8_lossy(&database);
    let vendor_prefix = format!("{vendor_id:04x}  ");
    let device_prefix = format!("\t{device_id:04x}  ");
    let mut lines = database
        .lines()
        .skip_while(|line| !line.starts_with(&vendor_prefix));
    lines.next()?;
    let name = lines
        .take_while(|line| line.starts_with('\t') || line.starts_with('#'))
        .find_map(|line| line.strip_prefix(&device_prefix))?;
    Some(format!("{} {name}", vendor(vendor_id)))
}

/// Paths inside a directory, sorted; empty when it does not exist.
pub fn entries(directory: &Path) -> Vec<std::path::PathBuf> {
    let mut paths: Vec<_> = fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    paths.sort();
    paths
}

/// Reads the first package manager found. Flatpak and snap are not included.
#[cfg_attr(not(target_os = "linux"), allow(dead_code, reason = "Linux only"))]
pub(crate) fn installed_apps() -> Vec<InstalledApp> {
    const QUERIES: [(&str, &[&str]); 3] = [
        (
            "dpkg-query",
            &[
                "-W",
                "-f",
                "${Package}\t${Version}\t${Maintainer}\t${Installed-Size}\n",
            ],
        ),
        ("pacman", &["-Q"]),
        (
            "rpm",
            &[
                "-qa",
                "--qf",
                "%{NAME}\t%{VERSION}-%{RELEASE}\t%{VENDOR}\t%{SIZE}\n",
            ],
        ),
    ];
    QUERIES
        .iter()
        .find_map(|(program, arguments)| {
            let output = std::process::Command::new(program)
                .args(*arguments)
                .env("LC_ALL", "C")
                .stdin(std::process::Stdio::null())
                .output()
                .ok()
                .filter(|output| output.status.success())?;
            // dpkg reports KiB and rpm bytes.
            let unit = if *program == "dpkg-query" { 1024 } else { 1 };
            Some(parse_packages(
                &String::from_utf8_lossy(&output.stdout),
                unit,
            ))
        })
        .unwrap_or_default()
}

fn parse_packages(list: &str, size_unit: u64) -> Vec<InstalledApp> {
    list.lines()
        .filter_map(|line| {
            let mut fields = line
                .split(if line.contains('\t') { '\t' } else { ' ' })
                .map(|field| Some(field).filter(|text| !text.is_empty() && *text != "(none)"));
            Some(InstalledApp {
                name: fields.next()??.to_owned(),
                version: fields.next().flatten().map(str::to_owned),
                publisher: fields.next().flatten().map(str::to_owned),
                size_bytes: fields
                    .next()
                    .flatten()
                    .and_then(|size| size.parse::<u64>().ok())
                    .map(|size| size.saturating_mul(size_unit)),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, path: &str, content: &str) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().expect("parent")).expect("create directory");
        fs::write(path, content).expect("write fixture");
    }

    #[test]
    fn derivatives_are_classified_through_id_like() {
        let like = |names: &[&str]| {
            names
                .iter()
                .map(|name| (*name).to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            distro_family("ubuntu", &like(&["debian"])),
            DistroFamily::Debian
        );
        assert_eq!(
            distro_family("cachyos", &like(&["arch"])),
            DistroFamily::Arch
        );
        assert_eq!(
            distro_family("zorin", &like(&["ubuntu", "debian"])),
            DistroFamily::Debian
        );
        assert_eq!(
            distro_family("nobara", &like(&["rhel", "fedora"])),
            DistroFamily::Fedora
        );
        assert_eq!(distro_family("void", &[]), DistroFamily::Unknown);
    }

    #[test]
    fn desktop_lists_are_understood() {
        assert_eq!(desktop_session("ubuntu:GNOME"), DesktopSession::Gnome);
        assert_eq!(desktop_session("KDE"), DesktopSession::Kde);
        assert_eq!(desktop_session("X-Cinnamon"), DesktopSession::Other);
        assert_eq!(desktop_session(""), DesktopSession::None);
    }

    #[test]
    fn xwayland_is_still_wayland() {
        assert_eq!(display_server("", true, true), DisplayServer::Wayland);
        assert_eq!(display_server("x11", false, true), DisplayServer::X11);
        assert_eq!(display_server("tty", false, false), DisplayServer::None);
    }

    #[test]
    fn mouse_battery_is_not_the_laptop_battery() {
        let root = tempfile::tempdir().expect("tempdir");
        let base = "sys/class/power_supply";
        write(root.path(), &format!("{base}/AC/type"), "Mains\n");
        write(root.path(), &format!("{base}/AC/online"), "0\n");
        write(root.path(), &format!("{base}/hid_mouse/type"), "Battery\n");
        write(root.path(), &format!("{base}/hid_mouse/scope"), "Device\n");
        write(root.path(), &format!("{base}/hid_mouse/capacity"), "5\n");
        write(root.path(), &format!("{base}/BAT0/type"), "Battery\n");
        write(root.path(), &format!("{base}/BAT0/capacity"), "64\n");
        write(root.path(), &format!("{base}/BAT0/status"), "Discharging\n");

        let status = power_status(root.path());
        assert_eq!(status.source, PowerSource::Battery);
        assert_eq!(
            status.battery,
            Some(Battery {
                percent: Some(64),
                charging: false
            })
        );
    }

    #[test]
    fn missing_sysfs_is_reported_as_unknown() {
        let root = tempfile::tempdir().expect("tempdir");
        assert_eq!(power_status(root.path()).source, PowerSource::Unknown);
        assert!(gpus(root.path()).is_empty());
    }

    #[test]
    fn gpu_is_described_from_sysfs_and_pci_ids() {
        let root = tempfile::tempdir().expect("tempdir");
        let device = "sys/class/drm/card1/device";
        write(root.path(), &format!("{device}/vendor"), "0x1002\n");
        write(root.path(), &format!("{device}/device"), "0x73bf\n");
        write(
            root.path(),
            &format!("{device}/mem_info_vram_total"),
            "17163091968\n",
        );
        write(
            root.path(),
            &format!("{device}/uevent"),
            "DRIVER=amdgpu\nPCI_CLASS=30000\n",
        );
        write(
            root.path(),
            "sys/class/drm/card1-HDMI-A-1/status",
            "connected\n",
        );
        write(
            root.path(),
            "usr/share/hwdata/pci.ids",
            "1001  Other\n\t73bf  Wrong vendor\n1002  Advanced Micro Devices\n\t73bf  Navi 21\n\t\t1002 0001  Sub\n1003  Next\n",
        );

        let found = gpus(root.path());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "AMD Navi 21");
        assert_eq!(found[0].driver, Reading::available("amdgpu".to_owned()));
        assert_eq!(
            found[0].dedicated_memory_bytes,
            Reading::available(17_163_091_968)
        );
    }

    #[test]
    fn gpu_without_database_keeps_its_identifiers() {
        let root = tempfile::tempdir().expect("tempdir");
        write(root.path(), "sys/class/drm/card0/device/vendor", "0x10de\n");
        write(root.path(), "sys/class/drm/card0/device/device", "0x28e0\n");
        let found = gpus(root.path());
        assert_eq!(found[0].name, "NVIDIA [10de:28e0]");
        assert_eq!(
            found[0].dedicated_memory_bytes.reason(),
            Some(UnavailableReason::NotExposedByHardware)
        );
    }

    #[test]
    fn package_lists() {
        let apps = parse_packages("vim\t2:9.1\tDebian Vim <a@b>\t4000\nx\t1\t(none)\t\n", 1024);
        assert_eq!(apps[0].size_bytes, Some(4_096_000));
        assert_eq!(apps[1].publisher, None);
        assert_eq!(apps[1].size_bytes, None);
        let apps = parse_packages("linux 6.18-1\n", 1);
        assert_eq!(apps[0].version.as_deref(), Some("6.18-1"));
    }
}
