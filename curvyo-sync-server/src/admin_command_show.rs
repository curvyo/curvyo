//! What the `admin` command prints for the server's answers (UX notes 14.7 and 15.11) and the exit
//! code of each.

use std::collections::BTreeMap;
use std::io::Write;

use curvyo_account_core::SettingKey;

use crate::admin_text::{approximate, rooms_table, settings_lines, settings_now};
use crate::admin_text_accounts::{
    Change, accounts_table, allowed_text, delete_dry_run, deleted_text, disabled_text,
    enabled_text, identities_text, quota_text,
};
use crate::admin_wire::{ErrorWord, Reply};

/// What an answer is shown as.
pub(super) enum Shown {
    Rooms,
    Settings,
    /// A setting changed, and whether login was required before.
    SettingsSet(SettingKey, bool),
    Accounts,
    Identities,
    Deleted(String),
    /// An account command; what the operator typed for the account.
    Account(String),
    /// `delete-account` without `--confirm`.
    DryRun,
    AccountDeleted,
    /// `allow`; the reference.
    Allow(String),
}

/// Prints the reply; the exit code.
pub(super) fn show(
    shown: &Shown,
    reply: Reply,
    names: &BTreeMap<String, String>,
    out: &mut impl Write,
    err: &mut impl Write,
) -> i32 {
    let (text, code) = match reply {
        Reply::Error(word) => error_text(shown, word),
        reply => answer_text(shown, reply, names),
    };
    let _ = if code == 0 {
        writeln!(out, "{text}")
    } else {
        writeln!(err, "{text}")
    };
    code
}

/// The text and exit code of an answer that is not an error word.
fn answer_text(shown: &Shown, reply: Reply, names: &BTreeMap<String, String>) -> (String, i32) {
    match (shown, reply) {
        (Shown::Rooms, Reply::Rooms(rooms)) => (rooms_table(&rooms, names), 0),
        (
            Shown::Settings,
            Reply::Settings {
                settings,
                effective,
                ..
            },
        ) => (settings_lines(&settings, effective, now_seconds()), 0),
        (
            Shown::SettingsSet(key, was_required),
            Reply::Settings {
                settings,
                unreachable,
                rooms,
                ..
            },
        ) => {
            let change = Change {
                unreachable: unreachable.unwrap_or_default(),
                rooms,
                was_required: *was_required,
                now: now_seconds(),
            };
            (settings_now(*key, &settings, &change), 0)
        }
        (Shown::Accounts, Reply::Accounts(rows)) => (accounts_table(&rows), 0),
        (
            Shown::Identities,
            Reply::Identities {
                login,
                started,
                rows,
            },
        ) => (identities_text(login, started, &rows, now_seconds()), 0),
        (Shown::Deleted(id), Reply::Deleted { bytes }) => (
            format!(
                "Deleted room {id} ({}). Its devices are told when they connect.",
                approximate(bytes)
            ),
            0,
        ),
        (
            Shown::Account(_),
            Reply::Disabled {
                changed,
                account,
                name,
                rooms,
            },
        ) => (disabled_text(changed, &account, &name, &rooms), 0),
        (
            Shown::Account(_),
            Reply::Enabled {
                changed,
                account,
                name,
            },
        ) => (enabled_text(changed, &account, &name), 0),
        (Shown::Account(_), Reply::Quota { name, quota, .. }) => (quota_text(&name, quota), 0),
        (
            Shown::DryRun,
            Reply::AccountRooms {
                account,
                name,
                rooms,
                backups,
            },
        ) => (delete_dry_run(&account, &name, &rooms, &backups), 2),
        (
            Shown::AccountDeleted,
            Reply::AccountDeleted {
                account,
                name,
                rooms,
                bytes,
                backups,
                failed,
            },
        ) => (
            deleted_text(&account, &name, (rooms, bytes, backups, failed)),
            i32::from(failed > 0),
        ),
        (Shown::Allow(reference), Reply::Allowed { name, provider, .. }) => {
            (allowed_text(reference, &name, &provider), 0)
        }
        _ => (not_understood(), 1),
    }
}

/// The text and exit code of an error word, by what was asked.
fn error_text(shown: &Shown, word: ErrorWord) -> (String, i32) {
    match (shown, word) {
        (Shown::SettingsSet(SettingKey::Login, _), ErrorWord::NoProvider) => (
            "Login stays off: configure an OpenID provider first.".to_owned(),
            1,
        ),
        (Shown::SettingsSet(SettingKey::Login, _), ErrorWord::NoHttps) => (
            "Login stays off: sign-in needs an https public_url.".to_owned(),
            1,
        ),
        (Shown::SettingsSet(SettingKey::GraceEnd, _), ErrorWord::NotRequired) => (
            "Login is not required; set grace_days instead.".to_owned(),
            1,
        ),
        (Shown::SettingsSet(SettingKey::GraceEnd, _), ErrorWord::DayInThePast) => {
            ("The date must be today or later.".to_owned(), 1)
        }
        (Shown::SettingsSet(SettingKey::GraceDays, _), ErrorWord::Invalid) => (
            "The grace period is at most 365 days. Nothing was changed.".to_owned(),
            2,
        ),
        (Shown::Deleted(id), ErrorWord::UnknownRoom) => {
            (format!("No room {id} on this server."), 1)
        }
        (Shown::Deleted(id), ErrorWord::Store) => (
            format!("The server cannot store, so room {id} was not deleted. Nothing was deleted."),
            1,
        ),
        (Shown::Account(arg), ErrorWord::UnknownAccount) => {
            (format!("No account {arg} on this cloud."), 1)
        }
        (Shown::DryRun | Shown::AccountDeleted, ErrorWord::UnknownAccount) => {
            ("No such account on this cloud.".to_owned(), 1)
        }
        (Shown::AccountDeleted, ErrorWord::Store) => (
            "The server cannot store, so nothing was deleted.".to_owned(),
            1,
        ),
        (Shown::Allow(reference), ErrorWord::UnknownRef) => (
            format!("No refused sign-in {reference} in the last 24 hours."),
            1,
        ),
        (Shown::Allow(reference), ErrorWord::Filtered) => (
            format!(
                "{reference} was refused by the provider's e-mail domain or group filter; Allow \
                 does not override a filter."
            ),
            1,
        ),
        (Shown::Allow(reference), ErrorWord::DisabledAccount) => (
            format!("{reference} was refused for a disabled account: run admin enable."),
            1,
        ),
        (Shown::Allow(_), ErrorWord::Full) => (
            "The cloud holds 10,000 accounts, the most it keeps; delete one first.".to_owned(),
            1,
        ),
        (Shown::Account(_), ErrorWord::Invalid) => (
            "A quota is at least 1 MB. Nothing was changed.".to_owned(),
            2,
        ),
        (Shown::SettingsSet(..), ErrorWord::Invalid) => (
            "A quota is at least 1 MB and the room quota cannot be off. Nothing was changed."
                .to_owned(),
            2,
        ),
        (_, ErrorWord::Store) => (
            "The server cannot store, so nothing was changed.".to_owned(),
            1,
        ),
        _ => (not_understood(), 1),
    }
}

pub(super) fn not_understood() -> String {
    "The server did not understand the request. Is it the same version as this command?".to_owned()
}

/// The command's clock, in Unix seconds.
pub(super) fn now_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
