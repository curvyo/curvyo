//! What a write does to each of its rows, judged once for the panel's diff, `curvyoctl` and the
//! connector: a row is written only for a key the catalogue maps as a number, whose value in the
//! file is a plain number, and that differs within the catalogue's tolerance; a row that does not
//! differ is never checked further.

use super::IniDoc;
use crate::file_catalogue::file_entry_of;
use crate::settings_catalogue::out_of_range;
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
    if file_entry_of(&row.key).is_none() {
        return RowFate::Refused(NOT_NUMERIC.to_owned());
    }
    let entry = doc.entries().iter().find(|e| e.key == row.key);
    let held_already = entry
        .and_then(|e| crate::settings_table::SettingText::new(&e.value).ok())
        .is_some_and(|current| current.number().is_some() && same(&current, &row.value.as_text()));
    if held_already {
        // A row that changes nothing is never checked: a value outside the catalogue's range
        // that the file already holds, or a held line, does not fail a write that keeps it.
        return RowFate::Unchanged;
    }
    if let Some(why) = out_of_range(&row.key, &row.value) {
        return RowFate::Refused(why);
    }
    let Some(entry) = entry else {
        // Not in the file (it may sit in an included file): `apply` says so.
        return RowFate::Open;
    };
    if entry.hold.is_some() {
        // Twice or over several lines: `apply` refuses it in words, for the whole write.
        return RowFate::Open;
    }
    let numeric =
        crate::settings_table::SettingText::new(&entry.value).is_ok_and(|t| t.number().is_some());
    if !numeric {
        return RowFate::Refused(NOT_NUMERIC.to_owned());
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
    plan_doc(&IniDoc::parse(text), rows)
}

/// [`plan`] with the document already parsed, in whichever syntax.
#[must_use]
pub fn plan_doc(doc: &IniDoc, rows: &[SettingWrite]) -> Plan {
    let mut out = Plan::default();
    for row in rows {
        match fate(doc, row) {
            RowFate::Refused(why) => out.refused.push((row.key.clone(), why)),
            RowFate::Unchanged => {}
            RowFate::Open => out.open.push(row.clone()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file_model::plan_for;
    use crate::settings_source::SettingsSource;
    use crate::settings_table::{SettingKey, WriteValue};

    fn keep(key: SettingKey, value: &str) -> SettingWrite {
        SettingWrite {
            key,
            value: WriteValue::new(value).unwrap(),
            base: None,
        }
    }

    /// A value outside the catalogue's range that the file already holds: a write that keeps it
    /// is neither refused nor written, in every file syntax (a held line too).
    #[test]
    fn a_row_that_keeps_an_out_of_range_value_is_unchanged_not_refused() {
        let cases = [
            (
                SettingsSource::LinuxcncIni,
                "[AXIS_X]\nMAX_VELOCITY = 0\n",
                "ini:AXIS_X.MAX_VELOCITY",
            ),
            (
                SettingsSource::SmoothieConfig,
                "alpha_steps_per_mm 0\n",
                "smoothie:alpha_steps_per_mm",
            ),
            (SettingsSource::DuetConfigG, "M92 X0 Y80\n", "duet:M92.X"),
            (SettingsSource::DuetConfigG, "M92 X0*12\n", "duet:M92.X"),
        ];
        for (source, text, key) in cases {
            let row = keep(key.parse().unwrap(), "0.000");
            let plan = plan_for(source, text, std::slice::from_ref(&row));
            assert_eq!(plan, Plan::default(), "{source:?} {text:?}");
            // A change to another value outside the range is still refused.
            let row = keep(key.parse().unwrap(), "-1");
            assert_eq!(plan_for(source, text, &[row]).refused.len(), 1, "{text:?}");
        }
    }
}
