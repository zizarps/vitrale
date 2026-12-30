use std::ffi::c_void;
use std::mem::{size_of, transmute};

use vitrale_shared::{
    Battery, GpuInfo, GpuKind, InstalledApp, PowerSource, PowerStatus, Reading, UnavailableReason,
    WindowsInfo,
};
use windows::Wdk::Graphics::Direct3D::{
    D3DKMT_ADAPTERTYPE, D3DKMT_CLOSEADAPTER, D3DKMT_OPENADAPTERFROMLUID, D3DKMT_QUERYADAPTERINFO,
    D3DKMTCloseAdapter, D3DKMTOpenAdapterFromLuid, D3DKMTQueryAdapterInfo, KMTQAITYPE_ADAPTERTYPE,
};
use windows::Win32::Foundation::LUID;
use windows::Win32::Globalization::GetUserDefaultLocaleName;
use windows::Win32::Graphics::DXCore::{IDXCoreAdapter, IDXCoreAdapterFactory, IsIntegrated};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIAdapter1, IDXGIDevice, IDXGIFactory1,
};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::core::{GUID, HRESULT, Interface, s, w};
use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE};

const CURRENT_VERSION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
const FIRST_WINDOWS_11_BUILD: u32 = 22_000;

pub(crate) fn version_details() -> WindowsInfo {
    let key = LOCAL_MACHINE.open(CURRENT_VERSION).ok();
    let text = |name: &str| key.as_ref().and_then(|key| key.get_string(name).ok());
    WindowsInfo {
        build: text("CurrentBuildNumber")
            .and_then(|build| build.parse().ok())
            .unwrap_or(0),
        revision: key.as_ref().and_then(|key| key.get_u32("UBR").ok()),
        display_version: text("DisplayVersion"),
        edition_id: text("EditionID"),
    }
}

pub(crate) fn is_server() -> bool {
    LOCAL_MACHINE
        .open(CURRENT_VERSION)
        .and_then(|key| key.get_string("InstallationType"))
        .is_ok_and(|kind| kind.starts_with("Server"))
}

/// The registry still says "Windows 10" on Windows 11, so the build decides.
pub(crate) const fn product_name(build: u32, server: bool) -> &'static str {
    if server {
        "Windows Server"
    } else if build >= FIRST_WINDOWS_11_BUILD {
        "Windows 11"
    } else if build >= 10_240 {
        "Windows 10"
    } else {
        "Windows"
    }
}

pub(crate) fn installed_apps() -> Vec<InstalledApp> {
    const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    const UNINSTALL_32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";

    let mut apps = Vec::new();
    for (root, path) in [
        (LOCAL_MACHINE, UNINSTALL),
        (LOCAL_MACHINE, UNINSTALL_32),
        (CURRENT_USER, UNINSTALL),
    ] {
        let Ok(list) = root.open(path) else {
            continue;
        };
        let Ok(names) = list.keys() else {
            continue;
        };
        apps.extend(
            names
                .filter_map(|name| list.open(name).ok())
                .filter_map(|key| installed_app(&key)),
        );
    }
    apps
}

fn installed_app(key: &Key) -> Option<InstalledApp> {
    let text = |name: &str| key.get_string(name).ok().filter(|text| !text.is_empty());
    let number = |name: &str| key.get_u32(name).ok();
    // Components and updates that Windows itself hides from its list.
    if number("SystemComponent") == Some(1) || text("ParentKeyName").is_some() {
        return None;
    }
    Some(InstalledApp {
        name: text("DisplayName")?,
        version: text("DisplayVersion"),
        publisher: text("Publisher"),
        size_bytes: number("EstimatedSize").map(|kib| u64::from(kib) * 1024),
    })
}

pub(crate) fn user_locale() -> Option<String> {
    let mut buffer = [0u16; 85];
    // SAFETY: the binding passes the slice length, so the call cannot write past it.
    let written = unsafe { GetUserDefaultLocaleName(&mut buffer) };
    let length = usize::try_from(written).ok()?.checked_sub(1)?;
    Some(String::from_utf16_lossy(buffer.get(..length)?))
}

pub(crate) fn power_status() -> Option<PowerStatus> {
    let mut raw = SYSTEM_POWER_STATUS::default();
    // SAFETY: `raw` is a valid, exclusively borrowed structure of the expected type.
    unsafe { GetSystemPowerStatus(&raw mut raw) }.ok()?;
    Some(decode_power(&raw))
}

fn decode_power(raw: &SYSTEM_POWER_STATUS) -> PowerStatus {
    const CHARGING: u8 = 8;
    const NO_BATTERY: u8 = 128;
    const UNKNOWN: u8 = 255;

    let has_battery = raw.BatteryFlag != UNKNOWN && raw.BatteryFlag & NO_BATTERY == 0;
    PowerStatus {
        source: match raw.ACLineStatus {
            0 => PowerSource::Battery,
            1 => PowerSource::Ac,
            _ => PowerSource::Unknown,
        },
        battery: has_battery.then(|| Battery {
            percent: (raw.BatteryLifePercent <= 100).then_some(raw.BatteryLifePercent),
            charging: raw.BatteryFlag & CHARGING != 0,
        }),
    }
}

pub(crate) fn gpus() -> Vec<GpuInfo> {
    // SAFETY: plain factory creation; the interface is reference counted by the binding.
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else {
        return Vec::new();
    };
    let dxcore = dxcore_factory();
    (0..)
        // SAFETY: the factory is alive; an index past the end returns an error and ends the loop.
        .map_while(|index| unsafe { factory.EnumAdapters1(index) }.ok())
        .filter_map(|adapter| describe_adapter(&adapter, dxcore.as_ref()))
        .collect()
}

/// Windows 10 before version 2004 has no DXCore, so it is not linked.
fn dxcore_factory() -> Option<IDXCoreAdapterFactory> {
    type Create = unsafe extern "system" fn(*const GUID, *mut *mut c_void) -> HRESULT;

    // SAFETY: only the system directory is searched, and the library stays loaded.
    let library = unsafe { LoadLibraryExW(w!("dxcore.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) };
    // SAFETY: the module handle is valid and the name ends in zero.
    let function = unsafe { GetProcAddress(library.ok()?, s!("DXCoreCreateAdapterFactory")) }?;
    // SAFETY: this is the signature documented in dxcore.h.
    let create = unsafe { transmute::<unsafe extern "system" fn() -> isize, Create>(function) };
    let mut factory = std::ptr::null_mut();
    // SAFETY: both pointers are valid during the call.
    unsafe { create(&IDXCoreAdapterFactory::IID, &raw mut factory) }
        .ok()
        .ok()?;
    // SAFETY: on success the pointer is an owned interface of the requested type.
    (!factory.is_null()).then(|| unsafe { IDXCoreAdapterFactory::from_raw(factory) })
}

fn dxcore_kind(factory: &IDXCoreAdapterFactory, luid: LUID) -> Option<GpuKind> {
    // SAFETY: the factory is alive and the identifier is valid during the call.
    let adapter: IDXCoreAdapter = unsafe { factory.GetAdapterByLuid(&raw const luid) }.ok()?;
    let mut integrated = 0u8;
    // SAFETY: the property is a C++ `bool`, of one byte, and DXCore checks the size.
    unsafe { adapter.GetProperty(IsIntegrated, size_of::<u8>(), (&raw mut integrated).cast()) }
        .ok()?;
    Some(if integrated == 0 {
        GpuKind::Discrete
    } else {
        GpuKind::Integrated
    })
}

fn describe_adapter(
    adapter: &IDXGIAdapter1,
    dxcore: Option<&IDXCoreAdapterFactory>,
) -> Option<GpuInfo> {
    // SAFETY: the adapter is a live interface obtained from the factory.
    let description = unsafe { adapter.GetDesc1() }.ok()?;
    if description.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0.cast_unsigned() != 0 {
        return None;
    }
    let flags = adapter_type_flags(description.AdapterLuid);
    if flags.is_some_and(is_virtual_adapter) {
        return None;
    }

    let name_length = description
        .Description
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(description.Description.len());

    // SAFETY: the adapter is alive and the interface identifier is a static constant.
    let driver = unsafe { adapter.CheckInterfaceSupport(&IDXGIDevice::IID) }.ok();

    Some(GpuInfo {
        adapter_id: adapter_id(description.AdapterLuid),
        name: String::from_utf16_lossy(&description.Description[..name_length]),
        vendor_id: description.VendorId,
        device_id: description.DeviceId,
        kind: flags
            .and_then(gpu_kind)
            .or_else(|| dxcore_kind(dxcore?, description.AdapterLuid))
            .unwrap_or(GpuKind::Unknown),
        dedicated_memory_bytes: Reading::available(description.DedicatedVideoMemory as u64),
        driver: Reading::from_option(
            driver.map(|version| format_driver_version(version.cast_unsigned())),
            UnavailableReason::QueryFailed,
        ),
    })
}

pub(crate) fn adapter_id(luid: LUID) -> String {
    format!("luid_0x{:08x}_0x{:08x}", luid.HighPart, luid.LowPart)
}

fn format_driver_version(version: u64) -> String {
    let part = |shift: u32| (version >> shift) & 0xffff;
    format!("{}.{}.{}.{}", part(48), part(32), part(16), part(0))
}

/// Reads the `D3DKMT_ADAPTERTYPE` bit field of an adapter.
fn adapter_type_flags(luid: LUID) -> Option<u32> {
    let mut open = D3DKMT_OPENADAPTERFROMLUID {
        AdapterLuid: luid,
        hAdapter: 0,
    };
    // SAFETY: `open` is a valid in/out structure.
    unsafe { D3DKMTOpenAdapterFromLuid(&raw mut open) }
        .ok()
        .ok()?;

    let mut kind = D3DKMT_ADAPTERTYPE::default();
    let mut query = D3DKMT_QUERYADAPTERINFO {
        hAdapter: open.hAdapter,
        Type: KMTQAITYPE_ADAPTERTYPE,
        pPrivateDriverData: (&raw mut kind).cast(),
        PrivateDriverDataSize: size_of::<D3DKMT_ADAPTERTYPE>() as u32,
    };
    // SAFETY: the data pointer and size describe `kind`, which outlives the call.
    let result = unsafe { D3DKMTQueryAdapterInfo(&raw mut query) };
    // SAFETY: the handle was opened above and is closed exactly once. A failure
    // to close leaves nothing to recover, so the status is not used.
    let _ = unsafe {
        D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER {
            hAdapter: open.hAdapter,
        })
    };
    result.ok().ok()?;
    // SAFETY: both members of the union are plain 32-bit integers.
    Some(unsafe { kind.Anonymous.Value })
}

// Bit positions documented for D3DKMT_ADAPTERTYPE in d3dkmthk.h.
const SOFTWARE_DEVICE: u32 = 1 << 2;
const HYBRID_DISCRETE: u32 = 1 << 4;
const HYBRID_INTEGRATED: u32 = 1 << 5;
const INDIRECT_DISPLAY_DEVICE: u32 = 1 << 6;

const fn is_virtual_adapter(flags: u32) -> bool {
    flags & (SOFTWARE_DEVICE | INDIRECT_DISPLAY_DEVICE) != 0
}

/// These flags only exist on hybrid machines.
const fn gpu_kind(flags: u32) -> Option<GpuKind> {
    if flags & HYBRID_DISCRETE != 0 {
        Some(GpuKind::Discrete)
    } else if flags & HYBRID_INTEGRATED != 0 {
        Some(GpuKind::Integrated)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_number_decides_the_product_name() {
        assert_eq!(product_name(19_045, false), "Windows 10");
        assert_eq!(product_name(21_999, false), "Windows 10");
        assert_eq!(product_name(22_000, false), "Windows 11");
        assert_eq!(product_name(26_100, true), "Windows Server");
    }

    #[test]
    fn dxcore_agrees_with_the_hybrid_flags() {
        // SAFETY: plain factory creation.
        let factory = unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }.expect("factory");
        let Some(dxcore) = dxcore_factory() else {
            return;
        };
        // SAFETY: the factory is alive; an index past the end returns an error.
        for adapter in (0..).map_while(|index| unsafe { factory.EnumAdapters1(index) }.ok()) {
            // SAFETY: the adapter is alive.
            let luid = unsafe { adapter.GetDesc1() }
                .expect("description")
                .AdapterLuid;
            if let Some(kind) = adapter_type_flags(luid).and_then(gpu_kind) {
                assert_eq!(dxcore_kind(&dxcore, luid), Some(kind));
            }
        }
    }

    #[test]
    fn driver_version_is_split_in_four_parts() {
        assert_eq!(
            format_driver_version(0x0020_0000_0065_1BB7),
            "32.0.101.7095"
        );
    }

    #[test]
    fn desktop_without_battery() {
        let status = decode_power(&SYSTEM_POWER_STATUS {
            ACLineStatus: 1,
            BatteryFlag: 128,
            BatteryLifePercent: 255,
            ..Default::default()
        });
        assert_eq!(status.source, PowerSource::Ac);
        assert_eq!(status.battery, None);
    }

    #[test]
    fn charging_laptop() {
        let status = decode_power(&SYSTEM_POWER_STATUS {
            ACLineStatus: 1,
            BatteryFlag: 8,
            BatteryLifePercent: 73,
            ..Default::default()
        });
        assert_eq!(
            status.battery,
            Some(Battery {
                percent: Some(73),
                charging: true
            })
        );
    }

    #[test]
    fn unknown_power_values_are_not_invented() {
        let status = decode_power(&SYSTEM_POWER_STATUS {
            ACLineStatus: 255,
            BatteryFlag: 255,
            BatteryLifePercent: 255,
            ..Default::default()
        });
        assert_eq!(status.source, PowerSource::Unknown);
        assert_eq!(status.battery, None);
    }

    #[test]
    fn locale_looks_like_a_language_tag() {
        let locale = user_locale().expect("locale");
        assert!(locale.len() >= 2 && !locale.contains('\0'), "{locale:?}");
    }
}
