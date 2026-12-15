//! `curvyoctl settings` on a file source (ADR rgmg decision 8, ADR xc9v): the rows are keys of
//! the file (`ini:SECTION.NAME`, `smoothie:KEY`, `duet:M92.X`), `export` writes the file's text
//! itself, and a write is shown first, as a unified diff of the file or, for Smoothieware (which
//! is written per key), as `key: old -> new` lines; it goes out only with `--yes`. `import` and
//! `diff` take a file of the same syntax (**Proposal**: the ADRs name no import format) and
//! change only the keys both files have.

use std::fmt::Write as _;
use std::path::Path;

use curvyo_connector_core::ini::SettingsFile;
use curvyo_connector_core::{
    ErrorCode, Message, SettingKey, SettingWrite, SettingsSource, SettingsTable, WriteValue,
    file_entry_of, plan_for, review_for, rows_for, write_rows,
};

use crate::connect::{self, Owner, refusal};
use crate::error::CtlError;

/// What a `ReadSettings` answered.
pub(crate) struct Read {
    pub(crate) table: SettingsTable,
    pub(crate) file: Option<SettingsFile>,
    pub(crate) source: SettingsSource,
    pub(crate) cause: Option<String>,
}

/// Asks for the settings and keeps the whole answer.
pub(crate) fn read_full(owner: &mut Owner) -> Result<Read, CtlError> {
    let who = owner.entry.name.clone();
    match connect::request(&mut owner.connection, &Message::ReadSettings, &who)? {
        Message::SettingsRead {
            table,
            file,
            source,
            cause,
            ..
        } => Ok(Read {
            table,
            file,
            source,
            cause,
        }),
        Message::Error {
            code:
                ErrorCode::WrongState
                | ErrorCode::NotRead
                | ErrorCode::NotAvailable
                | ErrorCode::NotForController,
            message,
        } => Err(CtlError::refused(format!("{who}: {message}"))),
        Message::Error { code, .. } => Err(refusal(code, &who, &owner.connection.greeting.version)),
        other => Err(CtlError::refused(format!("unexpected answer: {other:?}"))),
    }
}

impl Read {
    /// The file, or the cause there is none, in words.
    fn file(&self, who: &str) -> Result<&SettingsFile, CtlError> {
        self.file.as_ref().ok_or_else(|| {
            CtlError::refused(format!(
                "{who}: {}",
                self.cause.as_deref().unwrap_or("no settings file")
            ))
        })
    }
}

/// `export`: the INI text itself.
pub(crate) fn export(
    owner: &Owner,
    read: &Read,
    target: &Path,
) -> Result<(String, Option<CtlError>), CtlError> {
    let file = read.file(&owner.entry.name)?;
    std::fs::write(target, &file.text)
        .map_err(|e| CtlError::refused(format!("cannot write {}: {e}", target.display())))?;
    Ok((String::new(), None))
}

/// The rows a text `wanted` (in the syntax of the machine's file) changes in the machine's
/// table: only the keys the catalogue maps as numbers; the rest is named as skipped.
fn rows_of(read: &Read, wanted: &str) -> (Vec<SettingWrite>, Vec<SettingKey>) {
    let wanted = rows_for(read.source, wanted);
    let mut out = write_rows(&read.table, &wanted);
    let (keep, skip): (Vec<_>, Vec<_>) = out
        .rows
        .drain(..)
        .partition(|row| file_entry_of(&row.key).is_some());
    out.skipped.extend(skip.into_iter().map(|row| row.key));
    (keep, out.skipped)
}

/// The text a change shows and, with `yes`, the write.
pub(crate) fn change(
    owner: &mut Owner,
    read: &Read,
    rows: &[SettingWrite],
    skipped: &[SettingKey],
    yes: bool,
) -> Result<(String, Option<CtlError>), CtlError> {
    let who = owner.entry.name.clone();
    let file = read.file(&who)?;
    let mut text = String::new();
    for key in skipped {
        let _ = writeln!(
            text,
            "{key}: not changed, Curvyo changes numbers it knows only"
        );
    }
    // One judgement for the diff and the connector: what is refused or already held is not shown.
    let judged = plan_for(read.source, &file.text, rows);
    let mut refused_any = false;
    for (key, why) in &judged.refused {
        refused_any = true;
        let _ = writeln!(text, "{key}: refused, {why}");
    }
    let rows = judged.open;
    let shown = review_for(read.source, &file.text, &rows, &file.path)
        .map_err(|e| CtlError::refused(format!("{who}: {e}")))?;
    if shown.is_empty() {
        text.push_str("Nothing changes.\n");
        let refusal = refused_any.then(|| CtlError::refused("not every setting was written"));
        return Ok((text, refusal));
    }
    text.push_str(&shown);
    if !yes {
        text.push_str("Not written. Add --yes to write it.\n");
        return Ok((text, None));
    }
    let who2 = who.clone();
    let answer = connect::request(
        &mut owner.connection,
        &Message::WriteSettings {
            rows,
            reason: None,
            file_base: Some(file.hash.clone()),
        },
        &who2,
    )?;
    match answer {
        Message::SettingsWritten { results, .. } => {
            let mut failed = !skipped.is_empty() || refused_any;
            for r in &results {
                failed |= !r.outcome.is_done();
                let _ = writeln!(
                    text,
                    "{}: {}",
                    r.key,
                    super::settings::outcome_words(&r.outcome)
                );
            }
            let refusal = failed.then(|| CtlError::refused("not every setting was written"));
            Ok((text, refusal))
        }
        Message::Error { message, .. } => Err(CtlError::refused(format!("{who}: {message}"))),
        other => Err(CtlError::refused(format!("unexpected answer: {other:?}"))),
    }
}

/// `set <key>=<value>...` on INI keys: the diff, and with `--yes` the write.
pub(crate) fn set(
    owner: &mut Owner,
    pairs: &[(SettingKey, WriteValue)],
    yes: bool,
) -> Result<(String, Option<CtlError>), CtlError> {
    let read = read_full(owner)?;
    let rows: Vec<SettingWrite> = pairs
        .iter()
        .map(|(key, value)| SettingWrite {
            key: key.clone(),
            value: value.clone(),
            base: None,
        })
        .collect();
    change(owner, &read, &rows, &[], yes)
}

/// `import -f <file>` (`yes`) and `diff -f <file>` (not) with an INI text.
pub(crate) fn import(
    owner: &mut Owner,
    read: &Read,
    source: &Path,
    yes: bool,
) -> Result<(String, Option<CtlError>), CtlError> {
    let wanted = std::fs::read_to_string(source)
        .map_err(|e| CtlError::refused(format!("cannot read {}: {e}", source.display())))?;
    let (rows, skipped) = rows_of(read, &wanted);
    change(owner, read, &rows, &skipped, yes)
}
