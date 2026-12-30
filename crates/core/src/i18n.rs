use std::collections::BTreeMap;

use optimizer_shared::LocalizedText;

use crate::CoreError;

/// Supported interface languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locale {
    /// English, also the fallback.
    English,
    /// Spanish.
    Spanish,
    /// Brazilian Portuguese.
    BrazilianPortuguese,
}

impl Locale {
    /// Every locale.
    pub const ALL: [Self; 3] = [Self::English, Self::Spanish, Self::BrazilianPortuguese];

    /// Picks the closest locale for a tag such as `es-CL` or `pt_BR.UTF-8`.
    pub fn from_tag(tag: &str) -> Self {
        let language = tag.split(['-', '_', '.']).next().unwrap_or_default();
        match language.to_ascii_lowercase().as_str() {
            "es" => Self::Spanish,
            "pt" => Self::BrazilianPortuguese,
            _ => Self::English,
        }
    }

    const fn source(self) -> &'static str {
        match self {
            Self::English => include_str!("../../../locales/en.json"),
            Self::Spanish => include_str!("../../../locales/es.json"),
            Self::BrazilianPortuguese => include_str!("../../../locales/pt-BR.json"),
        }
    }
}

/// Translations of one locale.
#[derive(Debug, Clone)]
pub struct Catalog(BTreeMap<String, String>);

impl Catalog {
    /// Loads the translations built into the binary.
    pub fn load(locale: Locale) -> Result<Self, CoreError> {
        serde_json::from_str(locale.source())
            .map(Self)
            .map_err(|error| CoreError::ConfigInvalid {
                path: format!("locales/{locale:?}").into(),
                detail: error.to_string(),
            })
    }

    /// Every text by key, for interfaces that translate on their own.
    pub fn into_entries(self) -> BTreeMap<String, String> {
        self.0
    }

    /// Translates a key without parameters. An unknown key is returned as is.
    pub fn text<'a>(&'a self, key: &'a str) -> &'a str {
        self.0.get(key).map_or(key, String::as_str)
    }

    /// Translates a text and fills its placeholders in a single pass, so
    /// braces inside a value are never interpreted.
    pub fn format(&self, text: &LocalizedText) -> String {
        let mut output = String::new();
        let mut rest = self.text(&text.key);
        while let Some((before, after)) = rest.split_once('{') {
            output.push_str(before);
            match after.split_once('}') {
                Some((name, tail)) if text.params.contains_key(name) => {
                    output.push_str(&text.params[name]);
                    rest = tail;
                }
                _ => {
                    output.push('{');
                    rest = after;
                }
            }
        }
        output.push_str(rest);
        output
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use optimizer_engine::catalog::{DEFINITIONS, Platform, profiles};
    use optimizer_engine::cleanup::KINDS;
    use optimizer_shared::{
        CapabilityId, ErrorCode, OptimizationState, RecordStatus, Severity, UnavailableReason,
    };

    use super::*;

    fn placeholders(text: &str) -> BTreeSet<&str> {
        text.split('{')
            .skip(1)
            .filter_map(|part| part.split_once('}').map(|(name, _)| name))
            .collect()
    }

    #[test]
    fn every_locale_has_the_same_keys_and_placeholders() {
        let english = Catalog::load(Locale::English).expect("english").0;
        for locale in Locale::ALL {
            let other = Catalog::load(locale).expect("locale").0;
            assert_eq!(
                english.keys().collect::<Vec<_>>(),
                other.keys().collect::<Vec<_>>(),
                "{locale:?}"
            );
            for (key, text) in &english {
                assert_eq!(
                    placeholders(text),
                    placeholders(&other[key]),
                    "{locale:?} {key}"
                );
                assert!(!other[key].trim().is_empty(), "{locale:?} {key}");
            }
        }
    }

    #[test]
    fn contract_keys_are_translated() {
        let english = Catalog::load(Locale::English).expect("english").0;
        let keys = UnavailableReason::ALL
            .map(UnavailableReason::key)
            .into_iter()
            .chain(ErrorCode::ALL.map(ErrorCode::key))
            .chain(CapabilityId::ALL.map(CapabilityId::key));
        for key in keys {
            assert!(english.contains_key(key), "{key}");
        }
        for item in DEFINITIONS {
            for field in ["name", "description"] {
                let key = format!("optimization.{}.{field}", item.id);
                assert!(english.contains_key(&key), "{key}");
            }
            for key in [item.category.key(), item.risk.key()] {
                assert!(english.contains_key(key), "{key}");
            }
        }
        for (kind, ..) in KINDS {
            for field in ["name", "description"] {
                let key = format!("cleanup.{kind}.{field}");
                assert!(english.contains_key(&key), "{key}");
            }
        }
        for profile in profiles(Platform::CURRENT) {
            assert!(english.contains_key(&format!("profile.{}", profile.id)));
        }
        for key in [
            OptimizationState::NotApplied.key(),
            OptimizationState::Applied.key(),
            OptimizationState::Unsupported.key(),
            Severity::Info.key(),
            Severity::Warning.key(),
            Severity::Critical.key(),
        ]
        .into_iter()
        .chain(RecordStatus::ALL.map(RecordStatus::key))
        {
            assert!(english.contains_key(key), "{key}");
        }
    }

    #[test]
    fn locale_tags() {
        assert_eq!(Locale::from_tag("es-CL"), Locale::Spanish);
        assert_eq!(Locale::from_tag("pt_BR.UTF-8"), Locale::BrazilianPortuguese);
        assert_eq!(Locale::from_tag("C"), Locale::English);
        assert_eq!(Locale::from_tag("est"), Locale::English);
    }

    #[test]
    fn values_are_inserted_literally() {
        let catalog = Catalog(BTreeMap::from([(
            "k".to_owned(),
            "{a} and {b} {missing} {".to_owned(),
        )]));
        let text = LocalizedText::new("k").with("a", "{b}").with("b", "2");
        assert_eq!(catalog.format(&text), "{b} and 2 {missing} {");
    }
}
