//! `curvyo-sync-server admin ...`: the operator's command line over the admin socket (UX notes
//! 7.6). It prints ids, sizes, counts and times, never a name or a content, and exits 0, 1 (the
//! server said no or is not there) or 2 (the command line is wrong).

use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use curvyo_account_core::{Bytes, SettingKey};

use crate::admin_socket::ADMIN_SOCKET;
use crate::admin_text::{approximate, parse_size, rooms_table, settings_lines, settings_now};
use crate::admin_wire::{ErrorWord, REQUEST_MAX, Reply, Request};
use crate::config::{Config, USAGE as SERVER_USAGE};
use crate::store::{room_from_hex, room_hex};

/// The usage text of the `admin` command.
pub const ADMIN_USAGE: &str = "usage: curvyo-sync-server admin rooms\n       \
     curvyo-sync-server admin delete-room <room id> --confirm <room id>\n       \
     curvyo-sync-server admin settings\n       \
     curvyo-sync-server admin settings set <room_quota|total_quota> <size|off>\n\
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
        value: Option<Bytes>,
    },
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
        other => {
            return Err(format!(
                "{other} is not a setting (room_quota or total_quota)"
            ));
        }
    };
    if value == "off" {
        return Ok(Command::SettingsSet { key, value: None });
    }
    let bytes = parse_size(value).ok_or_else(|| {
        format!("{value} is not a size: use a whole number with kB, MB, GB or TB, for example 5GB")
    })?;
    Ok(Command::SettingsSet {
        key,
        value: Some(Bytes(bytes)),
    })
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
    let config = match Config::from_args_and_env(parsed.config, lookup) {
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
    Deleted(String),
}

/// Prints the reply; the exit code.
fn show(shown: &Shown, reply: Reply, out: &mut impl Write, err: &mut impl Write) -> i32 {
    let (text, code) = match (shown, reply) {
        (Shown::Rooms, Reply::Rooms(rooms)) => (rooms_table(&rooms), 0),
        (Shown::Settings, Reply::Settings(settings)) => (settings_lines(&settings), 0),
        (Shown::SettingsSet(key), Reply::Settings(settings)) => (settings_now(*key, &settings), 0),
        (Shown::Deleted(id), Reply::Deleted { bytes }) => (
            format!(
                "Deleted room {id} ({}). Its devices are told when they connect.",
                approximate(bytes)
            ),
            0,
        ),
        (Shown::Deleted(id), Reply::Error(ErrorWord::UnknownRoom)) => {
            (format!("No room {id} on this server."), 1)
        }
        (Shown::Deleted(id), Reply::Error(ErrorWord::Store)) => (
            format!("The server cannot store, so room {id} was not deleted. Nothing was deleted."),
            1,
        ),
        (Shown::SettingsSet(_), Reply::Error(ErrorWord::Invalid)) => (
            "A quota is at least 1 MB and the room quota cannot be off. Nothing was changed."
                .to_owned(),
            2,
        ),
        (_, Reply::Error(ErrorWord::Store)) => (
            "The server cannot store, so nothing was changed.".to_owned(),
            1,
        ),
        _ => (
            "The server did not understand the request. Is it the same version as this command?"
                .to_owned(),
            1,
        ),
    };
    let _ = if code == 0 {
        writeln!(out, "{text}")
    } else {
        writeln!(err, "{text}")
    };
    code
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
                value: Some(Bytes(5_000_000_000))
            })
        );
        assert_eq!(
            command("settings set total_quota off"),
            Ok(Command::SettingsSet {
                key: SettingKey::TotalQuota,
                value: None
            })
        );
        let with_data = parse(&words("rooms --data /srv/curvyo")).unwrap();
        assert_eq!(with_data.config, words("--data /srv/curvyo"));
        for bad in [
            "",
            "rooms extra",
            "delete-room",
            &format!("delete-room {ID}"),
            "settings set room_quota",
            "settings set room_quota 5 GB",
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
