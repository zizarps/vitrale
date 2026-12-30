//! Programs that start with the session.

use optimizer_shared::{ChangeRecord, StartupEntry};

use crate::store::{Target, Value};
use crate::{Changes, EngineError};

#[cfg_attr(not(windows), allow(dead_code, reason = "Windows only"))]
pub(crate) const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Where Task Manager stores its choice. Microsoft does not document it.
pub(crate) const APPROVED_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

/// An odd first byte means disabled. No value means enabled.
#[cfg_attr(not(windows), allow(dead_code, reason = "Windows only"))]
pub(crate) fn is_approved(state: Option<&[u8]>) -> bool {
    state
        .and_then(|bytes| bytes.first())
        .is_none_or(|first| first & 1 == 0)
}

#[cfg_attr(not(windows), allow(dead_code, reason = "Windows only"))]
pub(crate) fn approved_value(enabled: bool) -> Value {
    let mut bytes = vec![0; 12];
    bytes[0] = if enabled { 2 } else { 3 };
    Value::Binary(bytes)
}

/// Whether a name is a `.desktop` file without any directory.
pub(crate) fn is_file_name(file: &str) -> bool {
    file.ends_with(".desktop") && !file.contains(['/', '\\', '\0', ':'])
}

pub(crate) fn is_startup_target(target: &Target) -> bool {
    match target {
        Target::Registry { key, .. } => key == APPROVED_KEY,
        Target::Autostart { file } => is_file_name(file),
        Target::PowerPlan | Target::GSettings { .. } => false,
    }
}

/// Lists the programs that start with the session.
pub fn entries() -> Vec<StartupEntry> {
    #[cfg(windows)]
    return crate::windows::startup_entries();
    #[cfg(target_os = "linux")]
    return crate::linux::startup_entries();
    #[cfg(not(any(windows, target_os = "linux")))]
    return Vec::new();
}

/// Enables or disables one program. Returns `None` if nothing had to change.
pub fn set_enabled(
    changes: &Changes,
    id: &str,
    enabled: bool,
) -> Result<Option<ChangeRecord>, EngineError> {
    let entry = entries()
        .into_iter()
        .find(|entry| entry.id == id)
        .ok_or_else(|| EngineError::UnknownItem(id.to_owned()))?;
    if entry.enabled == enabled {
        return Ok(None);
    }
    #[cfg(windows)]
    let change = crate::windows::startup_change(id, enabled);
    #[cfg(target_os = "linux")]
    let change = crate::linux::startup_change(id, enabled);
    #[cfg(not(any(windows, target_os = "linux")))]
    let change = None;
    let (target, value) = change.ok_or_else(|| EngineError::NotSupported {
        target: id.to_owned(),
        detail: "belongs to every user".to_owned(),
    })?;
    toggle(changes, id, &target, &value, enabled)
}

fn toggle(
    changes: &Changes,
    id: &str,
    target: &Target,
    value: &Value,
    enabled: bool,
) -> Result<Option<ChangeRecord>, EngineError> {
    // Undoing our own change is better than writing an equivalent value,
    // because it leaves exactly what was there.
    let undo = changes.history()?.into_iter().find(|record| {
        record.status.is_active() && record.subject == subject(id) && record.changes.len() == 1
    });
    if let Some(record) = undo {
        let current = changes
            .store()
            .read(target)
            .map_err(|error| EngineError::failed(target, &error))?;
        if record.changes[0].to == current.describe() {
            tracing::debug!(id, enabled, "undoing the recorded change");
            return changes.restore(&record.id, false).map(Some);
        }
    }
    changes.set(&subject(id), target, value)
}

fn subject(id: &str) -> String {
    format!("startup:{id}")
}

#[cfg(test)]
mod tests {
    use optimizer_shared::RecordStatus;

    use super::*;
    use crate::catalog::Platform;
    use crate::changes::tests::Memory;

    #[test]
    fn approval_states() {
        assert!(is_approved(None));
        assert!(is_approved(Some(&[2, 0, 0])));
        assert!(is_approved(Some(&[6])));
        assert!(!is_approved(Some(&[3, 0, 0])));
    }

    #[test]
    fn toggling_twice_leaves_the_original_value() {
        let directory = tempfile::tempdir().expect("tempdir");
        let memory = Memory::default();
        let changes = Changes::new(
            Box::new(memory.clone()),
            Platform::Windows,
            directory.path().into(),
        );
        let target = Target::Registry {
            key: APPROVED_KEY.to_owned(),
            name: "App".to_owned(),
        };
        let set = |enabled| {
            toggle(
                &changes,
                "user:App",
                &target,
                &approved_value(enabled),
                enabled,
            )
            .expect("toggle")
            .expect("record")
        };
        assert_eq!(set(false).status, RecordStatus::Applied);
        assert_eq!(set(true).status, RecordStatus::Restored);
        assert_eq!(memory.get(&target), Value::Absent);

        // The user enables it in Task Manager and disables it here again.
        set(false);
        memory.put(&target, approved_value(true));
        set(false);
        assert_eq!(memory.get(&target), approved_value(false));
        let statuses: Vec<_> = changes
            .history()
            .expect("history")
            .iter()
            .map(|record| record.status)
            .collect();
        assert_eq!(statuses.iter().filter(|s| s.is_active()).count(), 1);
        assert!(statuses.contains(&RecordStatus::Superseded));
    }
}
