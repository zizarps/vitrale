//! Active monitors on Windows.

use std::mem::size_of;

use vitrale_shared::{MonitorInfo, Reading, UnavailableReason};
use windows::Win32::Devices::Display::{
    DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
    DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_MODE_INFO,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INDIRECT_VIRTUAL, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED,
    DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME,
    DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS,
    QDC_VIRTUAL_REFRESH_RATE_AWARE, QUERY_DISPLAY_CONFIG_FLAGS, QueryDisplayConfig,
};
use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS};
use windows::Win32::Graphics::Gdi::{
    DEVMODEW, ENUM_CURRENT_SETTINGS, ENUM_DISPLAY_SETTINGS_MODE, EnumDisplaySettingsW,
};
use windows::core::PCWSTR;

use crate::windows::adapter_id;

/// `DISPLAYCONFIG_PATH_BOOST_REFRESH_RATE` in wingdi.h.
const DYNAMIC_REFRESH: u32 = 0x10;
/// `DM_INTERLACED` in wingdi.h.
const INTERLACED: u32 = 2;

pub(crate) fn monitors() -> Reading<Vec<MonitorInfo>> {
    // Windows 10 rejects the flag, and has no dynamic refresh rate.
    let paths = active_paths(QDC_ONLY_ACTIVE_PATHS | QDC_VIRTUAL_REFRESH_RATE_AWARE)
        .or_else(|| active_paths(QDC_ONLY_ACTIVE_PATHS));
    Reading::from_option(
        paths.map(|paths| paths.iter().filter_map(describe).collect()),
        UnavailableReason::QueryFailed,
    )
}

fn active_paths(flags: QUERY_DISPLAY_CONFIG_FLAGS) -> Option<Vec<DISPLAYCONFIG_PATH_INFO>> {
    // A monitor can be connected between both calls, so try again.
    for _ in 0..3 {
        let (mut path_count, mut mode_count) = (0, 0);
        // SAFETY: both counters are valid for writing.
        let result =
            unsafe { GetDisplayConfigBufferSizes(flags, &raw mut path_count, &raw mut mode_count) };
        if result != ERROR_SUCCESS {
            return None;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
        // SAFETY: the counters hold the length of each array, and the call
        // replaces them with the number of elements it wrote.
        let result = unsafe {
            QueryDisplayConfig(
                flags,
                &raw mut path_count,
                paths.as_mut_ptr(),
                &raw mut mode_count,
                modes.as_mut_ptr(),
                None,
            )
        };
        if result == ERROR_SUCCESS {
            paths.truncate(path_count as usize);
            return Some(paths);
        }
        if result != ERROR_INSUFFICIENT_BUFFER {
            return None;
        }
    }
    None
}

fn describe(path: &DISPLAYCONFIG_PATH_INFO) -> Option<MonitorInfo> {
    let target = path.targetInfo;
    // Virtual screens of remote desktop and streaming applications.
    if target.outputTechnology == DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INDIRECT_VIRTUAL {
        return None;
    }

    let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
            r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
            size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
            adapterId: path.sourceInfo.adapterId,
            id: path.sourceInfo.id,
        },
        ..Default::default()
    };
    // SAFETY: the header describes the structure that contains it.
    if unsafe { DisplayConfigGetDeviceInfo(&raw mut source.header) } != 0 {
        return None;
    }
    let device = source.viewGdiDeviceName;

    let mut name = DISPLAYCONFIG_TARGET_DEVICE_NAME {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
            r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
            size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
            adapterId: target.adapterId,
            id: target.id,
        },
        ..Default::default()
    };
    // SAFETY: the header describes the structure that contains it. On failure
    // the name stays empty, as in the screens that have none.
    unsafe { DisplayConfigGetDeviceInfo(&raw mut name.header) };
    let mut name = text(&name.monitorFriendlyDeviceName);
    if name.is_empty() {
        name = text(&device).trim_start_matches(r"\\.\").to_owned();
    }

    let current = mode(&device, ENUM_CURRENT_SETTINGS)?;
    let refresh_hz = rounded(target.refreshRate.Numerator, target.refreshRate.Denominator)?;
    let fastest = (0..)
        .map_while(|index| mode(&device, ENUM_DISPLAY_SETTINGS_MODE(index)))
        .filter(|mode| {
            (mode.dmPelsWidth, mode.dmPelsHeight) == (current.dmPelsWidth, current.dmPelsHeight)
        })
        .filter(|mode| !is_interlaced(mode))
        .map(|mode| mode.dmDisplayFrequency)
        .max();

    Some(MonitorInfo {
        name,
        adapter_id: adapter_id(target.adapterId),
        internal: [
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL,
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED,
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED,
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS,
        ]
        .contains(&target.outputTechnology),
        width: current.dmPelsWidth,
        height: current.dmPelsHeight,
        refresh_hz,
        max_refresh_hz: fastest.unwrap_or(0).max(refresh_hz),
        dynamic_refresh: path.flags & DYNAMIC_REFRESH != 0,
    })
}

fn mode(device: &[u16; 32], index: ENUM_DISPLAY_SETTINGS_MODE) -> Option<DEVMODEW> {
    let mut mode = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    // SAFETY: Windows wrote the name with its final zero, and `mode` declares
    // its own size.
    unsafe { EnumDisplaySettingsW(PCWSTR(device.as_ptr()), index, &raw mut mode) }
        .as_bool()
        .then_some(mode)
}

fn is_interlaced(mode: &DEVMODEW) -> bool {
    // SAFETY: both members of the union are 32-bit integers.
    unsafe { mode.Anonymous2.dmDisplayFlags & INTERLACED != 0 }
}

/// 59.94 Hz is shown as 60, like Windows does.
fn rounded(numerator: u32, denominator: u32) -> Option<u32> {
    let half = u64::from(denominator) / 2;
    let hertz = (u64::from(numerator) + half).checked_div(u64::from(denominator))?;
    u32::try_from(hertz).ok().filter(|hertz| *hertz > 0)
}

fn text(units: &[u16]) -> String {
    let length = units.iter().position(|unit| *unit == 0);
    String::from_utf16_lossy(&units[..length.unwrap_or(units.len())])
        .trim()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refresh_rates_are_rounded() {
        assert_eq!(rounded(60_000, 1001), Some(60));
        assert_eq!(rounded(143_981, 1000), Some(144));
        assert_eq!(rounded(0, 1), None);
        assert_eq!(rounded(60, 0), None);
    }

    #[test]
    fn monitors_of_this_machine_are_consistent() {
        // A machine without a session, such as a build server, has none.
        for monitor in monitors().value().into_iter().flatten() {
            assert!(!monitor.name.is_empty());
            assert!(monitor.width > 0 && monitor.height > 0, "{monitor:?}");
            assert!(monitor.max_refresh_hz >= monitor.refresh_hz, "{monitor:?}");
        }
    }
}
