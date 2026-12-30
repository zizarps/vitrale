use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use optimizer_shared::StartupEntry;

use crate::startup::is_file_name;
use crate::storage::write_atomic;
use crate::store::{Store, Target, Value, unsupported};

/// Runs one of the fixed tools below and returns its output.
type Run = fn(&str, &[&str]) -> io::Result<String>;

pub(crate) struct LinuxStore {
    run: Run,
    autostart: Option<PathBuf>,
}

fn absolute(variable: &str) -> Option<PathBuf> {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

/// Directory of the XDG specification, or its default below the home.
pub(crate) fn user_directory(variable: &str, default: &str) -> Option<PathBuf> {
    absolute(variable).or_else(|| absolute("HOME").map(|home| home.join(default)))
}

impl LinuxStore {
    #[cfg_attr(windows, allow(dead_code, reason = "tests build their own store"))]
    pub(crate) fn new() -> Self {
        Self {
            run: run_tool,
            autostart: user_directory("XDG_CONFIG_HOME", ".config")
                .map(|directory| directory.join("autostart")),
        }
    }

    fn autostart_path(&self, file: &str) -> io::Result<PathBuf> {
        let directory = self.autostart.as_ref().ok_or_else(unsupported)?;
        if is_file_name(file) {
            Ok(directory.join(file))
        } else {
            Err(io::Error::from(io::ErrorKind::InvalidInput))
        }
    }
}

#[cfg_attr(windows, allow(dead_code, reason = "tests replace it"))]
fn run_tool(program: &str, arguments: &[&str]) -> io::Result<String> {
    let output = Command::new(program)
        .args(arguments)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    } else {
        Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ))
    }
}

impl Store for LinuxStore {
    fn read(&self, target: &Target) -> io::Result<Value> {
        match target {
            Target::PowerPlan => (self.run)("powerprofilesctl", &["get"]).map(Value::Text),
            Target::GSettings { schema, key } => {
                (self.run)("gsettings", &["get", schema, key]).map(Value::Text)
            }
            Target::Autostart { file } => match fs::read_to_string(self.autostart_path(file)?) {
                Ok(content) => Ok(Value::Text(content)),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Value::Absent),
                Err(error) => Err(error),
            },
            Target::Registry { .. } => Err(unsupported()),
        }
    }

    fn write(&self, target: &Target, value: &Value) -> io::Result<()> {
        match (target, value) {
            (Target::PowerPlan, Value::Text(profile)) => {
                (self.run)("powerprofilesctl", &["set", profile]).map(drop)
            }
            (Target::GSettings { schema, key }, Value::Text(value)) => {
                (self.run)("gsettings", &["set", schema, key, value]).map(drop)
            }
            (Target::Autostart { file }, Value::Text(content)) => {
                write_atomic(&self.autostart_path(file)?, content.as_bytes())
            }
            (Target::Autostart { file }, Value::Absent) => {
                fs::remove_file(self.autostart_path(file)?)
            }
            _ => Err(unsupported()),
        }
    }

    fn accepts(&self, target: &Target, value: &Value) -> bool {
        match (target, value) {
            // Lines look like `* performance:` or `  power-saver:`.
            (Target::PowerPlan, Value::Text(profile)) => (self.run)("powerprofilesctl", &["list"])
                .is_ok_and(|list| {
                    list.lines().any(|line| {
                        line.trim_start_matches(['*', ' ']).strip_suffix(':')
                            == Some(profile.as_str())
                    })
                }),
            _ => true,
        }
    }
}

#[cfg(target_os = "linux")]
pub(crate) fn is_elevated() -> bool {
    use std::os::unix::fs::MetadataExt;
    fs::metadata("/proc/self").is_ok_and(|metadata| metadata.uid() == 0)
}

/// Value of a key in the `[Desktop Entry]` group.
fn desktop_value<'a>(content: &'a str, key: &str) -> Option<&'a str> {
    let mut inside = false;
    for line in content.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            inside = line == "[Desktop Entry]";
        } else if inside
            && let Some((name, value)) = line.split_once('=')
            && name.trim_end() == key
        {
            return Some(value.trim_start());
        }
    }
    None
}

fn desktop_enabled(content: &str) -> bool {
    desktop_value(content, "Hidden") != Some("true")
        && desktop_value(content, "X-GNOME-Autostart-enabled") != Some("false")
}

/// Same file with the entry enabled or disabled, leaving the rest as it was.
fn with_enabled(content: &str, enabled: bool) -> String {
    let mut output = String::new();
    let mut inside = false;
    for line in content.lines() {
        if line.trim().starts_with('[') {
            inside = line.trim() == "[Desktop Entry]";
            output.push_str(line);
            output.push('\n');
            if inside {
                output.push_str(if enabled {
                    "Hidden=false\n"
                } else {
                    "Hidden=true\n"
                });
            }
            continue;
        }
        let name = line.split('=').next().unwrap_or_default().trim();
        if inside && (name == "Hidden" || (enabled && name == "X-GNOME-Autostart-enabled")) {
            continue;
        }
        output.push_str(line);
        output.push('\n');
    }
    output
}

/// Files of the user hide the system ones with the same name.
fn autostart_files(user: Option<PathBuf>, system: PathBuf) -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = Vec::new();
    for directory in user.into_iter().chain([system]) {
        let Ok(entries) = fs::read_dir(directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if is_file_name(&name)
                && !files.iter().any(|(known, _)| *known == name)
                && let Ok(content) = fs::read_to_string(entry.path())
            {
                files.push((name, content));
            }
        }
    }
    files.sort();
    files
}

#[cfg(target_os = "linux")]
fn current_files() -> Vec<(String, String)> {
    autostart_files(
        user_directory("XDG_CONFIG_HOME", ".config").map(|directory| directory.join("autostart")),
        PathBuf::from("/etc/xdg/autostart"),
    )
}

#[cfg(target_os = "linux")]
pub(crate) fn startup_entries() -> Vec<StartupEntry> {
    entries(current_files())
}

fn entries(files: Vec<(String, String)>) -> Vec<StartupEntry> {
    files
        .into_iter()
        .map(|(file, content)| StartupEntry {
            name: desktop_value(&content, "Name").unwrap_or(&file).to_owned(),
            command: desktop_value(&content, "Exec")
                .unwrap_or_default()
                .to_owned(),
            enabled: desktop_enabled(&content),
            can_change: true,
            id: file,
        })
        .collect()
}

/// Setting and value that enable or disable an entry. A system entry is
/// disabled with a copy in the directory of the user.
#[cfg(target_os = "linux")]
pub(crate) fn startup_change(id: &str, enabled: bool) -> Option<(Target, Value)> {
    change_in(&current_files(), id, enabled)
}

fn change_in(files: &[(String, String)], id: &str, enabled: bool) -> Option<(Target, Value)> {
    let (file, content) = files.iter().find(|(file, _)| file == id)?;
    Some((
        Target::Autostart { file: file.clone() },
        Value::Text(with_enabled(content, enabled)),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENTRY: &str = "[Desktop Entry]\nName=App\nExec=app --tray\n\n[Desktop Action x]\nName=Other\nHidden=true\n";

    fn fake(program: &str, arguments: &[&str]) -> io::Result<String> {
        match (program, arguments) {
            ("powerprofilesctl", ["get"]) => Ok("balanced".to_owned()),
            ("powerprofilesctl", ["list"]) => Ok(
                "* balanced:\n    CpuDriver:\tintel_pstate\n\n  power-saver:\n    CpuDriver:\tx"
                    .to_owned(),
            ),
            _ => Err(io::Error::other("no such schema")),
        }
    }

    fn store(directory: &std::path::Path) -> LinuxStore {
        LinuxStore {
            run: fake,
            autostart: Some(directory.join("autostart")),
        }
    }

    #[test]
    fn only_listed_power_profiles_are_accepted() {
        let store = store(std::path::Path::new("/nowhere"));
        let accepts = |name: &str| store.accepts(&Target::PowerPlan, &Value::Text(name.to_owned()));
        assert!(accepts("balanced") && accepts("power-saver"));
        assert!(!accepts("performance") && !accepts("CpuDriver"));
        assert_eq!(
            store.read(&Target::PowerPlan).expect("profile"),
            Value::Text("balanced".to_owned())
        );
    }

    #[test]
    fn desktop_entries_are_edited_in_their_own_group() {
        assert!(desktop_enabled(ENTRY));
        let disabled = with_enabled(ENTRY, false);
        assert!(!desktop_enabled(&disabled));
        assert!(disabled.contains("Exec=app --tray"));
        assert!(disabled.contains("[Desktop Action x]\nName=Other\nHidden=true"));
        assert!(desktop_enabled(&with_enabled(&disabled, true)));
        let gnome = "[Desktop Entry]\nX-GNOME-Autostart-enabled=false\n";
        assert!(!desktop_enabled(gnome));
        assert!(desktop_enabled(&with_enabled(gnome, true)));
    }

    #[test]
    fn user_files_hide_system_files() {
        let root = tempfile::tempdir().expect("tempdir");
        let (user, system) = (root.path().join("autostart"), root.path().join("system"));
        fs::create_dir_all(&system).expect("directory");
        fs::write(system.join("app.desktop"), ENTRY).expect("write");

        let files = autostart_files(Some(user.clone()), system.clone());
        let (target, value) = change_in(&files, "app.desktop", false).expect("change");
        let store = store(root.path());
        assert_eq!(store.read(&target).expect("read"), Value::Absent);
        store.write(&target, &value).expect("write");
        let list = entries(autostart_files(Some(user), system));
        assert_eq!(list.len(), 1);
        assert!(!list[0].enabled);
        assert_eq!(list[0].name, "App");
        store.write(&target, &Value::Absent).expect("delete");
        assert_eq!(store.read(&target).expect("read"), Value::Absent);
    }

    #[test]
    fn autostart_files_cannot_leave_their_directory() {
        let store = store(std::path::Path::new("/nowhere"));
        for file in ["../x.desktop", "a/b.desktop", "x.sh", ".."] {
            let target = Target::Autostart {
                file: file.to_owned(),
            };
            assert!(store.read(&target).is_err(), "{file}");
        }
    }
}
