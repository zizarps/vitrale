use std::collections::HashSet;
use std::io;
use std::path::Path;

use optimizer_engine::Changes;
use optimizer_engine::storage::write_atomic;
use optimizer_shared::{ChangeRecord, GameProfile};
use serde::{Deserialize, Serialize};

use crate::CoreError;

const GAMES_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct GamesFile {
    version: u32,
    games: Vec<GameProfile>,
}

pub(crate) fn load(path: &Path) -> Result<Vec<GameProfile>, CoreError> {
    let content = match std::fs::read(path) {
        Ok(content) => content,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(CoreError::io(path)(error)),
    };
    let file: GamesFile =
        serde_json::from_slice(&content).map_err(|error| CoreError::ConfigInvalid {
            path: path.to_owned(),
            detail: error.to_string(),
        })?;
    if file.version == GAMES_VERSION {
        Ok(file.games)
    } else {
        Err(CoreError::ConfigTooNew {
            path: path.to_owned(),
            found: file.version.into(),
            supported: GAMES_VERSION.into(),
        })
    }
}

pub(crate) fn save(path: &Path, games: Vec<GameProfile>) -> Result<(), CoreError> {
    let content = serde_json::to_vec_pretty(&GamesFile {
        version: GAMES_VERSION,
        games,
    })
    .map_err(|error| CoreError::io(path)(error.into()))?;
    write_atomic(path, &content).map_err(CoreError::io(path))
}

/// Process names are compared as each system does.
pub(crate) fn same_process(a: &str, b: &str) -> bool {
    if cfg!(windows) {
        a.eq_ignore_ascii_case(b)
    } else {
        a == b
    }
}

/// What happened while watching games.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum GameEvent {
    /// A game started and its optimizations were applied.
    Started {
        /// Process name.
        process: String,
        /// Changes made. Values that already were right are not listed.
        applied: Vec<ChangeRecord>,
    },
    /// The game ended and the previous values are back.
    Ended {
        /// Process name.
        process: String,
        /// Changes undone.
        restored: Vec<ChangeRecord>,
    },
    /// An optimization could not be applied or restored.
    Failed {
        /// Optimization or record.
        item: String,
        /// Cause, untranslated.
        detail: String,
    },
}

/// Applies the optimizations of a game while it runs.
///
/// One game at a time: a second one waits until the first ends.
pub(crate) struct GameWatcher<'a> {
    changes: &'a Changes,
    games: Vec<GameProfile>,
    active: Option<String>,
}

impl<'a> GameWatcher<'a> {
    pub(crate) const fn new(changes: &'a Changes, games: Vec<GameProfile>) -> Self {
        Self {
            changes,
            games,
            active: None,
        }
    }

    /// Undoes temporary changes, including those left by an interrupted run.
    pub(crate) fn restore(&self, events: &mut Vec<GameEvent>) -> Vec<ChangeRecord> {
        let history = match self.changes.history() {
            Ok(history) => history,
            Err(error) => {
                events.push(GameEvent::Failed {
                    item: "history".to_owned(),
                    detail: error.to_string(),
                });
                return Vec::new();
            }
        };
        let mut restored = Vec::new();
        for record in history {
            if record.temporary && record.status.is_active() {
                match self.changes.restore(&record.id, false) {
                    Ok(record) => restored.push(record),
                    Err(error) => events.push(GameEvent::Failed {
                        item: record.subject,
                        detail: error.to_string(),
                    }),
                }
            }
        }
        restored
    }

    /// Reacts to the processes running now.
    pub(crate) fn update(&mut self, running: &HashSet<String>) -> Vec<GameEvent> {
        let is_running = |name: &str| running.iter().any(|process| same_process(process, name));
        let mut events = Vec::new();
        if let Some(active) = &self.active {
            if is_running(active) {
                return events;
            }
            let process = active.clone();
            let restored = self.restore(&mut events);
            events.push(GameEvent::Ended { process, restored });
            self.active = None;
        }
        if let Some(game) = self.games.iter().find(|game| is_running(&game.process)) {
            let mut applied = Vec::new();
            for id in &game.optimizations {
                match self.changes.apply(id, true) {
                    Ok(record) => applied.extend(record),
                    Err(error) => events.push(GameEvent::Failed {
                        item: id.clone(),
                        detail: error.to_string(),
                    }),
                }
            }
            events.push(GameEvent::Started {
                process: game.process.clone(),
                applied,
            });
            self.active = Some(game.process.clone());
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use optimizer_engine::catalog::Platform;
    use optimizer_engine::{Store, Target, Value};
    use optimizer_shared::RecordStatus;

    use super::*;

    #[derive(Clone, Default)]
    struct Memory(Arc<Mutex<HashMap<Target, Value>>>);

    impl Store for Memory {
        fn read(&self, target: &Target) -> io::Result<Value> {
            let values = self.0.lock().expect("lock");
            Ok(values.get(target).cloned().unwrap_or(Value::Absent))
        }

        fn write(&self, target: &Target, value: &Value) -> io::Result<()> {
            let mut values = self.0.lock().expect("lock");
            values.insert(target.clone(), value.clone());
            Ok(())
        }
    }

    fn running(names: &[&str]) -> HashSet<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    fn setup(directory: &Path) -> (Memory, Changes) {
        let memory = Memory::default();
        let store = Box::new(memory.clone());
        (
            memory,
            Changes::new(store, Platform::Windows, directory.into()),
        )
    }

    fn game() -> Vec<GameProfile> {
        vec![GameProfile {
            process: "game.exe".to_owned(),
            optimizations: vec!["game_mode_on".to_owned(), "game_recording_off".to_owned()],
        }]
    }

    #[test]
    fn values_return_when_the_game_ends() {
        let directory = tempfile::tempdir().expect("tempdir");
        let (memory, changes) = setup(directory.path());
        // This one was applied by the user and must outlive the session.
        changes.apply("game_mode_on", false).expect("apply");
        let mut watcher = GameWatcher::new(&changes, game());
        assert!(watcher.update(&running(&["other.exe"])).is_empty());

        let events = watcher.update(&running(&["game.exe"]));
        let [GameEvent::Started { applied, .. }] = events.as_slice() else {
            panic!("{events:?}");
        };
        assert_eq!(applied.len(), 1);
        assert_eq!(applied[0].subject, "game_recording_off");
        assert!(watcher.update(&running(&["game.exe"])).is_empty());

        let events = watcher.update(&running(&[]));
        assert!(matches!(&events[..], [GameEvent::Ended { restored, .. }] if restored.len() == 1));
        let values = memory.0.lock().expect("lock");
        let numbers: Vec<_> = values.values().collect();
        assert!(numbers.contains(&&Value::Integer(1)));
        assert!(numbers.contains(&&Value::Absent));
    }

    #[test]
    fn an_interrupted_session_is_restored_later() {
        let directory = tempfile::tempdir().expect("tempdir");
        let (_, changes) = setup(directory.path());
        GameWatcher::new(&changes, game()).update(&running(&["game.exe"]));

        let mut events = Vec::new();
        let restored = GameWatcher::new(&changes, game()).restore(&mut events);
        assert_eq!(restored.len(), 2);
        assert!(events.is_empty());
        assert!(
            changes
                .history()
                .expect("history")
                .iter()
                .all(|record| record.status == RecordStatus::Restored)
        );
    }

    #[test]
    fn games_are_stored() {
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("games.json");
        assert!(load(&path).expect("missing").is_empty());
        save(&path, game()).expect("save");
        assert_eq!(load(&path).expect("load"), game());
        std::fs::write(&path, "{").expect("write");
        assert!(load(&path).is_err());
    }
}
