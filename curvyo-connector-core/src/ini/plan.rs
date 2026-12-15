//! What a write does to each of its rows, judged once for the panel's diff, `curvyoctl` and the
//! connector: a row is written only for a key the catalogue maps as a number, whose value in the
//! file is a plain number, and that differs within the catalogue's tolerance.

use super::IniDoc;
use crate::settings_catalogue::out_of_range;
use crate::settings_catalogue_ini::ini_entry_of;
use crate::settings_table::{SettingWrite, same};

/// The words for a key that is not a number Curvyo knows (the one refusal of every such key).
pub const NOT_NUMERIC: &str = "Not a numeric setting Curvyo knows; change it in the file.";

/// What happens to one row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowFate {
    /// Not written, in words.
    Refused(String),
    /// The file already holds this value (within the tolerance); nothing changes.
    Unchanged,
    /// Spliced into the file.
    Open,
}

/// The fate of `row` in the file `doc` was parsed from.
#[must_use]
pub fn fate(doc: &IniDoc, row: &SettingWrite) -> RowFate {
    if ini_entry_of(&row.key).is_none() {
        return RowFate::Refused(NOT_NUMERIC.to_owned());
    }
    if let Some(why) = out_of_range(&row.key, &row.value) {
        return RowFate::Refused(why);
    }
    let Some(entry) = doc.entries().iter().find(|e| e.key == row.key) else {
        // Not in the file (it may sit in an included file): `apply` says so.
        return RowFate::Open;
    };
    if entry.hold.is_some() {
        // Twice or over several lines: `apply` refuses it in words, for the whole write.
        return RowFate::Open;
    }
    let Some(current) = crate::settings_table::SettingText::new(&entry.value)
        .ok()
        .filter(|t| t.number().is_some())
    else {
        return RowFate::Refused(NOT_NUMERIC.to_owned());
    };
    if same(&current, &row.value.as_text()) {
        return RowFate::Unchanged;
    }
    RowFate::Open
}

/// The rows of a write sorted by fate.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plan {
    /// The keys not written, with the words.
    pub refused: Vec<(crate::settings_table::SettingKey, String)>,
    /// The rows that change the file.
    pub open: Vec<SettingWrite>,
}

/// Sorts `rows` by their fate in `text`; the rows already held are in neither list.
#[must_use]
pub fn plan(text: &str, rows: &[SettingWrite]) -> Plan {
    let doc = IniDoc::parse(text);
    let mut out = Plan::default();
    for row in rows {
        match fate(&doc, row) {
            RowFate::Refused(why) => out.refused.push((row.key.clone(), why)),
            RowFate::Unchanged => {}
            RowFate::Open => out.open.push(row.clone()),
        }
    }
    out
}
