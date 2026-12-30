use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use optimizer_shared::{ChangeRecord, Optimization, OptimizationState, RecordStatus, ValueChange};
use serde::{Deserialize, Serialize};

use crate::catalog::{Definition, Platform, definitions};
use crate::storage::write_atomic;
use crate::store::{Store, Target, Value};
use crate::{EngineError, startup};

const RECORD_VERSION: u32 = 1;

/// One replaced value, as stored on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Replacement {
    target: Target,
    from: Value,
    to: Value,
}

/// A change as stored on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Record {
    version: u32,
    id: String,
    subject: String,
    timestamp_ms: u64,
    status: RecordStatus,
    temporary: bool,
    changes: Vec<Replacement>,
}

impl Record {
    fn summary(&self) -> ChangeRecord {
        ChangeRecord {
            id: self.id.clone(),
            subject: self.subject.clone(),
            timestamp_ms: self.timestamp_ms,
            status: self.status,
            temporary: self.temporary,
            changes: self.changes.iter().map(Replacement::summary).collect(),
        }
    }

    fn touches(&self, target: &Target) -> bool {
        self.changes.iter().any(|change| change.target == *target)
    }
}

impl Replacement {
    fn summary(&self) -> ValueChange {
        ValueChange {
            target: self.target.describe(),
            from: self.from.describe(),
            to: self.to.describe(),
        }
    }
}

/// Applies and undoes changes, keeping a record of each one on disk.
///
/// The record with the previous values is written before the first change, so
/// an interrupted operation can always be restored.
pub struct Changes {
    store: Box<dyn Store>,
    platform: Platform,
    directory: PathBuf,
}

impl std::fmt::Debug for Changes {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Changes")
            .field("directory", &self.directory)
            .finish_non_exhaustive()
    }
}

impl Changes {
    /// Uses `directory` for the records. Nothing is created until a change.
    pub fn new(store: Box<dyn Store>, platform: Platform, directory: PathBuf) -> Self {
        Self {
            store,
            platform,
            directory,
        }
    }

    pub(crate) fn store(&self) -> &dyn Store {
        self.store.as_ref()
    }

    /// Reads the situation of every optimization of this system.
    pub fn optimizations(&self) -> Result<Vec<Optimization>, EngineError> {
        let records = self.records()?;
        Ok(definitions(self.platform)
            .map(|definition| self.inspect(definition, &records))
            .collect())
    }

    fn inspect(&self, definition: &Definition, records: &[Record]) -> Optimization {
        let (state, changes) = match self.pending(&definition.desired()) {
            Ok(changes) if changes.is_empty() => (OptimizationState::Applied, changes),
            Ok(changes) => (OptimizationState::NotApplied, changes),
            Err(error) => {
                tracing::debug!(id = definition.id, %error, "optimization not available");
                (OptimizationState::Unsupported, Vec::new())
            }
        };
        Optimization {
            id: definition.id.to_owned(),
            category: definition.category,
            risk: definition.risk,
            state,
            changes: changes.iter().map(Replacement::summary).collect(),
            references: definition
                .references
                .iter()
                .map(|link| (*link).to_owned())
                .collect(),
            record: records
                .iter()
                .find(|record| record.status.is_active() && record.subject == definition.id)
                .map(|record| record.id.clone()),
        }
    }

    /// Differences between the current values and the desired ones.
    fn pending(&self, desired: &[(Target, Value)]) -> Result<Vec<Replacement>, EngineError> {
        let mut changes = Vec::new();
        for (target, value) in desired {
            let unsupported = |detail: String| EngineError::NotSupported {
                target: target.describe(),
                detail,
            };
            if !self.store.accepts(target, value) {
                return Err(unsupported("value not available".to_owned()));
            }
            let current = self
                .store
                .read(target)
                .map_err(|error| unsupported(error.to_string()))?;
            if current != *value {
                changes.push(Replacement {
                    target: target.clone(),
                    from: current,
                    to: value.clone(),
                });
            }
        }
        Ok(changes)
    }

    /// Applies one optimization. Returns `None` if nothing had to change.
    pub fn apply(&self, id: &str, temporary: bool) -> Result<Option<ChangeRecord>, EngineError> {
        let definition = definitions(self.platform)
            .find(|definition| definition.id == id)
            .ok_or_else(|| EngineError::UnknownItem(id.to_owned()))?;
        let _lock = self.lock()?;
        let desired = definition.desired();
        for record in self.records()? {
            if record.status.is_active() && desired.iter().any(|(target, _)| record.touches(target))
            {
                if record.subject == id && self.pending(&desired)?.is_empty() {
                    return Ok(None);
                }
                return Err(EngineError::Conflict {
                    subject: record.subject,
                    record: record.id,
                });
            }
        }
        self.change(id, &desired, temporary)
    }

    /// Changes one setting that is not in the catalog, such as a startup entry.
    pub(crate) fn set(
        &self,
        subject: &str,
        target: &Target,
        value: &Value,
    ) -> Result<Option<ChangeRecord>, EngineError> {
        let _lock = self.lock()?;
        let current = self
            .store
            .read(target)
            .map_err(|error| EngineError::failed(target, &error))?;
        for mut record in self.records()? {
            if !record.status.is_active() || !record.touches(target) {
                continue;
            }
            // Going back to the recorded value undoes that change; otherwise
            // someone else modified it and the record no longer describes it.
            if let [only] = record.changes.as_slice()
                && only.to == current
                && only.from == *value
            {
                return self.undo(record, false).map(Some);
            }
            record.status = RecordStatus::Superseded;
            self.save(&record)?;
        }
        self.change(subject, &[(target.clone(), value.clone())], false)
    }

    fn change(
        &self,
        subject: &str,
        desired: &[(Target, Value)],
        temporary: bool,
    ) -> Result<Option<ChangeRecord>, EngineError> {
        let changes = self.pending(desired)?;
        if changes.is_empty() {
            return Ok(None);
        }
        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| u64::try_from(time.as_millis()).unwrap_or(0));
        let id = (0..)
            .map(|suffix| format!("{timestamp_ms}-{suffix}"))
            .find(|id| !self.record_path(id).exists())
            .unwrap_or_default();
        let mut record = Record {
            version: RECORD_VERSION,
            id,
            subject: subject.to_owned(),
            timestamp_ms,
            status: RecordStatus::Pending,
            temporary,
            changes,
        };
        self.save(&record)?;

        for (index, change) in record.changes.iter().enumerate() {
            if let Err(error) = self.write(&change.target, &change.to) {
                let undone = record.changes[..=index].iter().rev().all(|change| {
                    // The failed write may have changed nothing.
                    self.store
                        .read(&change.target)
                        .is_ok_and(|current| current == change.from)
                        || self.write(&change.target, &change.from).is_ok()
                });
                // If something could not be undone, the record stays pending
                // and the user can retry with `restore`.
                if undone {
                    record.status = RecordStatus::Restored;
                    self.save(&record)?;
                }
                return Err(error);
            }
        }
        record.status = RecordStatus::Applied;
        self.save(&record)?;
        tracing::info!(subject, record = record.id, "change applied");
        Ok(Some(record.summary()))
    }

    /// Writes a value and reads it back.
    fn write(&self, target: &Target, value: &Value) -> Result<(), EngineError> {
        self.store
            .write(target, value)
            .and_then(|()| self.store.read(target))
            .and_then(|current| {
                if current == *value {
                    Ok(())
                } else {
                    Err(io::Error::other("the system did not keep the value"))
                }
            })
            .map_err(|error| EngineError::failed(target, &error))
    }

    /// Puts back the values a record replaced.
    ///
    /// Fails without changing anything if a value was modified afterwards,
    /// unless `force` is set.
    pub fn restore(&self, id: &str, force: bool) -> Result<ChangeRecord, EngineError> {
        let _lock = self.lock()?;
        let record = self
            .records()?
            .into_iter()
            .find(|record| record.id == id)
            .ok_or_else(|| EngineError::UnknownItem(id.to_owned()))?;
        if !record.status.is_active() {
            return Ok(record.summary());
        }
        self.undo(record, force)
    }

    fn undo(&self, mut record: Record, force: bool) -> Result<ChangeRecord, EngineError> {
        let mut writes = Vec::new();
        for change in record.changes.iter().rev() {
            let current = self
                .store
                .read(&change.target)
                .map_err(|error| EngineError::failed(&change.target, &error))?;
            if current == change.from {
                continue;
            }
            if current != change.to && !force {
                return Err(EngineError::ChangedExternally {
                    target: change.target.describe(),
                });
            }
            writes.push(change);
        }
        for change in writes {
            self.write(&change.target, &change.from)?;
        }
        record.status = RecordStatus::Restored;
        self.save(&record)?;
        tracing::info!(
            subject = record.subject,
            record = record.id,
            "change restored"
        );
        Ok(record.summary())
    }

    /// Every recorded change, newest first.
    pub fn history(&self) -> Result<Vec<ChangeRecord>, EngineError> {
        Ok(self.records()?.iter().map(Record::summary).collect())
    }

    fn records(&self) -> Result<Vec<Record>, EngineError> {
        let entries = match fs::read_dir(&self.directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(EngineError::io(&self.directory, error)),
        };
        let mut records = Vec::new();
        for entry in entries {
            let path = entry
                .map_err(|error| EngineError::io(&self.directory, error))?
                .path();
            if path
                .extension()
                .is_some_and(|extension| extension == "json")
            {
                records.push(self.load(&path)?);
            }
        }
        records.sort_by(|a, b| (b.timestamp_ms, &b.id).cmp(&(a.timestamp_ms, &a.id)));
        Ok(records)
    }

    /// Loads a record, refusing any setting this program would not change.
    fn load(&self, path: &Path) -> Result<Record, EngineError> {
        let content = fs::read(path).map_err(|error| EngineError::io(path, error))?;
        let invalid = |detail: &str| {
            EngineError::io(path, io::Error::new(io::ErrorKind::InvalidData, detail))
        };
        let record: Record =
            serde_json::from_slice(&content).map_err(|error| invalid(&error.to_string()))?;
        if record.version != RECORD_VERSION {
            return Err(invalid("unknown record version"));
        }
        if self.record_path(&record.id) != path {
            return Err(invalid("the identifier does not match the file name"));
        }
        let known = |target: &Target| {
            startup::is_startup_target(target)
                || definitions(self.platform)
                    .flat_map(Definition::desired)
                    .any(|(known, _)| known == *target)
        };
        if !record.changes.iter().all(|change| known(&change.target)) {
            return Err(invalid("unknown setting"));
        }
        Ok(record)
    }

    fn save(&self, record: &Record) -> Result<(), EngineError> {
        let path = self.record_path(&record.id);
        let content = serde_json::to_vec_pretty(record)
            .map_err(|error| EngineError::io(&path, error.into()))?;
        write_atomic(&path, &content).map_err(|error| EngineError::io(&path, error))
    }

    fn record_path(&self, id: &str) -> PathBuf {
        self.directory.join(format!("{id}.json"))
    }

    /// Prevents two processes from changing settings at once. The system
    /// releases the lock when the file is closed, even after a crash.
    fn lock(&self) -> Result<File, EngineError> {
        let path = self.directory.join("lock");
        let open = || {
            fs::create_dir_all(&self.directory)?;
            File::options()
                .create(true)
                .write(true)
                .truncate(false)
                .open(&path)
        };
        let file = open().map_err(|error| EngineError::io(&path, error))?;
        match file.try_lock() {
            Ok(()) => Ok(file),
            Err(TryLockError::WouldBlock) => Err(EngineError::Busy),
            Err(TryLockError::Error(error)) => Err(EngineError::io(&path, error)),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use super::*;

    /// Settings in memory, with failures on demand.
    #[derive(Clone, Default)]
    pub(crate) struct Memory(Arc<Mutex<State>>);

    #[derive(Default)]
    struct State {
        values: HashMap<Target, Value>,
        fail_write: Option<Target>,
        ignore_write: Option<Target>,
        unreadable: Option<Target>,
    }

    impl Memory {
        fn state(&self) -> std::sync::MutexGuard<'_, State> {
            self.0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        }

        pub(crate) fn get(&self, target: &Target) -> Value {
            self.state()
                .values
                .get(target)
                .cloned()
                .unwrap_or(Value::Absent)
        }

        pub(crate) fn put(&self, target: &Target, value: Value) {
            self.state().values.insert(target.clone(), value);
        }
    }

    impl Store for Memory {
        fn read(&self, target: &Target) -> io::Result<Value> {
            if self.state().unreadable.as_ref() == Some(target) {
                return Err(io::Error::other("unreadable"));
            }
            Ok(self.get(target))
        }

        fn write(&self, target: &Target, value: &Value) -> io::Result<()> {
            let state = self.state();
            if state.fail_write.as_ref() == Some(target) {
                return Err(io::Error::other("write failed"));
            }
            if state.ignore_write.as_ref() == Some(target) {
                return Ok(());
            }
            drop(state);
            self.put(target, value.clone());
            Ok(())
        }
    }

    const ID: &str = "game_mode_on";

    fn target(id: &str) -> Target {
        definitions(Platform::Windows)
            .find(|item| item.id == id)
            .expect("definition")
            .desired()
            .remove(0)
            .0
    }

    fn setup() -> (tempfile::TempDir, Memory, Changes) {
        let directory = tempfile::tempdir().expect("tempdir");
        let memory = Memory::default();
        let changes = Changes::new(
            Box::new(memory.clone()),
            Platform::Windows,
            directory.path().join("history"),
        );
        (directory, memory, changes)
    }

    #[test]
    fn inspection_reads_and_writes_nothing() {
        let (directory, _, changes) = setup();
        let list = changes.optimizations().expect("list");
        assert!(
            list.iter()
                .all(|item| item.state == OptimizationState::NotApplied)
        );
        assert_eq!(list[0].changes[0].from, None);
        assert_eq!(fs::read_dir(directory.path()).expect("list").count(), 0);
    }

    #[test]
    fn apply_and_restore_bring_back_the_exact_value() {
        for previous in [Value::Absent, Value::Integer(0), Value::Integer(7)] {
            let (_directory, memory, changes) = setup();
            memory.put(&target(ID), previous.clone());
            let record = changes.apply(ID, false).expect("apply").expect("record");
            assert_eq!(memory.get(&target(ID)), Value::Integer(1));
            assert_eq!(record.status, RecordStatus::Applied);
            // A second application changes nothing and adds no record.
            assert_eq!(changes.apply(ID, false).expect("again"), None);
            assert_eq!(changes.history().expect("history").len(), 1);

            let restored = changes.restore(&record.id, false).expect("restore");
            assert_eq!(restored.status, RecordStatus::Restored);
            assert_eq!(memory.get(&target(ID)), previous);
        }
    }

    #[test]
    fn a_value_that_was_already_right_is_not_claimed() {
        let (_directory, memory, changes) = setup();
        memory.put(&target(ID), Value::Integer(1));
        assert_eq!(changes.apply(ID, false).expect("apply"), None);
        assert!(changes.history().expect("history").is_empty());
    }

    #[test]
    fn later_modifications_are_respected() {
        let (_directory, memory, changes) = setup();
        memory.put(&target(ID), Value::Integer(0));
        let record = changes.apply(ID, false).expect("apply").expect("record");
        memory.put(&target(ID), Value::Integer(5));
        assert!(matches!(
            changes.restore(&record.id, false),
            Err(EngineError::ChangedExternally { .. })
        ));
        assert_eq!(memory.get(&target(ID)), Value::Integer(5));
        changes.restore(&record.id, true).expect("forced");
        assert_eq!(memory.get(&target(ID)), Value::Integer(0));
    }

    #[test]
    fn failed_and_ignored_writes_are_reported_and_undone() {
        for ignore in [false, true] {
            let (_directory, memory, changes) = setup();
            if ignore {
                memory.state().ignore_write = Some(target(ID));
            } else {
                memory.state().fail_write = Some(target(ID));
            }
            assert!(matches!(
                changes.apply(ID, false),
                Err(EngineError::ChangeFailed { .. })
            ));
            assert_eq!(memory.get(&target(ID)), Value::Absent);
            let history = changes.history().expect("history");
            assert_eq!(history[0].status, RecordStatus::Restored);
        }
    }

    #[test]
    fn a_failure_halfway_undoes_the_first_part() {
        let (_directory, memory, changes) = setup();
        let (first, second) = (target(ID), target("transparency_off"));
        memory.put(&first, Value::Integer(9));
        memory.state().fail_write = Some(second.clone());
        let desired = [
            (first.clone(), Value::Integer(1)),
            (second, Value::Integer(0)),
        ];
        assert!(changes.change("test", &desired, false).is_err());
        assert_eq!(memory.get(&first), Value::Integer(9));
    }

    #[test]
    fn an_interrupted_change_can_be_restored() {
        let (_directory, memory, changes) = setup();
        memory.put(&target(ID), Value::Integer(0));
        let record = changes.apply(ID, false).expect("apply").expect("record");
        // Same content on disk as if the power went out after the write.
        let mut stored = changes.records().expect("records").remove(0);
        stored.status = RecordStatus::Pending;
        changes.save(&stored).expect("save");
        changes.restore(&record.id, false).expect("restore");
        assert_eq!(memory.get(&target(ID)), Value::Integer(0));
    }

    #[test]
    fn two_optimizations_cannot_own_the_same_setting() {
        let (_directory, _, changes) = setup();
        changes.apply("power_saver", false).expect("first");
        assert!(matches!(
            changes.apply("high_performance_power", false),
            Err(EngineError::Conflict { .. })
        ));
    }

    #[test]
    fn unreadable_settings_are_unsupported() {
        let (_directory, memory, changes) = setup();
        memory.state().unreadable = Some(target(ID));
        let list = changes.optimizations().expect("list");
        let item = list.iter().find(|item| item.id == ID).expect("item");
        assert_eq!(item.state, OptimizationState::Unsupported);
        assert!(matches!(
            changes.apply(ID, false),
            Err(EngineError::NotSupported { .. })
        ));
    }

    #[test]
    fn unknown_identifiers_and_edited_records_are_refused() {
        let (_directory, _, changes) = setup();
        assert!(matches!(
            changes.apply("nothing", false),
            Err(EngineError::UnknownItem(_))
        ));
        changes.apply(ID, false).expect("apply");
        let mut record = changes.records().expect("records").remove(0);
        record.changes[0].target = Target::Registry {
            key: "Software".to_owned(),
            name: "Other".to_owned(),
        };
        changes.save(&record).expect("save");
        assert!(changes.history().is_err());
    }

    #[test]
    fn only_one_change_at_a_time() {
        let (_directory, _, changes) = setup();
        let _lock = changes.lock().expect("lock");
        assert!(matches!(changes.apply(ID, false), Err(EngineError::Busy)));
    }
}
