use std::io;

use serde::{Deserialize, Serialize};

/// A setting this program knows how to read and write.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Target {
    /// Value of the current user in the Windows registry.
    Registry {
        /// Key below `HKEY_CURRENT_USER`.
        key: String,
        /// Value name.
        name: String,
    },
    /// Active Windows power plan, or profile of power-profiles-daemon.
    PowerPlan,
    /// GNOME setting.
    GSettings {
        /// Schema.
        schema: String,
        /// Key.
        key: String,
    },
    /// File in the autostart directory of a Linux user.
    Autostart {
        /// File name, without directories.
        file: String,
    },
}

impl Target {
    /// Technical name, shown to the user as is.
    pub fn describe(&self) -> String {
        match self {
            Self::Registry { key, name } => format!(r"HKCU\{key}\{name}"),
            Self::PowerPlan => "power plan".to_owned(),
            Self::GSettings { schema, key } => format!("{schema} {key}"),
            Self::Autostart { file } => format!("autostart/{file}"),
        }
    }
}

/// Content of a [`Target`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum Value {
    /// The value does not exist.
    Absent,
    /// 32-bit number.
    Integer(u32),
    /// Text.
    Text(String),
    /// Raw bytes.
    Binary(Vec<u8>),
}

impl Value {
    /// Readable form. `None` means that the value does not exist.
    pub fn describe(&self) -> Option<String> {
        match self {
            Self::Absent => None,
            Self::Integer(number) => Some(number.to_string()),
            Self::Text(text) => Some(text.clone()),
            Self::Binary(bytes) => Some(
                bytes
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<Vec<_>>()
                    .join(" "),
            ),
        }
    }
}

/// Access to the settings of the system. Tests replace it.
pub trait Store: Send + Sync {
    /// Reads a setting. An error means that it cannot be managed here.
    fn read(&self, target: &Target) -> io::Result<Value>;
    /// Writes a setting. [`Value::Absent`] deletes it.
    fn write(&self, target: &Target, value: &Value) -> io::Result<()>;
    /// Whether the system would accept the value.
    fn accepts(&self, _target: &Target, _value: &Value) -> bool {
        true
    }
}

pub(crate) fn unsupported() -> io::Error {
    io::Error::from(io::ErrorKind::Unsupported)
}
