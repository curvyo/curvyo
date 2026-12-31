//! `curvyoctl settings` (ADR fv64 decision 10): read, write, export, import and compare the
//! controller's settings through the connector, with the messages and rules of the panel.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use curvyo_connector_core::{
    ErrorCode, Message, SettingKey, SettingLock, SettingWrite, SettingsTable, WriteOutcome,
    WriteReason, WriteValue, diff, entry_of, read_text, write_rows, write_text,
};

use crate::connect::{self, Owner, refusal};
use crate::context::Context;
use crate::error::CtlError;
use crate::help::usage_of;
use crate::settings_calibrate::{self, CalibrateArgs};
use crate::settings_file;

/// What `settings` does (ADR fv64 decision 10).
#[derive(Debug, Clone, PartialEq)]
pub enum SettingsVerb {
    /// `get [<key>...]`: the `$$` shape, restricted to the keys.
    Get(Vec<SettingKey>),
    /// `set <key>=<value>...`.
    Set(Vec<(SettingKey, WriteValue)>),
    /// `export -f <file>`.
    Export(PathBuf),
    /// `import -f <file>`.
    Import(PathBuf),
    /// `diff -f <file>`.
    Diff(PathBuf),
    /// `lock <key>...` or `lock --all` (ADR xw54).
    Lock(LockTarget),
    /// `unlock <key>...` or `unlock --all`.
    Unlock(LockTarget),
    /// `calibrate <axis> --commanded <mm> --measured <mm> [--again <mm>] [--write]` (S11-C11).
    Calibrate(CalibrateArgs),
    /// `locks`.
    Locks,
}

/// What `lock` and `unlock` name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LockTarget {
    /// These keys.
    Keys(Vec<SettingKey>),
    /// Every key the connector knows (`lock`) or every lock (`unlock`).
    All,
}

/// The answer to `message`; an `Error` answer is turned into its words, a connector's own
/// sentence for a state it refuses in.
fn ask(owner: &mut Owner, message: &Message) -> Result<Message, CtlError> {
    let who = owner.entry.name.clone();
    match connect::request(&mut owner.connection, message, &who)? {
        Message::Error {
            code:
                ErrorCode::WrongState
                | ErrorCode::NotRead
                | ErrorCode::NotAvailable
                | ErrorCode::UnlockLocalOnly
                | ErrorCode::LockedAtConnector,
            message,
        } => Err(CtlError::refused(format!("{who}: {message}"))),
        Message::Error { code, .. } => Err(refusal(code, &who, &owner.connection.greeting.version)),
        answer => Ok(answer),
    }
}

/// The table the controller prints now.
pub(crate) fn read(owner: &mut Owner) -> Result<SettingsTable, CtlError> {
    let read = settings_file::read_full(owner)?;
    table_of(owner, read)
}

fn table_of(owner: &Owner, read: settings_file::Read) -> Result<SettingsTable, CtlError> {
    if !read.table.is_empty() {
        return Ok(read.table);
    }
    match read.cause {
        Some(cause) => Err(CtlError::refused(format!("{}: {cause}", owner.entry.name))),
        None => Err(CtlError::refused(format!(
            "connector too old (version {})",
            owner.connection.greeting.version
        ))),
    }
}

fn read_file(file: &Path) -> Result<SettingsTable, CtlError> {
    let text = std::fs::read_to_string(file)
        .map_err(|e| CtlError::refused(format!("cannot read {}: {e}", file.display())))?;
    Ok(read_text(&text).table)
}

/// The words of one row's result.
pub(crate) fn outcome_words(outcome: &WriteOutcome) -> String {
    match outcome {
        WriteOutcome::Written => "written".to_owned(),
        WriteOutcome::Unchanged => "unchanged".to_owned(),
        WriteOutcome::Refused { text } => format!("refused, {text}"),
        WriteOutcome::Changed => "not sent, the controller's value changed".to_owned(),
        WriteOutcome::NotSent => "not sent".to_owned(),
        WriteOutcome::Locked => "not sent, locked at the connector".to_owned(),
    }
}

/// Sends `rows`, prints a result per key; exit 1 unless every row is written or unchanged.
pub(crate) fn send(
    owner: &mut Owner,
    rows: Vec<SettingWrite>,
    skipped: &[SettingKey],
    reason: Option<WriteReason>,
    file_base: Option<curvyo_connector_core::ini::FileHash>,
) -> Result<(String, Option<CtlError>), CtlError> {
    let mut text = String::new();
    for key in skipped {
        let _ = writeln!(text, "{key}: not sent, the file's value is no number");
    }
    if rows.is_empty() {
        return Ok((text, skipped_refusal(skipped)));
    }
    let Message::SettingsWritten { results, .. } = ask(
        owner,
        &Message::WriteSettings {
            rows,
            reason,
            file_base,
        },
    )?
    else {
        return Err(CtlError::refused("unexpected answer"));
    };
    for r in &results {
        let _ = writeln!(text, "{}: {}", r.key, outcome_words(&r.outcome));
    }
    let failed = results.iter().any(|r| !r.outcome.is_done());
    let refusal = if failed {
        Some(CtlError::refused("not every setting was written"))
    } else {
        skipped_refusal(skipped)
    };
    Ok((text, refusal))
}

fn skipped_refusal(skipped: &[SettingKey]) -> Option<CtlError> {
    (!skipped.is_empty()).then(|| CtlError::refused("not every setting was written"))
}

/// One line per lock, `$110  X max rate  Marc  2026-12-13T14:05:00Z`, then "n of m locked".
fn locks_text(locks: &[SettingLock], known: u32) -> String {
    let mut text = String::new();
    for lock in locks {
        let name = entry_of(&lock.key).map_or("", |e| e.name);
        let by = lock.by.as_deref().unwrap_or("connector.toml");
        let at = lock.at.as_deref().unwrap_or("");
        let _ = writeln!(text, "{}  {name}  {by}  {at}", lock.key);
    }
    // The count is of `$` settings, "n of m" with m the table; point locks are listed above it.
    let n = locks.iter().filter(|l| !l.key.is_point()).count();
    if known == 0 {
        let _ = writeln!(text, "{n} locked");
    } else {
        let _ = writeln!(text, "{n} of {known} locked");
    }
    text
}

/// The locks now held. A connector that has not read its table since it started does not know
/// "m": one best-effort read tells it, and a refusal of that read (a job runs) is not an error.
fn locks_listing(owner: &mut Owner) -> Result<(String, Option<CtlError>), CtlError> {
    let mut answer = ask(owner, &Message::GetSettingsLocks)?;
    if matches!(answer, Message::SettingsLocks { known: 0, .. }) && read(owner).is_ok() {
        answer = ask(owner, &Message::GetSettingsLocks)?;
    }
    match answer {
        Message::SettingsLocks { locks, known } => Ok((locks_text(&locks, known), None)),
        other => Err(CtlError::refused(format!("unexpected answer: {other:?}"))),
    }
}

/// `settings <verb>`.
///
/// # Errors
/// The failure or the connector's refusal in words.
pub fn settings(
    ctx: &mut Context,
    connector: Option<&str>,
    machine: Option<&str>,
    verb: &SettingsVerb,
    yes: bool,
) -> Result<(String, Option<CtlError>), CtlError> {
    let mut owner = connect::machine_owner(ctx, connector, machine)?;
    match verb {
        SettingsVerb::Get(keys) => {
            let table = read(&mut owner)?;
            let mut shown = SettingsTable::default();
            for key in keys {
                let text = table.get(key).ok_or_else(|| {
                    CtlError::refused(format!("{} does not list {key}", owner.entry.name))
                })?;
                shown.insert(key.clone(), text.clone());
            }
            let out = if keys.is_empty() { &table } else { &shown };
            Ok((write_text(out, None), None))
        }
        SettingsVerb::Set(pairs) if pairs.iter().any(|(k, _)| k.kind().source().is_file()) => {
            settings_file::set(&mut owner, pairs, yes)
        }
        SettingsVerb::Set(pairs) => {
            let rows = pairs
                .iter()
                .map(|(key, value): &(SettingKey, WriteValue)| SettingWrite {
                    key: key.clone(),
                    value: value.clone(),
                    base: None,
                })
                .collect();
            send(&mut owner, rows, &[], None, None)
        }
        SettingsVerb::Export(file) => {
            let first = settings_file::read_full(&mut owner)?;
            if first.source.is_file() {
                return settings_file::export(&owner, &first, file);
            }
            let table = table_of(&owner, first)?;
            std::fs::write(file, write_text(&table, None))
                .map_err(|e| CtlError::refused(format!("cannot write {}: {e}", file.display())))?;
            Ok((String::new(), None))
        }
        SettingsVerb::Import(file) => {
            let first = settings_file::read_full(&mut owner)?;
            if first.source.is_file() {
                return settings_file::import(&mut owner, &first, file, yes);
            }
            let wanted = read_file(file)?;
            let table = table_of(&owner, first)?;
            let out = write_rows(&table, &wanted);
            send(&mut owner, out.rows, &out.skipped, None, None)
        }
        SettingsVerb::Lock(target) => {
            let (keys, all) = match target {
                LockTarget::Keys(keys) => (keys.clone(), false),
                LockTarget::All => {
                    // The connector locks the keys of the table it read last: read it now.
                    read(&mut owner)?;
                    (Vec::new(), true)
                }
            };
            ask(&mut owner, &Message::LockSettings { keys, all })?;
            locks_listing(&mut owner)
        }
        SettingsVerb::Unlock(target) => {
            let (keys, all) = match target {
                LockTarget::Keys(keys) => (keys.clone(), false),
                LockTarget::All => (Vec::new(), true),
            };
            ask(&mut owner, &Message::UnlockSettings { keys, all })?;
            locks_listing(&mut owner)
        }
        SettingsVerb::Locks => locks_listing(&mut owner),
        SettingsVerb::Calibrate(args) => settings_calibrate::run(&mut owner, args),
        SettingsVerb::Diff(file) => {
            let first = settings_file::read_full(&mut owner)?;
            if first.source.is_file() {
                return settings_file::import(&mut owner, &first, file, false);
            }
            let wanted = read_file(file)?;
            let table = table_of(&owner, first)?;
            let mut text = String::new();
            for change in diff(&table, &wanted) {
                let from = change
                    .from
                    .as_ref()
                    .map_or("(not listed)".to_owned(), ToString::to_string);
                let _ = writeln!(text, "{}: {from} -> {}", change.key, change.to);
            }
            Ok((text, None))
        }
    }
}

/// The options of `settings calibrate`, as the command line gave them.
#[derive(Debug, Default, Clone, Copy)]
pub struct CalibrateOptions<'a> {
    /// `--commanded <mm>`.
    pub commanded: Option<&'a str>,
    /// `--measured <mm>`.
    pub measured: Option<&'a str>,
    /// `--again <mm>`.
    pub again: Option<&'a str>,
    /// `--write`.
    pub write: bool,
}

impl CalibrateOptions<'_> {
    fn parse(&self, rest: &[String]) -> Result<CalibrateArgs, String> {
        let axis = match rest {
            [one] => match one.to_ascii_uppercase().as_str() {
                "X" => 'X',
                "Y" => 'Y',
                "Z" => 'Z',
                other => return Err(format!("{other} is not an axis (X, Y or Z)")),
            },
            [] => return Err("settings calibrate needs an axis: X, Y or Z".to_owned()),
            [_, extra, ..] => return Err(format!("unexpected argument {extra}")),
        };
        let length = |name: &str, text: Option<&str>| -> Result<f64, String> {
            let text = text.ok_or_else(|| format!("settings calibrate needs {name} <mm>"))?;
            text.parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| format!("{text} is not a number"))
        };
        Ok(CalibrateArgs {
            axis,
            commanded: length("--commanded", self.commanded)?,
            measured: length("--measured", self.measured)?,
            again: self.again.map(|t| length("--again", Some(t))).transpose()?,
            write: self.write,
        })
    }
}

impl SettingsVerb {
    /// The sub-verb and its arguments of a `settings` command line: `positionals` after the
    /// command word and the `-f` option's value.
    ///
    /// # Errors
    /// A usage error (exit 2) naming the fault.
    pub fn parse(
        positionals: &[String],
        file_option: Option<&str>,
        all: bool,
        calibrate: &CalibrateOptions<'_>,
    ) -> Result<Self, CtlError> {
        let usage = |text: String| CtlError::Usage {
            text,
            usage: usage_of("settings"),
        };
        let (verb, rest) = positionals.split_first().ok_or_else(|| {
            usage("settings needs get, set, export, import, diff, lock, unlock or locks".to_owned())
        })?;
        let key = |text: &str| {
            text.parse::<SettingKey>()
                .map_err(|_| usage(format!("{text} is not a setting number")))
        };
        let file = || {
            file_option
                .map(PathBuf::from)
                .ok_or_else(|| usage(format!("settings {verb} needs -f <file>")))
        };
        let no_arguments = || match rest.first() {
            Some(extra) => Err(usage(format!("unexpected argument {extra}"))),
            None => Ok(()),
        };
        match verb.as_str() {
            "get" => Ok(Self::Get(
                rest.iter().map(|k| key(k)).collect::<Result<_, _>>()?,
            )),
            "set" => {
                if rest.is_empty() {
                    return Err(usage("settings set needs <key>=<value>".to_owned()));
                }
                let pair = |text: &String| {
                    let (k, v) = text
                        .split_once('=')
                        .ok_or_else(|| usage(format!("{text} is not <key>=<value>")))?;
                    let value = WriteValue::new(v.trim())
                        .map_err(|_| usage(format!("{v:?} is not a number")))?;
                    Ok((key(k)?, value))
                };
                Ok(Self::Set(
                    rest.iter().map(pair).collect::<Result<_, CtlError>>()?,
                ))
            }
            "export" => no_arguments().and_then(|()| file()).map(Self::Export),
            "import" => no_arguments().and_then(|()| file()).map(Self::Import),
            "diff" => no_arguments().and_then(|()| file()).map(Self::Diff),
            "lock" | "unlock" => {
                let target = match (all, rest.is_empty()) {
                    (true, true) => LockTarget::All,
                    (true, false) => {
                        return Err(usage(format!(
                            "settings {verb} takes keys or --all, not both"
                        )));
                    }
                    (false, true) => {
                        return Err(usage(format!("settings {verb} needs <key>... or --all")));
                    }
                    (false, false) => {
                        LockTarget::Keys(rest.iter().map(|k| key(k)).collect::<Result<_, _>>()?)
                    }
                };
                Ok(if verb == "lock" {
                    Self::Lock(target)
                } else {
                    Self::Unlock(target)
                })
            }
            "locks" => no_arguments().map(|()| Self::Locks),
            "calibrate" => calibrate.parse(rest).map(Self::Calibrate).map_err(usage),
            other => Err(usage(format!("unknown settings command {other}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::args::{Command, parse};

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    fn text(line: &str) -> String {
        parse(&words(line)).unwrap_err().to_string()
    }

    #[test]
    fn s1_settings_verbs_and_their_usage_errors() {
        let key = |n| SettingKey::of(n);
        let value = |v| WriteValue::new(v).unwrap();
        assert_eq!(
            parse(&words("settings get $110 32")).unwrap(),
            Command::Settings {
                connector: None,
                verb: SettingsVerb::Get(vec![key(110), key(32)]),
                yes: false
            }
        );
        assert_eq!(
            parse(&words("settings --connector shop set $110=700 $111=-1.5")).unwrap(),
            Command::Settings {
                connector: Some("shop".into()),
                verb: SettingsVerb::Set(vec![(key(110), value("700")), (key(111), value("-1.5"))]),
                yes: false
            }
        );
        assert_eq!(
            parse(&words("settings diff -f a.txt")).unwrap(),
            Command::Settings {
                connector: None,
                verb: SettingsVerb::Diff("a.txt".into()),
                yes: false
            }
        );
        assert_eq!(
            text("settings"),
            "settings needs get, set, export, import, diff, lock, unlock or locks"
        );
        assert_eq!(text("settings export"), "settings export needs -f <file>");
        assert_eq!(text("settings set 110"), "110 is not <key>=<value>");
        assert_eq!(text("settings get x"), "x is not a setting number");
        assert_eq!(text("settings frob"), "unknown settings command frob");
        assert_eq!(text("settings import a -f b"), "unexpected argument a");
    }
}
