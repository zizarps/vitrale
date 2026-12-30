use std::io;
use std::path::PathBuf;

use optimizer_shared::StartupEntry;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, HLOCAL, LocalFree};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Power::{
    ACCESS_SCHEME, PowerEnumerate, PowerGetActiveScheme, PowerSetActiveScheme,
};
use windows::Win32::UI::Shell::{
    FOLDERID_LocalAppData, IsUserAnAdmin, KF_FLAG_DEFAULT, SHGetKnownFolderPath,
};
use windows::core::{GUID, HRESULT};
use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE, Type};

use crate::startup::{APPROVED_KEY, RUN_KEY, approved_value, is_approved};
use crate::store::{Store, Target, Value, unsupported};

pub(crate) struct WindowsStore;

impl Store for WindowsStore {
    fn read(&self, target: &Target) -> io::Result<Value> {
        match target {
            Target::Registry { key, name } => read_registry(key, name),
            Target::PowerPlan => active_scheme().map(|scheme| Value::Text(format_guid(&scheme))),
            Target::GSettings { .. } | Target::Autostart { .. } => Err(unsupported()),
        }
    }

    fn write(&self, target: &Target, value: &Value) -> io::Result<()> {
        match (target, value) {
            (Target::Registry { key, name }, value) => {
                let key = CURRENT_USER.create(key)?;
                match value {
                    Value::Absent => key.remove_value(name),
                    Value::Integer(number) => key.set_u32(name, *number),
                    Value::Text(text) => key.set_string(name, text),
                    Value::Binary(bytes) => key.set_bytes(name, Type::Bytes, bytes),
                }?;
                Ok(())
            }
            (Target::PowerPlan, Value::Text(scheme)) => {
                let scheme = parse_guid(scheme)
                    .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
                // SAFETY: the pointer refers to a GUID that outlives the call.
                let status = unsafe { PowerSetActiveScheme(None, Some(&raw const scheme)) };
                check(status.0)
            }
            _ => Err(unsupported()),
        }
    }

    fn accepts(&self, target: &Target, value: &Value) -> bool {
        match (target, value) {
            (Target::PowerPlan, Value::Text(scheme)) => {
                parse_guid(scheme).is_some_and(|scheme| schemes().contains(&scheme))
            }
            _ => true,
        }
    }
}

fn check(status: u32) -> io::Result<()> {
    if status == ERROR_SUCCESS.0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status.cast_signed()))
    }
}

fn is_missing(error: &windows::core::Error) -> bool {
    error.code() == HRESULT::from_win32(ERROR_FILE_NOT_FOUND.0)
}

fn read_registry(key: &str, name: &str) -> io::Result<Value> {
    let value = CURRENT_USER.open(key).and_then(|key| key.get_value(name));
    let value = match value {
        Ok(value) => value,
        Err(error) if is_missing(&error) => return Ok(Value::Absent),
        Err(error) => return Err(error.into()),
    };
    match value.ty() {
        Type::U32 => Ok(Value::Integer(u32::try_from(value)?)),
        Type::String => Ok(Value::Text(String::try_from(value)?)),
        Type::Bytes => Ok(Value::Binary(value.to_vec())),
        // Another type could not be put back exactly as it was.
        other => Err(io::Error::other(format!("unexpected type {other:?}"))),
    }
}

fn active_scheme() -> io::Result<GUID> {
    let mut pointer = std::ptr::null_mut::<GUID>();
    // SAFETY: `pointer` is a valid place for the function to store its result.
    let status = unsafe { PowerGetActiveScheme(None, &raw mut pointer) };
    check(status.0)?;
    if pointer.is_null() {
        return Err(io::Error::other("no active power plan"));
    }
    // SAFETY: on success it points to a GUID allocated for the caller.
    let scheme = unsafe { *pointer };
    // SAFETY: the documentation requires releasing it once with LocalFree.
    unsafe { LocalFree(Some(HLOCAL(pointer.cast()))) };
    Ok(scheme)
}

/// Power plans installed on this computer. Many laptops hide the classic ones.
fn schemes() -> Vec<GUID> {
    (0..)
        .map_while(|index| {
            let mut scheme = GUID::zeroed();
            let mut size = size_of::<GUID>() as u32;
            // SAFETY: the buffer is a GUID and `size` holds its length.
            let status = unsafe {
                PowerEnumerate(
                    None,
                    None,
                    None,
                    ACCESS_SCHEME,
                    index,
                    Some((&raw mut scheme).cast()),
                    &raw mut size,
                )
            };
            (status == ERROR_SUCCESS).then_some(scheme)
        })
        .collect()
}

fn format_guid(guid: &GUID) -> String {
    format!("{guid:?}").to_ascii_lowercase()
}

fn parse_guid(text: &str) -> Option<GUID> {
    let digits = text.replace('-', "");
    (digits.len() == 32)
        .then(|| u128::from_str_radix(&digits, 16).ok())
        .flatten()
        .map(GUID::from_u128)
}

pub(crate) fn is_elevated() -> bool {
    // SAFETY: the function has no parameters or preconditions.
    unsafe { IsUserAnAdmin() }.as_bool()
}

pub(crate) fn local_app_data() -> Option<PathBuf> {
    // SAFETY: the identifier is a static constant.
    let path =
        unsafe { SHGetKnownFolderPath(&FOLDERID_LocalAppData, KF_FLAG_DEFAULT, None) }.ok()?;
    // SAFETY: on success it is a valid, null terminated string.
    let text = unsafe { path.to_string() };
    // SAFETY: the documentation requires releasing it once with CoTaskMemFree.
    unsafe { CoTaskMemFree(Some(path.0.cast_const().cast())) };
    text.ok().map(PathBuf::from)
}

fn run_values(root: &Key, key: &str) -> Vec<(String, String)> {
    let Ok(key) = root.open(key) else {
        return Vec::new();
    };
    let Ok(values) = key.values() else {
        return Vec::new();
    };
    values
        .filter_map(|(name, value)| Some((name, String::try_from(value).ok()?)))
        .collect()
}

pub(crate) fn startup_entries() -> Vec<StartupEntry> {
    const RUN_32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
    const APPROVED_32: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32";

    let sources = [
        ("user", CURRENT_USER, RUN_KEY, APPROVED_KEY),
        ("machine", LOCAL_MACHINE, RUN_KEY, APPROVED_KEY),
        ("machine32", LOCAL_MACHINE, RUN_32, APPROVED_32),
    ];
    let mut entries = Vec::new();
    for (scope, root, run, approved) in sources {
        let approved = root.open(approved).ok();
        for (name, command) in run_values(root, run) {
            let state = approved
                .as_ref()
                .and_then(|key| key.get_value(&name).ok())
                .map(|value| value.to_vec());
            entries.push(StartupEntry {
                id: format!("{scope}:{name}"),
                name,
                command,
                enabled: is_approved(state.as_deref()),
                can_change: scope == "user",
            });
        }
    }
    entries
}

/// Setting and value that enable or disable an entry of the user.
pub(crate) fn startup_change(id: &str, enabled: bool) -> Option<(Target, Value)> {
    let name = id.strip_prefix("user:")?;
    let exists = run_values(CURRENT_USER, RUN_KEY)
        .iter()
        .any(|(known, _)| known == name);
    exists.then(|| {
        (
            Target::Registry {
                key: APPROVED_KEY.to_owned(),
                name: name.to_owned(),
            },
            approved_value(enabled),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Removes the test key even if an assertion fails.
    struct TestKey(String);

    impl Drop for TestKey {
        fn drop(&mut self) {
            let _ = CURRENT_USER.remove_tree(&self.0);
        }
    }

    #[test]
    fn registry_values_survive_a_round_trip() {
        let key = TestKey(format!(r"Software\OptimizerTest-{}", std::process::id()));
        let target = Target::Registry {
            key: key.0.clone(),
            name: "value".to_owned(),
        };
        assert_eq!(WindowsStore.read(&target).expect("missing"), Value::Absent);
        for value in [
            Value::Integer(7),
            Value::Text("text".to_owned()),
            Value::Binary(vec![3, 0, 255]),
            Value::Absent,
        ] {
            WindowsStore.write(&target, &value).expect("write");
            assert_eq!(WindowsStore.read(&target).expect("read"), value);
        }
        // A type that could not be restored exactly is refused.
        CURRENT_USER
            .create(&key.0)
            .and_then(|key| key.set_u64("value", 1))
            .expect("other type");
        assert!(WindowsStore.read(&target).is_err());
    }

    #[test]
    fn the_active_power_plan_is_one_of_the_installed() {
        let active = WindowsStore.read(&Target::PowerPlan).expect("plan");
        assert!(WindowsStore.accepts(&Target::PowerPlan, &active));
        let missing = Value::Text("00000000-0000-0000-0000-000000000001".to_owned());
        assert!(!WindowsStore.accepts(&Target::PowerPlan, &missing));
    }

    #[test]
    fn guid_text() {
        let text = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
        assert_eq!(format_guid(&parse_guid(text).expect("guid")), text);
        assert_eq!(parse_guid("8c5e"), None);
    }

    #[test]
    fn local_data_directory_exists() {
        assert!(local_app_data().expect("directory").is_dir());
    }
}
