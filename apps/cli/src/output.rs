use std::fmt::Write as _;
use std::io::{self, Write};

use optimizer_core::{Catalog, Locale};
use optimizer_shared::{CONTRACT_VERSION, ErrorReport, LocalizedText, Reading};
use serde::Serialize;

#[derive(Serialize)]
struct Envelope<'a, T> {
    contract_version: u32,
    data: &'a T,
}

#[derive(Serialize)]
struct ErrorEnvelope<'a> {
    contract_version: u32,
    error: &'a ErrorReport,
}

/// Destination of the command results.
pub(crate) struct Output {
    json: bool,
    catalog: Catalog,
}

impl Output {
    pub(crate) const fn new(json: bool, catalog: Catalog) -> Self {
        Self { json, catalog }
    }

    pub(crate) const fn is_json(&self) -> bool {
        self.json
    }

    /// Reports a failure that does not stop the command.
    pub(crate) fn warn(&self, report: &ErrorReport) -> io::Result<()> {
        write_error(report, Some(&self.catalog), self.json)
    }

    /// Prints one JSON line or the text built by `render`.
    pub(crate) fn show<T: Serialize>(
        &mut self,
        data: &T,
        render: impl FnOnce(&mut Text<'_>),
    ) -> io::Result<()> {
        let mut stdout = io::stdout().lock();
        if self.json {
            serde_json::to_writer(
                &mut stdout,
                &Envelope {
                    contract_version: CONTRACT_VERSION,
                    data,
                },
            )?;
            writeln!(stdout)?;
        } else {
            let mut text = Text {
                catalog: &self.catalog,
                buffer: String::new(),
            };
            render(&mut text);
            stdout.write_all(text.buffer.as_bytes())?;
        }
        stdout.flush()
    }
}

/// Prints a failure to standard error.
pub(crate) fn print_error(report: &ErrorReport, locale: Locale, json: bool) -> io::Result<()> {
    write_error(report, Catalog::load(locale).ok().as_ref(), json)
}

fn write_error(report: &ErrorReport, catalog: Option<&Catalog>, json: bool) -> io::Result<()> {
    let mut stderr = io::stderr().lock();
    if json {
        serde_json::to_writer(
            &mut stderr,
            &ErrorEnvelope {
                contract_version: CONTRACT_VERSION,
                error: report,
            },
        )?;
        writeln!(stderr)
    } else {
        let message = catalog.map_or_else(|| report.detail.clone(), |c| c.format(&report.message));
        writeln!(stderr, "{}\n{}", printable(&message), report.detail)
    }
}

/// Text under construction, with access to translations.
pub(crate) struct Text<'a> {
    catalog: &'a Catalog,
    buffer: String,
}

impl Text<'_> {
    pub(crate) fn tr(&self, key: &str) -> String {
        self.catalog.text(key).to_owned()
    }

    pub(crate) fn format(&self, text: &LocalizedText) -> String {
        self.catalog.format(text)
    }

    pub(crate) fn line(&mut self, line: &str) {
        self.buffer.push_str(&printable(line));
        self.buffer.push('\n');
    }

    /// Prints a translated label followed by a value.
    pub(crate) fn field(&mut self, label: &str, value: &str) {
        let label = self.tr(label);
        self.line(&format!("{label:<30} {value}"));
    }

    /// Formats a reading, or explains why it is missing.
    pub(crate) fn reading<T>(
        &self,
        reading: &Reading<T>,
        format: impl FnOnce(&T) -> String,
    ) -> String {
        match reading {
            Reading::Available { value } => format(value),
            Reading::Unavailable { reason } => format!("— ({})", self.catalog.text(reason.key())),
        }
    }
}

/// Replaces control characters: process and volume names are chosen by third
/// parties and could otherwise send escape sequences to the terminal.
fn printable(text: &str) -> String {
    text.chars()
        .map(|character| {
            if character.is_control() && character != '\n' {
                '\u{fffd}'
            } else {
                character
            }
        })
        .collect()
}

pub(crate) fn bytes(value: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut amount = value as f64;
    let mut unit = 0;
    while amount >= 1024.0 && unit < UNITS.len() - 1 {
        amount /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{value} B")
    } else {
        format!("{amount:.1} {}", UNITS[unit])
    }
}

pub(crate) fn duration(seconds: u64) -> String {
    let (days, hours, minutes) = (seconds / 86_400, seconds / 3_600 % 24, seconds / 60 % 60);
    let mut text = String::new();
    if days > 0 {
        let _ = write!(text, "{days} d ");
    }
    let _ = write!(text, "{hours} h {minutes} min");
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_units() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(1_023), "1023 B");
        assert_eq!(bytes(1_536), "1.5 KiB");
        assert_eq!(bytes(16 * 1024 * 1024 * 1024), "16.0 GiB");
        assert_eq!(bytes(u64::MAX), "16777216.0 TiB");
    }

    #[test]
    fn durations() {
        assert_eq!(duration(59), "0 h 0 min");
        assert_eq!(duration(93_780), "1 d 2 h 3 min");
    }

    #[test]
    fn escape_sequences_are_neutralised() {
        assert_eq!(printable("a\u{1b}[31mb"), "a\u{fffd}[31mb");
    }
}
