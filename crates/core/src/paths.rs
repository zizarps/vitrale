use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::CoreError;

/// File whose presence next to the executable selects portable mode.
pub const PORTABLE_MARKER: &str = "portable.marker";

const OVERRIDE_VARIABLE: &str = "OPTIMIZER_DATA_DIR";

/// How the application stores its data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallMode {
    /// Everything stays in `data`, next to the executable.
    Portable,
    /// Per-user directory of the operating system.
    Installed,
    /// Directory given by `OPTIMIZER_DATA_DIR`.
    Custom,
}

/// Locations used by the application. Creating this touches no files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DataPaths {
    /// Mode that selected the directory.
    pub mode: InstallMode,
    /// Root of all stored data.
    pub root: PathBuf,
}

impl DataPaths {
    /// Determines the location from the environment and the executable.
    pub fn detect() -> Result<Self, CoreError> {
        let executable =
            std::env::current_exe().map_err(|error| CoreError::DataDirectory(error.to_string()))?;
        Self::resolve(&executable, |name| std::env::var_os(name))
    }

    /// Uses an explicit directory.
    pub fn custom(root: impl Into<PathBuf>) -> Self {
        Self {
            mode: InstallMode::Custom,
            root: root.into(),
        }
    }

    fn resolve(
        executable: &Path,
        variable: impl Fn(&str) -> Option<OsString>,
    ) -> Result<Self, CoreError> {
        // The XDG specification tells applications to ignore relative paths;
        // here a relative override is an error, because the user asked for it.
        let absolute = |name: &str| {
            variable(name)
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
        };

        if let Some(value) = variable(OVERRIDE_VARIABLE).filter(|value| !value.is_empty()) {
            let root = PathBuf::from(value);
            if !root.is_absolute() {
                return Err(CoreError::DataDirectory(format!(
                    "{OVERRIDE_VARIABLE} must be an absolute path"
                )));
            }
            return Ok(Self::custom(root));
        }

        if let Some(directory) = executable.parent()
            && directory.join(PORTABLE_MARKER).is_file()
        {
            return Ok(Self {
                mode: InstallMode::Portable,
                root: directory.join("data"),
            });
        }

        let root = if cfg!(windows) {
            absolute("LOCALAPPDATA").map(|base| base.join("Optimizer"))
        } else {
            absolute("XDG_CONFIG_HOME")
                .or_else(|| absolute("HOME").map(|home| home.join(".config")))
                .map(|base| base.join("optimizer"))
        };
        root.map(|root| Self {
            mode: InstallMode::Installed,
            root,
        })
        .ok_or_else(|| CoreError::DataDirectory("the user has no home directory".to_owned()))
    }

    /// Configuration file. It may not exist.
    pub fn config_file(&self) -> PathBuf {
        self.root.join("config.toml")
    }

    /// Directory with the record of changes. It may not exist.
    pub fn history_directory(&self) -> PathBuf {
        self.root.join("history")
    }

    /// File with the games of the user. It may not exist.
    pub fn games_file(&self) -> PathBuf {
        self.root.join("games.json")
    }

    /// Directory for log files. It may not exist.
    pub fn log_directory(&self) -> PathBuf {
        self.root.join("logs")
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn marker_selects_portable_mode() {
        let directory = tempfile::tempdir().expect("tempdir");
        let executable = directory.path().join("optimizer.exe");
        fs::write(directory.path().join(PORTABLE_MARKER), "").expect("marker");
        let paths = DataPaths::resolve(&executable, |_| None).expect("paths");
        assert_eq!(paths.mode, InstallMode::Portable);
        assert_eq!(paths.root, directory.path().join("data"));
        assert!(!paths.root.exists(), "resolving must not create anything");
    }

    #[test]
    fn installed_mode_uses_the_user_directory() {
        let home = tempfile::tempdir().expect("tempdir");
        let base = home.path().as_os_str().to_owned();
        let paths = DataPaths::resolve(&home.path().join("bin").join("optimizer"), |name| {
            matches!(name, "LOCALAPPDATA" | "XDG_CONFIG_HOME").then(|| base.clone())
        })
        .expect("paths");
        assert_eq!(paths.mode, InstallMode::Installed);
        assert!(paths.root.starts_with(home.path()));
    }

    #[test]
    fn override_must_be_absolute() {
        let error = DataPaths::resolve(Path::new("optimizer"), |name| {
            (name == OVERRIDE_VARIABLE).then(|| "relative/dir".into())
        });
        assert!(matches!(error, Err(CoreError::DataDirectory(_))));
    }

    #[test]
    fn missing_home_is_an_error() {
        let error = DataPaths::resolve(Path::new("optimizer"), |_| None);
        assert!(matches!(error, Err(CoreError::DataDirectory(_))));
    }
}
