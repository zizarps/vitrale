//! Memory speed from the SMBIOS tables that the firmware publishes.
//!
//! The parser works on bytes, so tests run on any platform. Offsets come from
//! the "Memory Device (Type 17)" table of the DMTF specification, DSP0134.

use vitrale_shared::{MemorySpeed, Reading, UnavailableReason};

const MEMORY_DEVICE: u8 = 17;
const END_OF_TABLE: u8 = 127;
const DDR4: u8 = 0x1A;
const DDR5: u8 = 0x22;

/// Reads the speed of the installed modules.
pub(crate) fn memory_speed() -> Reading<MemorySpeed> {
    match table() {
        Ok(table) => Reading::from_option(speed(&table), UnavailableReason::NotExposedByHardware),
        Err(reason) => Reading::unavailable(reason),
    }
}

#[cfg(windows)]
fn table() -> Result<Vec<u8>, UnavailableReason> {
    use windows::Win32::System::SystemInformation::{GetSystemFirmwareTable, RSMB};

    // SAFETY: without a buffer the call only returns the size it needs.
    let size = unsafe { GetSystemFirmwareTable(RSMB, 0, None) };
    let mut buffer = vec![0; size as usize];
    // SAFETY: the binding passes the length of the slice.
    let written = unsafe { GetSystemFirmwareTable(RSMB, 0, Some(&mut buffer)) };
    if written == 0 || written > size {
        return Err(UnavailableReason::QueryFailed);
    }
    // RawSMBIOSData starts with four version bytes and the length.
    buffer
        .get(8..written as usize)
        .map(<[u8]>::to_vec)
        .ok_or(UnavailableReason::QueryFailed)
}

/// Distributions only let the administrator read it.
#[cfg(target_os = "linux")]
fn table() -> Result<Vec<u8>, UnavailableReason> {
    std::fs::read("/sys/firmware/dmi/tables/DMI").map_err(|error| match error.kind() {
        std::io::ErrorKind::PermissionDenied => UnavailableReason::PermissionDenied,
        std::io::ErrorKind::NotFound => UnavailableReason::NotExposedByHardware,
        _ => UnavailableReason::QueryFailed,
    })
}

#[cfg(not(any(windows, target_os = "linux")))]
fn table() -> Result<Vec<u8>, UnavailableReason> {
    Err(UnavailableReason::NotSupportedByPlatform)
}

/// The slowest module decides, because all of them run at the same speed.
fn speed(table: &[u8]) -> Option<MemorySpeed> {
    let modules: Vec<MemorySpeed> = structures(table)
        .filter(|(kind, ..)| *kind == MEMORY_DEVICE)
        // An empty slot has size zero.
        .filter(|(_, data, _)| word(data, 0x0C).is_some_and(|size| size != 0))
        .map(|(_, data, strings)| module(data, strings))
        .collect::<Option<_>>()?;
    Some(MemorySpeed {
        configured_mts: modules.iter().map(|module| module.configured_mts).min()?,
        rated_mts: modules.iter().map(|module| module.rated_mts).min()?,
    })
}

fn module(data: &[u8], strings: &[u8]) -> Option<MemorySpeed> {
    let kind = *data.get(0x12)?;
    let declared = transfer_rate(data, 0x15, 0x54)?;
    let configured_mts = transfer_rate(data, 0x20, 0x58)?;
    // Some firmware writes the clock, half of the transfer rate.
    let slowest = match kind {
        DDR4 => 2133,
        DDR5 => 3200,
        _ => declared / 2 + 1,
    };
    if configured_mts < slowest {
        return None;
    }
    // With its profile off, many boards only declare the base speed.
    let printed = data
        .get(0x1A)
        .and_then(|index| string(strings, *index))
        .and_then(|part| part_number_speed(kind, &part));
    let rated_mts = declared.max(printed.unwrap_or(0));
    // Exactly half can be the clock of a module that runs at full speed.
    if (configured_mts * 2).abs_diff(rated_mts) <= rated_mts / 50 {
        return None;
    }
    Some(MemorySpeed {
        configured_mts,
        rated_mts,
    })
}

/// A field of two bytes, or its extension of four when it does not fit.
fn transfer_rate(data: &[u8], offset: usize, extended: usize) -> Option<u32> {
    match word(data, offset)? {
        0 => None,
        u16::MAX => {
            let bytes = data.get(extended..extended + 4)?;
            Some(u32::from_le_bytes(bytes.try_into().ok()?) & 0x7FFF_FFFF)
        }
        value => Some(u32::from(value)),
    }
}

fn word(data: &[u8], offset: usize) -> Option<u16> {
    let bytes = data.get(offset..offset + 2)?;
    Some(u16::from_le_bytes(bytes.try_into().ok()?))
}

/// Splits the table in type, formatted area and strings.
fn structures(mut table: &[u8]) -> impl Iterator<Item = (u8, &[u8], &[u8])> {
    std::iter::from_fn(move || {
        let (kind, length) = (*table.first()?, usize::from(*table.get(1)?));
        if kind == END_OF_TABLE || length < 4 {
            return None;
        }
        let (data, rest) = table.split_at_checked(length)?;
        let end = rest.windows(2).position(|pair| pair == [0, 0])?;
        table = &rest[end + 2..];
        Some((kind, data, &rest[..end]))
    })
}

fn string(strings: &[u8], index: u8) -> Option<String> {
    let text = strings
        .split(|byte| *byte == 0)
        .nth(usize::from(index).checked_sub(1)?)?;
    Some(String::from_utf8_lossy(text).trim().to_uppercase())
}

/// Speed in the part numbers of G.Skill, Corsair and Kingston.
///
/// Any other format gives nothing: a wrong speed is worse than none.
fn part_number_speed(kind: u8, part: &str) -> Option<u32> {
    let generation = match kind {
        DDR4 => '4',
        DDR5 => '5',
        _ => return None,
    };
    let digits = |text: &str, count: usize| -> Option<u32> {
        let (number, rest) = text.split_at_checked(count)?;
        let complete = number.bytes().all(|byte| byte.is_ascii_digit())
            && rest.starts_with(|next: char| next.is_ascii_alphabetic());
        complete.then(|| number.parse().ok()).flatten()
    };
    let speed = if let Some(rest) = part.strip_prefix('F') {
        // F4-3600C16-8GVK, F5-6000J3038F16G
        digits(rest.strip_prefix(generation)?.strip_prefix('-')?, 4)?
    } else if part.starts_with("CM") {
        // CMK16GX4M2B3200C16, CMK32GX5M2B6000C36
        let (_, rest) = part.split_once(&format!("GX{generation}M"))?;
        // The number of modules, and usually a letter with the version.
        let rest = rest.trim_start_matches(|next: char| next.is_ascii_digit());
        digits(
            rest.strip_prefix(|next: char| next.is_ascii_alphabetic())?,
            4,
        )?
    } else {
        // KF432C16BB/8, KF560C36BBE-16, HX432C16FB3/8
        let rest = part
            .strip_prefix("KF")
            .or_else(|| part.strip_prefix("HX"))?
            .strip_prefix(generation)?;
        match digits(rest, 2)? {
            // Rounded in the part number.
            21 => 2133,
            26 => 2666,
            29 => 2933,
            37 => 3733,
            42 => 4266,
            53 => 5333,
            hundreds => hundreds * 100,
        }
    };
    (2133..=10_000).contains(&speed).then_some(speed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(kind: u8, size: u16, declared: u16, configured: u16, part: &str) -> Vec<u8> {
        let mut data = vec![0; 0x5C];
        data[0] = MEMORY_DEVICE;
        data[1] = 0x5C;
        data[0x0C..0x0E].copy_from_slice(&size.to_le_bytes());
        data[0x12] = kind;
        data[0x15..0x17].copy_from_slice(&declared.to_le_bytes());
        data[0x1A] = 2;
        data[0x20..0x22].copy_from_slice(&configured.to_le_bytes());
        data.extend(b"DIMM 0\0");
        // SMBIOS has no empty strings: two zeros in a row end the structure.
        if !part.is_empty() {
            data.extend(part.as_bytes());
            data.push(0);
        }
        data.push(0);
        data
    }

    fn mts(configured_mts: u32, rated_mts: u32) -> Option<MemorySpeed> {
        Some(MemorySpeed {
            configured_mts,
            rated_mts,
        })
    }

    #[test]
    fn slowest_module_decides_and_empty_slots_are_ignored() {
        let mut table = vec![0, 4, 0, 0, 0, 0];
        table.extend(device(DDR5, 0, 0, 0, ""));
        table.extend(device(DDR5, 16_384, 5600, 4800, "HMCG78MEBSA092N"));
        table.extend(device(DDR5, 16_384, 4800, 4800, "DDR-C500"));
        table.extend([END_OF_TABLE, 4, 0, 0, 0, 0]);
        assert_eq!(speed(&table), mts(4800, 4800));
    }

    #[test]
    fn part_number_completes_the_base_speed() {
        let table = device(DDR4, 8192, 2133, 2133, "CMK16GX4M2B3200C16  ");
        assert_eq!(speed(&table), mts(2133, 3200));
    }

    #[test]
    fn extended_speed() {
        let mut table = device(DDR5, 16_384, u16::MAX, 4800, "");
        table[0x54..0x58].copy_from_slice(&70_000u32.to_le_bytes());
        assert_eq!(speed(&table), mts(4800, 70_000));
    }

    #[test]
    fn doubtful_values_give_nothing() {
        // The clock of DDR4-3200, an unknown speed, and a cut table.
        assert_eq!(speed(&device(DDR4, 8192, 3200, 1600, "")), None);
        assert_eq!(speed(&device(DDR5, 16_384, 8000, 4000, "")), None);
        assert_eq!(speed(&device(DDR4, 8192, 3200, 0, "")), None);
        assert_eq!(speed(&device(DDR4, 8192, 3200, 3200, "")[..40]), None);
        assert_eq!(speed(&[]), None);
    }

    #[test]
    fn known_part_numbers() {
        for (kind, part, expected) in [
            (DDR4, "F4-3600C16-8GVK", Some(3600)),
            (DDR5, "F5-6000J3038F16G", Some(6000)),
            (DDR4, "CMK16GX4M2B3200C16", Some(3200)),
            (DDR5, "CMK32GX5M2B6000C36", Some(6000)),
            (DDR4, "KF432C16BB/8", Some(3200)),
            (DDR4, "HX426C16FB3/8", Some(2666)),
            (DDR5, "KF560C36BBE-16", Some(6000)),
            // Another generation, another maker, and broken names.
            (DDR5, "KF432C16BB/8", None),
            (DDR5, "HMCG78MEBSA092N", None),
            (DDR4, "F4-", None),
            (DDR4, "KF4é", None),
            (DDR4, "", None),
        ] {
            assert_eq!(part_number_speed(kind, part), expected, "{part}");
        }
    }
}
