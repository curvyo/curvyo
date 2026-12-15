//! One entry to the byte-preserving models of the file sources (ADR rgmg, ADR xc9v): the panel,
//! `curvyoctl` and the connector call these with the source of the table, so the rows, the
//! decision per row, the splice and the review are one judgement whichever file it is.

use std::fmt::Write as _;

use crate::ini::{IniDoc, IniError, Plan, apply_doc, plan_doc, unified_diff};
use crate::settings_source::SettingsSource;
use crate::settings_table::{SettingKey, SettingText, SettingWrite, SettingsTable};
use crate::{duet_config_g, smoothie_config};

/// One changed key as the review of a per-key write shows it (S10b-C2).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct KeyChange {
    /// The key, `smoothie:alpha_steps_per_mm`.
    pub key: SettingKey,
    /// The value in the file now.
    pub from: String,
    /// The value the write puts.
    pub to: String,
}

/// The document of `text` in the syntax of `source`; GRBL has no file, its text parses as the
/// INI syntax would (no entry of it is ever a row).
#[must_use]
pub fn parse_for(source: SettingsSource, text: &str) -> IniDoc {
    match source {
        SettingsSource::SmoothieConfig => smoothie_config::parse(text),
        SettingsSource::DuetConfigG => duet_config_g::parse(text),
        SettingsSource::Grbl | SettingsSource::LinuxcncIni => IniDoc::parse(text),
    }
}

/// The rows of the file `text`.
#[must_use]
pub fn rows_for(source: SettingsSource, text: &str) -> SettingsTable {
    parse_for(source, text).rows()
}

/// Sorts `rows` by their fate in `text` (one decision per row).
#[must_use]
pub fn plan_for(source: SettingsSource, text: &str, rows: &[SettingWrite]) -> Plan {
    plan_doc(&parse_for(source, text), rows)
}

/// `text` with the rows' values spliced in; every other byte stays.
///
/// # Errors
/// [`IniError`] for a key the file does not hold once, on a plain line.
pub fn apply_for(
    source: SettingsSource,
    text: &str,
    rows: &[SettingWrite],
) -> Result<String, IniError> {
    apply_doc(&parse_for(source, text), text, rows)
}

/// What a write of `rows` changes, key by key, old to new: the review of a per-key write.
#[must_use]
pub fn key_changes(source: SettingsSource, text: &str, rows: &[SettingWrite]) -> Vec<KeyChange> {
    let now = rows_for(source, text);
    rows.iter()
        .map(|row| KeyChange {
            key: row.key.clone(),
            from: now
                .get(&row.key)
                .map(SettingText::as_str)
                .unwrap_or_default()
                .to_owned(),
            to: row.value.as_str().to_owned(),
        })
        .collect()
}

/// The review text of a write: the unified diff of the file, or for a per-key source the
/// lines `key: old -> new`.
///
/// # Errors
/// [`IniError`] as [`apply_for`].
pub fn review_for(
    source: SettingsSource,
    text: &str,
    rows: &[SettingWrite],
    path: &str,
) -> Result<String, IniError> {
    if source.is_whole_file() {
        let new = apply_for(source, text, rows)?;
        return Ok(unified_diff(text, &new, path));
    }
    // A per-key write still has to be possible in the text: the same refusals as a splice.
    apply_for(source, text, rows)?;
    let mut out = String::new();
    for change in key_changes(source, text, rows) {
        let _ = writeln!(out, "{}: {} -> {}", change.key, change.from, change.to);
    }
    Ok(out)
}
