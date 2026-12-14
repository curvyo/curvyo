//! `curvyo-sync-server admin ...`: the operator's command line over the admin socket (UX notes
//! 7.6). It prints ids, sizes, counts and times, never a name or a content, and exits 0, 1 (the
//! server said no or is not there) or 2 (the command line is wrong).

use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use curvyo_account_core::{Bytes, Login, SettingKey, SettingValue};

use crate::admin_socket::ADMIN_SOCKET;
use crate::admin_text::{approximate, parse_size, rooms_table, settings_lines, settings_now};
use crate::admin_text_accounts::{accounts_table, identities_text};
use crate::admin_wire::{ErrorWord, REQUEST_MAX, Reply, Request};
use crate::config::{Config, USAGE as SERVER_USAGE};
use crate::store::{room_from_hex, room_hex};

/// The usage text of the `admin` command.
pub const ADMIN_USAGE: &str = "usage: curvyo-sync-server admin rooms\n       \
     curvyo-sync-server admin delete-room <room id> --confirm <room id>\n       \
     curvyo-sync-server admin settings\n       \
     curvyo-sync-server admin settings set <room_quota|total_quota> <size|off>\n       \
     curvyo-sync-server admin settings set login <off|optional>\n       \
     curvyo-sync-server admin settings set create_on_first_login <on|off>\n       \
     curvyo-sync-server admin accounts\n       \
     curvyo-sync-server admin identities\n\
     a size is a whole number with kB, MB, GB or TB (for example 5GB), or bytes; \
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

fn settings_set(key: &str, value: &str) -> Result<Command, String> {
    let key = match key {
        "room_quota" => SettingKey::RoomQuota,
        "total_quota" => SettingKey::TotalQuota,
        "login" => SettingKey::Login,
        "create_on_first_login" => SettingKey::CreateOnFirstLogin,
        other => {
            return Err(format!(
                "{other} is not a setting (room_quota, total_quota, login or create_on_first_login)"
            ));
        }
    };
    let value = match key {
        SettingKey::Login => match value {
            "off" => SettingValue::Login(Login::Off),
            "optional" => SettingValue::Login(Login::Optional),
            other => return Err(format!("{other} is not a login: use off or optional")),
        },
        SettingKey::CreateOnFirstLogin => match value {
            "on" => SettingValue::Flag(true),
            "off" => SettingValue::Flag(false),
            other => return Err(format!("{other} is not on or off")),
        },
        SettingKey::RoomQuota | SettingKey::TotalQuota if value == "off" => {
            SettingValue::Quota(None)
        }
        SettingKey::RoomQuota | SettingKey::TotalQuota => {
            let bytes = parse_size(value).ok_or_else(|| {
                format!(
                    "{value} is not a size: use a whole number with kB, MB, GB or TB, for example 5GB"
                )
            })?;
            SettingValue::Quota(Some(Bytes(bytes)))
        }
    };
    Ok(Command::SettingsSet { key, value })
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
    let (request, shown) = match prepare(&parsed.command) {
        Ok(prepared) => prepared,
        Err(message) => {
            let _ = writeln!(err, "{message}");
            return 2;
        }
    };
    let reply = match exchange(&config.data, request) {
        Ok(reply) => reply,
        Err(Failure::NoServer) => {
            let _ = writeln!(
                err,
                "No Curvyo cloud is running on {}.",
                config.data.display()
            );
            return 1;
        }
        Err(Failure::Broken) => {
            let _ = writeln!(
                err,
                "The server did not answer as expected. Nothing was changed that it did not report."
            );
            return 1;
        }
    };
    show(&shown, reply, out, err)
}

/// The request to send and what it is about, or the refusal that needs no server: a room id that
/// is none, or a confirmation that does not match.
fn prepare(command: &Command) -> Result<(Request, Shown), String> {
    Ok(match command {
        Command::Rooms => (Request::Rooms, Shown::Rooms),
        Command::Settings => (Request::Settings, Shown::Settings),
        Command::Accounts => (Request::Accounts, Shown::Accounts),
        Command::Identities => (Request::Identities, Shown::Identities),
        Command::SettingsSet { key, value } => (
            Request::SettingsSet {
                key: *key,
                value: *value,
            },
            Shown::SettingsSet(*key),
        ),
        Command::DeleteRoom { id, confirm } => {
            let (id, confirm) = (id.to_ascii_lowercase(), confirm.to_ascii_lowercase());
            let room = room_from_hex(&id).ok_or_else(|| {
                format!("{id} is not a room id (32 hex digits). Nothing was deleted.")
            })?;
            if id != confirm {
                return Err(
                    "The confirmation does not match the room id. Nothing was deleted.".to_owned(),
                );
            }
            (Request::DeleteRoom(room), Shown::Deleted(room_hex(room)))
        }
    })
}

/// What an answer is shown as.
enum Shown {
    Rooms,
    Settings,
    SettingsSet(SettingKey),
    Accounts,
    Identities,
    Deleted(String),
}

/// Prints the reply; the exit code.
fn show(shown: &Shown, reply: Reply, out: &mut impl Write, err: &mut impl Write) -> i32 {
    let (text, code) = match reply {
        Reply::Error(word) => error_text(shown, word),
        reply => answer_text(shown, reply),
    };
    let _ = if code == 0 {
        writeln!(out, "{text}")
    } else {
        writeln!(err, "{text}")
    };
    code
}

/// The text and exit code of an answer that is not an error word.
fn answer_text(shown: &Shown, reply: Reply) -> (String, i32) {
    match (shown, reply) {
        (Shown::Rooms, Reply::Rooms(rooms)) => (rooms_table(&rooms), 0),
        (
            Shown::Settings,
            Reply::Settings {
                settings,
                effective,
                ..
            },
        ) => (settings_lines(&settings, effective), 0),
        (
            Shown::SettingsSet(key),
            Reply::Settings {
                settings,
                unreachable,
                ..
            },
        ) => (
            settings_now(*key, &settings, &unreachable.unwrap_or_default()),
            0,
        ),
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
        _ => (not_understood(), 1),
    }
}

/// The text and exit code of an error word, by what was asked.
fn error_text(shown: &Shown, word: ErrorWord) -> (String, i32) {
    match (shown, word) {
        (Shown::SettingsSet(SettingKey::Login), ErrorWord::NoProvider) => (
            "Login stays off: configure an OpenID provider first.".to_owned(),
            1,
        ),
        (Shown::SettingsSet(SettingKey::Login), ErrorWord::NoHttps) => (
            "Login stays off: sign-in needs an https public_url.".to_owned(),
            1,
        ),
        (Shown::Deleted(id), ErrorWord::UnknownRoom) => {
            (format!("No room {id} on this server."), 1)
        }
        (Shown::Deleted(id), ErrorWord::Store) => (
            format!("The server cannot store, so room {id} was not deleted. Nothing was deleted."),
            1,
        ),
        (Shown::SettingsSet(_), ErrorWord::Invalid) => (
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

fn not_understood() -> String {
    "The server did not understand the request. Is it the same version as this command?".to_owned()
}

/// The command's clock, in Unix seconds.
fn now_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Why no answer came.
enum Failure {
    /// The socket is not there or refuses.
    NoServer,
    /// The server answered something that is not a reply.
    Broken,
}

/// One request over the socket of `data`.
fn exchange(data: &Path, request: Request) -> Result<Reply, Failure> {
    let mut stream = UnixStream::connect(data.join(ADMIN_SOCKET)).map_err(|_| Failure::NoServer)?;
    stream
        .set_read_timeout(Some(ANSWER_WAIT))
        .map_err(|_| Failure::Broken)?;
    writeln!(stream, "{}", request.to_line()).map_err(|_| Failure::Broken)?;
    let mut line = String::new();
    BufReader::new(stream.take(REQUEST_MAX as u64 * 16))
        .read_line(&mut line)
        .map_err(|_: io::Error| Failure::Broken)?;
    Reply::parse(line.trim_end()).ok_or(Failure::Broken)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "3fa9c2d1e07b4a55c0de11aa98b2f310";

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    fn run_line(line: &str) -> (i32, String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(&words(line), |_| None, &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[test]
    fn the_command_lines_parse() {
        let command = |line: &str| parse(&words(line)).map(|p| p.command);
        assert_eq!(command("rooms"), Ok(Command::Rooms));
        assert_eq!(command("settings"), Ok(Command::Settings));
        assert_eq!(
            command(&format!("delete-room {ID} --confirm {ID}")),
            Ok(Command::DeleteRoom {
                id: ID.to_owned(),
                confirm: ID.to_owned()
            })
        );
        assert_eq!(
            command("settings set room_quota 5GB"),
            Ok(Command::SettingsSet {
                key: SettingKey::RoomQuota,
                value: SettingValue::Quota(Some(Bytes(5_000_000_000)))
            })
        );
        assert_eq!(
            command("settings set total_quota off"),
            Ok(Command::SettingsSet {
                key: SettingKey::TotalQuota,
                value: SettingValue::Quota(None)
            })
        );
        for (line, key, value) in [
            (
                "settings set login optional",
                SettingKey::Login,
                SettingValue::Login(Login::Optional),
            ),
            (
                "settings set login off",
                SettingKey::Login,
                SettingValue::Login(Login::Off),
            ),
            (
                "settings set create_on_first_login on",
                SettingKey::CreateOnFirstLogin,
                SettingValue::Flag(true),
            ),
            (
                "settings set create_on_first_login off",
                SettingKey::CreateOnFirstLogin,
                SettingValue::Flag(false),
            ),
        ] {
            assert_eq!(
                command(line),
                Ok(Command::SettingsSet { key, value }),
                "{line}"
            );
        }
        assert_eq!(command("accounts"), Ok(Command::Accounts));
        assert_eq!(command("identities"), Ok(Command::Identities));
        let with_data = parse(&words("rooms --data /srv/curvyo")).unwrap();
        assert_eq!(with_data.config, words("--data /srv/curvyo"));
        for bad in [
            "",
            "rooms extra",
            "delete-room",
            &format!("delete-room {ID}"),
            "settings set room_quota",
            "settings set room_quota 5 GB",
            "settings set login required",
            "settings set login on",
            "settings set create_on_first_login optional",
            "settings set create_on_first_login true",
            "accounts extra",
            "settings set login on",
            "settings set room_quota five",
            "rooms --nope",
            "rooms --data",
            &format!("rooms --confirm {ID}"),
        ] {
            assert!(command(bad).is_err(), "{bad}");
        }
    }

    /// UX notes 7.6: a confirmation that does not match is refused with exit 2 before anything is
    /// sent; there is no server here, and the answer is not "no cloud is running" (exit 1).
    #[test]
    fn a_confirmation_that_does_not_match_sends_nothing() {
        let data = tempfile::tempdir().unwrap();
        let other = "0".repeat(32);
        let line = format!(
            "delete-room {ID} --confirm {other} --data {}",
            data.path().display()
        );
        let (code, out, err) = run_line(&line);
        assert_eq!(code, 2);
        assert_eq!(out, "");
        assert_eq!(
            err,
            "The confirmation does not match the room id. Nothing was deleted.\n"
        );
        let (code, _, err) = run_line(&format!(
            "delete-room abc --confirm abc --data {}",
            data.path().display()
        ));
        assert_eq!(code, 2);
        assert!(err.starts_with("abc is not a room id"), "{err}");
    }

    #[test]
    fn without_a_socket_no_cloud_is_running_and_the_exit_is_1() {
        let data = tempfile::tempdir().unwrap();
        let (code, out, err) = run_line(&format!("rooms --data {}", data.path().display()));
        assert_eq!((code, out.as_str()), (1, ""));
        assert_eq!(
            err,
            format!("No Curvyo cloud is running on {}.\n", data.path().display())
        );
    }

    #[test]
    fn a_wrong_command_line_prints_the_usage_and_exits_2() {
        let (code, out, err) = run_line("frobnicate");
        assert_eq!(code, 2);
        assert_eq!(out, "");
        assert!(
            err.contains("usage: curvyo-sync-server admin rooms"),
            "{err}"
        );
    }
}
