//! `LinuxCNC`'s INI file as a pure model (ADR rgmg decision 4): parsing keeps every byte of the
//! text, so a write splices the value text of the changed keys and nothing else.
//!
//! Syntax as the `LinuxCNC` documentation states it ("INI configuration", linuxcnc.org): a line
//! starting with `;` or `#` is a comment and so is a `#INCLUDE` line here (its target is
//! listed, never followed); `[SECTION]` opens a section; `NAME = value` takes everything from
//! the first non-blank character after `=` as the value, a `#` or `;` inside it is part of the
//! value, never a comment; a trailing backslash continues the value on the next line. Names are
//! read upper case. Proposals: a key that appears twice in a section (or in two blocks of one
//! section name) and a continued value are rows to read, never to write; a key outside a
//! section, without `=`, over 255 bytes or with other characters than letters, digits and `_`
//! in a name stays in the text and has no row.

mod apply;
mod diff;
mod file;
mod plan;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::ops::Range;

pub use apply::{IniError, apply, apply_doc};
pub use diff::unified_diff;
pub use file::{FileHash, MAX_INI_BYTES, SettingsFile};
pub use plan::{NOT_NUMERIC, Plan, RowFate, fate, plan, plan_doc};

use crate::settings_source::is_ini_word;
use crate::settings_table::{SettingKey, SettingText, SettingsTable};

/// Why a key's row is not to be written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    /// The key stands twice: which one `LinuxCNC` means is not for Curvyo to guess.
    Repeated,
    /// The value runs over several lines with a trailing backslash.
    Continued,
    /// The line carries a checksum (`*37`) that a changed value would break (a Duet `config.g`).
    Checksum,
    /// The line stands inside an `if`, `elif`, `else` or `while` block (a Duet `config.g`).
    Conditional,
}

/// One `NAME = value` line the model has a row for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IniEntry {
    /// The key, `ini:AXIS_X.MAX_VELOCITY`.
    pub key: SettingKey,
    /// The value text, without the blanks around it.
    pub value: String,
    /// Where the value text stands in the file's text.
    pub span: Range<usize>,
    /// Why it is not to be written, when it is not.
    pub hold: Option<Hold>,
}

/// A parsed INI text; the text itself stays the file's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IniDoc {
    entries: Vec<IniEntry>,
    includes: Vec<String>,
}

fn word(text: &str) -> Option<String> {
    let upper = text.trim().to_ascii_uppercase();
    is_ini_word(&upper).then_some(upper)
}

/// The lines of `text` as byte ranges without their line break (`\n`, or `\r\n`).
pub(crate) fn lines(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut start = 0;
    for piece in text.split_inclusive('\n') {
        let end = start + piece.len();
        let body = piece.strip_suffix('\n').unwrap_or(piece);
        let body = body.strip_suffix('\r').unwrap_or(body);
        out.push(start..start + body.len());
        start = end;
    }
    out
}

/// The `NAME = value` split of one line: the name and the value's byte range inside `line`.
fn split_entry(line: &str) -> Option<(String, Range<usize>)> {
    let (raw, _) = line.split_once('=')?;
    let eq = raw.len();
    let name = word(raw)?;
    let after = &line[eq + 1..];
    let lead = after.len() - after.trim_start().len();
    let from = eq + 1 + lead;
    let to = from + line[from..].trim_end().len();
    Some((name, from..to.max(from)))
}

impl IniDoc {
    /// A document of entries another syntax parsed (Smoothieware, Duet), their holds set.
    #[must_use]
    pub(crate) fn from_parts(entries: Vec<IniEntry>, includes: Vec<String>) -> Self {
        Self { entries, includes }
    }

    /// Marks every entry whose key stands twice [`Hold::Repeated`].
    pub(crate) fn hold_repeats(entries: &mut [IniEntry]) {
        let mut count: BTreeMap<SettingKey, usize> = BTreeMap::new();
        for entry in entries.iter() {
            *count.entry(entry.key.clone()).or_default() += 1;
        }
        for entry in entries.iter_mut() {
            if count.get(&entry.key).is_some_and(|n| *n > 1) {
                entry.hold = Some(Hold::Repeated);
            }
        }
    }

    /// Parses `text`; every text parses, a line the model does not understand is kept as it is.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        // A byte order mark is no part of the first line: skipped for parsing, never touched.
        let bom = if text.starts_with('\u{feff}') {
            '\u{feff}'.len_utf8()
        } else {
            0
        };
        let mut doc = Self::parse_body(&text[bom..]);
        for entry in &mut doc.entries {
            entry.span = entry.span.start + bom..entry.span.end + bom;
        }
        doc
    }

    fn parse_body(text: &str) -> Self {
        let mut entries = Vec::new();
        let mut includes = Vec::new();
        let mut section: Option<String> = None;
        let ranges = lines(text);
        let mut i = 0;
        while i < ranges.len() {
            let range = ranges[i].clone();
            let line = &text[range.clone()];
            i += 1;
            let body = line.trim_start();
            if let Some(rest) = body.strip_prefix("#INCLUDE") {
                includes.push(rest.trim().to_owned());
                continue;
            }
            if body.is_empty() || body.starts_with(['#', ';']) {
                continue;
            }
            if let Some(rest) = body.strip_prefix('[') {
                section = rest.split_once(']').and_then(|(name, _)| word(name));
                continue;
            }
            let Some((name, span)) = split_entry(line) else {
                continue;
            };
            let continued = line.ends_with('\\');
            if continued {
                while i < ranges.len() {
                    let more = text[ranges[i].clone()].ends_with('\\');
                    i += 1;
                    if !more {
                        break;
                    }
                }
            }
            let Some(section) = &section else { continue };
            let value = &line[span.clone()];
            if SettingText::new(value).is_err() {
                continue;
            }
            entries.push(IniEntry {
                key: SettingKey::of_ini(section, &name),
                value: value.to_owned(),
                span: range.start + span.start..range.start + span.end,
                hold: continued.then_some(Hold::Continued),
            });
        }
        let mut count: BTreeMap<&SettingKey, usize> = BTreeMap::new();
        for entry in &entries {
            *count.entry(&entry.key).or_default() += 1;
        }
        let repeated: Vec<SettingKey> = count
            .into_iter()
            .filter(|(_, n)| *n > 1)
            .map(|(k, _)| k.clone())
            .collect();
        for entry in &mut entries {
            if repeated.contains(&entry.key) {
                entry.hold = Some(Hold::Repeated);
            }
        }
        Self { entries, includes }
    }

    /// Every entry with a row, in the file's order.
    #[must_use]
    pub fn entries(&self) -> &[IniEntry] {
        &self.entries
    }

    /// The targets of the `#INCLUDE` lines, as written: keys in them are not in this table.
    #[must_use]
    pub fn includes(&self) -> &[String] {
        &self.includes
    }

    /// The rows: each key once (the first of a repeated key).
    #[must_use]
    pub fn rows(&self) -> SettingsTable {
        let mut table = SettingsTable::default();
        for entry in &self.entries {
            if table.get(&entry.key).is_none()
                && let Ok(text) = SettingText::new(&entry.value)
            {
                table.insert(entry.key.clone(), text);
            }
        }
        table
    }

    /// Why `key` is not to be written, when it is not.
    #[must_use]
    pub fn hold(&self, key: &SettingKey) -> Option<Hold> {
        self.entries.iter().find(|e| &e.key == key)?.hold
    }
}
