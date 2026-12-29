use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A translation key plus the values its placeholders need.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LocalizedText {
    /// Key present in every file under `locales/`.
    pub key: String,
    /// Values for the `{name}` placeholders of the translation.
    pub params: BTreeMap<String, String>,
}

impl LocalizedText {
    /// Creates a text without parameters.
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            params: BTreeMap::new(),
        }
    }

    /// Adds one placeholder value.
    #[must_use]
    pub fn with(mut self, name: impl Into<String>, value: impl ToString) -> Self {
        self.params.insert(name.into(), value.to_string());
        self
    }
}
