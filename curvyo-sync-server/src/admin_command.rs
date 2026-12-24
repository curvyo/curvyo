//! `curvyo-sync-server admin ...`: the operator's command line over the admin socket (UX notes
//! 7.6). It prints ids, sizes, counts and times, never a name or a content, and exits 0, 1 (the
//! server said no or is not there) or 2 (the command line is wrong).

use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use curvyo_account_core::{
    AccountId, Bytes, Login, QUOTA_MIN, Reference, SettingKey, SettingValue,
};

use crate::admin_socket::ADMIN_SOCKET;
use crate::admin_wire::{AccountRow, Reply, Request};
use crate::admin_wire_pages::REPLY_MAX;
use crate::config::{Config, USAGE as SERVER_USAGE};
use crate::store::{room_from_hex, room_hex};

#[path = "admin_command_pages.rs"]
mod pages;
#[path = "admin_command_show.rs"]
mod shown;
#[path = "admin_command_parse.rs"]
mod values;
use shown::{Shown, not_understood, show};
use values::{quota_of, settings_set};

/// The usage text of the `admin` command.
pub const ADMIN_USAGE: &str = "usage: curvyo-sync-server admin rooms\n       \
     curvyo-sync-server admin delete-room <room id> --confirm <room id>\n       \
     curvyo-sync-server admin settings\n       \
     curvyo-sync-server admin settings set <room_quota|total_quota> <size|off>\n       \
     curvyo-sync-server admin settings set login <off|optional|required>\n       \
     curvyo-sync-server admin settings set grace_days <days>\n       \
     curvyo-sync-server admin settings set grace_end <YYYY-MM-DD>\n       \
     curvyo-sync-server admin settings set create_on_first_login <on|off>\n       \
     curvyo-sync-server admin accounts\n       \
     curvyo-sync-server admin disable <account>\n       \
     curvyo-sync-server admin enable <account>\n       \
     curvyo-sync-server admin quota <account> <size|none>\n       \
     curvyo-sync-server admin delete-account <account> [--confirm <account id>]\n       \
     curvyo-sync-server admin allow <reference>\n       \
     curvyo-sync-server admin identities\n       \
     curvyo-sync-server admin backup <empty directory>\n\
     a size is a whole number with kB, MB, GB or TB (for example 5GB), or bytes; an account is its \
     id or the first 8 or more hex digits of it; \
     add --data <directory> (or --config <file>) when the server's data directory is not the default";

/// How long the command waits for the server's answer.
const ANSWER_WAIT: Duration = Duration::from_secs(60);

/// What the command line asks for.
#[derive(Debug, PartialEq, Eq)]
enum Command {
    Rooms,
    DeleteRoom {
        id: String,
        confirm: String,
    },
    Settings,
    SettingsSet {
        key: SettingKey,
        value: SettingValue,
    },
    Accounts,
    Identities,
    Disable(String),
    Enable(String),
    Quota {
        account: String,
        quota: Option<Bytes>,
    },
    /// Without `--confirm` only the dry run.
    DeleteAccount {
        account: String,
        confirm: Option<String>,
    },
    Allow(String),
    /// A copy of the data directory into an empty directory (criterion 101).
    Backup(String),
}

/// The words of the command line apart from the flags `--data`, `--config` and `--confirm`.
struct Parsed {
    command: Command,
    /// `--data` and `--config` with their values, for the server's own configuration reader.
    config: Vec<String>,
}

fn parse(args: &[String]) -> Result<Parsed, String> {
    let (mut words, mut config, mut confirm) = (Vec::new(), Vec::new(), None);
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            flag @ ("--data" | "--config" | "--confirm") => {
                let value = rest
                    .next()
                    .ok_or_else(|| format!("{flag} needs a value"))?
                    .clone();
                if flag == "--confirm" {
                    confirm = Some(value);
                } else {
                    config.extend([flag.to_owned(), value]);
                }
            }
            other if other.starts_with("--") => return Err(format!("unknown flag {other}")),
            other => words.push(other.to_owned()),
        }
    }
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let command = match (words.as_slice(), confirm) {
        (["rooms"], None) => Command::Rooms,
        (["settings"], None) => Command::Settings,
        (["accounts"], None) => Command::Accounts,
        (["identities"], None) => Command::Identities,
        (["disable", account], None) => Command::Disable((*account).to_owned()),
        (["enable", account], None) => Command::Enable((*account).to_owned()),
        (["quota", account, size], None) => Command::Quota {
            account: (*account).to_owned(),
            quota: quota_of(size)?,
        },
        (["delete-account", account], confirm) => Command::DeleteAccount {
            account: (*account).to_owned(),
            confirm,
        },
        (["allow", reference], None) => Command::Allow((*reference).to_owned()),
        (["backup", directory], None) => Command::Backup((*directory).to_owned()),
        (["delete-room", id], Some(confirm)) => Command::DeleteRoom {
            id: (*id).to_owned(),
            confirm,
        },
        (["delete-room", _], None) => {
            return Err("delete-room needs --confirm <room id>".to_owned());
        }
        (["settings", "set", key, value], None) => settings_set(key, value)?,
        _ => return Err("not a command".to_owned()),
    };
    Ok(Parsed { command, config })
}

/// Runs the command line after `admin`; the exit code. `lookup` reads the environment.
pub fn run(
    args: &[String],
    lookup: impl Fn(&str) -> Option<String>,
    out: &mut impl Write,
    err: &mut impl Write,
) -> i32 {
    let usage = |err: &mut dyn Write, why: &str| {
        let _ = writeln!(err, "curvyo-sync-server admin: {why}\n{ADMIN_USAGE}");
        2
    };
    let parsed = match parse(args) {
        Ok(parsed) => parsed,
        Err(why) => return usage(err, &why),
    };
    let config = match Config::for_command(parsed.config, lookup) {
        Ok(config) => config,
        Err(e) => {
            let _ = writeln!(err, "curvyo-sync-server: {e}\n{SERVER_USAGE}");
            return 2;
        }
    };
    if let Command::Backup(directory) = &parsed.command {
        return crate::admin_backup::run(&config.data, Path::new(directory), out, err);
    }
    let (request, shown) = match prepare(&parsed.command, &config.data) {
        Ok(prepared) => prepared,
        Err((message, code)) => {
            let _ = writeln!(err, "{message}");
            return code;
        }
    };
    let reply = match exchange_whole(&config.data, request) {
        Ok(reply) => reply,
        Err(failure) => {
            let _ = writeln!(err, "{}", failure.text(&config.data));
            return 1;
        }
    };
    let names = if matches!(shown, Shown::Rooms) {
        account_names(&config.data)
    } else {
        BTreeMap::new()
    };
    show(&shown, reply, &names, out, err)
}

/// The request to send and what it is about, or the refusal that needs no change on the server:
/// a room id that is none, a confirmation that does not match, an account that is not found.
/// A refusal is its text and exit code.
fn prepare(command: &Command, data: &Path) -> Result<(Request, Shown), (String, i32)> {
    Ok(match command {
        Command::Rooms => (Request::Rooms, Shown::Rooms),
        Command::Settings => (Request::Settings, Shown::Settings),
        Command::Accounts => (Request::Accounts, Shown::Accounts),
        Command::Identities => (Request::Identities, Shown::Identities),
        Command::SettingsSet { key, value } => {
            // What the answer says about rooms depends on what the login was.
            let was_required = *key == SettingKey::Login
                && matches!(
                    exchange(data, Request::Settings),
                    Ok(Reply::Settings { settings, .. }) if settings.login == Login::Required
                );
            (
                Request::SettingsSet {
                    key: *key,
                    value: *value,
                },
                Shown::SettingsSet(*key, was_required),
            )
        }
        Command::Disable(arg) => (
            Request::AccountDisable(resolve(data, arg)?),
            Shown::Account(arg.clone()),
        ),
        Command::Enable(arg) => (
            Request::AccountEnable(resolve(data, arg)?),
            Shown::Account(arg.clone()),
        ),
        Command::Quota { account, quota } => {
            if quota.is_some_and(|q| q < QUOTA_MIN) {
                return Err((
                    "A quota is at least 1 MB. Nothing was changed.".to_owned(),
                    2,
                ));
            }
            (
                Request::AccountQuota {
                    account: resolve(data, account)?,
                    quota: *quota,
                },
                Shown::Account(account.clone()),
            )
        }
        Command::DeleteAccount { account, confirm } => {
            prepare_delete_account(data, account, confirm.as_deref())?
        }
        Command::Allow(text) => prepare_allow(text)?,
        Command::DeleteRoom { id, confirm } => prepare_delete_room(id, confirm)?,
        Command::Backup(_) => return Err((not_understood(), 2)),
    })
}

/// Delete an account: the dry run without `--confirm`, the deletion when it names the account id.
fn prepare_delete_account(
    data: &Path,
    account: &str,
    confirm: Option<&str>,
) -> Result<(Request, Shown), (String, i32)> {
    let id = resolve(data, account)?;
    match confirm {
        None => Ok((Request::AccountRooms(id), Shown::DryRun)),
        Some(typed) if typed.to_ascii_lowercase() == id.to_string() => {
            Ok((Request::AccountDelete(id), Shown::AccountDeleted))
        }
        Some(_) => Err((
            "The confirmation does not match the account id. Nothing was deleted.".to_owned(),
            2,
        )),
    }
}

/// Allow a refused sign-in by the reference the person was shown.
fn prepare_allow(text: &str) -> Result<(Request, Shown), (String, i32)> {
    let reference = Reference::parse(text).ok_or_else(|| {
        (
            format!("{text} is not a reference (4 letters or digits, as the person was shown)."),
            2,
        )
    })?;
    Ok((
        Request::Allow(reference),
        Shown::Allow(reference.to_string()),
    ))
}

/// Delete a room: its id typed twice.
fn prepare_delete_room(id: &str, confirm: &str) -> Result<(Request, Shown), (String, i32)> {
    let (id, confirm) = (id.to_ascii_lowercase(), confirm.to_ascii_lowercase());
    let room = room_from_hex(&id).ok_or_else(|| {
        (
            format!("{id} is not a room id (32 hex digits). Nothing was deleted."),
            2,
        )
    })?;
    if id != confirm {
        return Err((
            "The confirmation does not match the room id. Nothing was deleted.".to_owned(),
            2,
        ));
    }
    Ok((Request::DeleteRoom(room), Shown::Deleted(room_hex(room))))
}

/// The account `text` names: its 32 hex digits or a unique prefix of at least 8 (display names
/// are not unique), looked up in the server's `accounts`.
fn resolve(data: &Path, text: &str) -> Result<AccountId, (String, i32)> {
    let typed = text.to_ascii_lowercase();
    let rows = pages::accounts(data).map_err(|failure| (failure.text(data), 1))?;
    let found: Vec<&AccountRow> =
        if !typed.is_empty() && typed.bytes().all(|b| b.is_ascii_hexdigit()) {
            rows.iter()
                .filter(|r| r.account.starts_with(&typed))
                .collect()
        } else {
            Vec::new()
        };
    match found.as_slice() {
        [] => Err((format!("No account {text} on this cloud."), 1)),
        [one] if typed.len() >= 8 => {
            AccountId::parse(&one.account).ok_or_else(|| (not_understood(), 1))
        }
        [_] => Err((
            format!("{text} is too short; give at least 8 hex digits."),
            2,
        )),
        many => Err((
            format!(
                "{text} matches {} accounts; give at least 8 hex digits.",
                many.len()
            ),
            2,
        )),
    }
}

/// The display name of each account, by its 32 hex digits; empty when the server does not say.
fn account_names(data: &Path) -> BTreeMap<String, String> {
    pages::accounts(data)
        .map(|rows| rows.into_iter().map(|r| (r.account, r.name)).collect())
        .unwrap_or_default()
}

/// Why no answer came.
enum Failure {
    /// The socket is not there or refuses.
    NoServer,
    /// The server answered something that is not a reply.
    Broken,
}

impl Failure {
    /// What the operator reads.
    fn text(&self, data: &Path) -> String {
        match self {
            Self::NoServer => format!("No Curvyo cloud is running on {}.", data.display()),
            Self::Broken => {
                "The server did not answer as expected. Nothing was changed that it did not report."
                    .to_owned()
            }
        }
    }
}

/// One request over the socket of `data`; a list that comes in pages is read whole.
fn exchange_whole(data: &Path, request: Request) -> Result<Reply, Failure> {
    match request {
        Request::Rooms => pages::rooms(data).map(Reply::Rooms),
        Request::Accounts => pages::accounts(data).map(Reply::Accounts),
        other => exchange(data, other),
    }
}

/// One request over the socket of `data`: one reply line of at most [`REPLY_MAX`] bytes, which
/// the server keeps (`admin_wire_pages.rs`).
fn exchange(data: &Path, request: Request) -> Result<Reply, Failure> {
    let mut stream = UnixStream::connect(data.join(ADMIN_SOCKET)).map_err(|_| Failure::NoServer)?;
    stream
        .set_read_timeout(Some(ANSWER_WAIT))
        .map_err(|_| Failure::Broken)?;
    writeln!(stream, "{}", request.to_line()).map_err(|_| Failure::Broken)?;
    let mut line = String::new();
    BufReader::new(stream.take(REPLY_MAX as u64))
        .read_line(&mut line)
        .map_err(|_: io::Error| Failure::Broken)?;
    Reply::parse(line.trim_end()).ok_or(Failure::Broken)
}

#[cfg(test)]
#[path = "admin_command_tests.rs"]
mod tests;
