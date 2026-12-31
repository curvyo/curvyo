//! The command line, parsed by hand into one command; every fault is a usage error, exit 2
//! (UX notes sections 1, 5, 6).

mod admin;
mod line;
mod machine;
mod selector;
mod values;

use std::path::PathBuf;

use curvyo_connector_core::Millimetres;
use curvyo_connector_io::pairing_code::normalise;

use crate::error::CtlError;
use crate::help::{command_help, usage_of};
use crate::hook::HookVerb;
use crate::jog::JogVerb;
use crate::points::PointsVerb;
use crate::settings::SettingsVerb;
use crate::tools::ToolsVerb;

use admin::rotate_or_log;
use line::{split, target};
use machine::{
    fixed_command, goto_command, hook_or_jog, points_command, settings_command, tools_command,
};
use values::{accel, fingerprint, last};

pub use selector::take_machine;

/// Where a command goes: a connector in maintenance mode by address, or a known one by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// `--insecure <addr>`: first contact, no stored key needed.
    Insecure(String),
    /// A name from this computer's list; `None` while it holds exactly one.
    Known(Option<String>),
}

/// One parsed command.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// `--help`, or `<command> --help` with that command's name.
    Help(Option<&'static str>),
    /// `version`.
    Version,
    /// `analyse`: an offline report on a G-code file (`specs/0174` criterion 5).
    Analyse {
        /// The G-code file.
        file: PathBuf,
        /// `--accel`: X and Y in mm/s².
        accel: Option<(u32, u32)>,
        /// `--rapid` in mm/min.
        rapid: Option<u32>,
    },
    /// `identify`.
    Identify(Target),
    /// `ports`.
    Ports(Target),
    /// `apply-config`.
    ApplyConfig {
        /// Where.
        target: Target,
        /// The file.
        file: PathBuf,
        /// The 16 bytes of `--fingerprint`.
        fingerprint: Option<[u8; 16]>,
    },
    /// `get-config`.
    GetConfig(Option<String>),
    /// `status`.
    Status(Option<String>),
    /// `confirm-start`: up to two positionals, a connector name and a job name.
    ConfirmStart(Vec<String>),
    /// `stop`.
    Stop(Option<String>),
    /// `unlock`.
    Unlock(Option<String>),
    /// `jobs`.
    Jobs(Option<String>, u32),
    /// `audit`.
    Audit(Option<String>, u32),
    /// `pair`.
    Pair {
        /// Which connector.
        connector: Option<String>,
        /// The app's name.
        name: String,
        /// With `--owner`.
        owner: bool,
    },
    /// `clients`.
    Clients(Option<String>),
    /// `revoke`.
    Revoke(Option<String>, String),
    /// `reset`.
    Reset(Option<String>, String),
    /// `rotate`: a connector and the confirmation.
    Rotate(Option<String>, String),
    /// `log verify`: the state directory.
    LogVerify(PathBuf),
    /// `enrol`: a connector, the cloud's address and `--replace` (`specs/yccg-cloud` 67, 77).
    Enrol {
        /// Which connector.
        connector: Option<String>,
        /// `--cloud`.
        cloud: String,
        /// `--replace`.
        replace: bool,
    },
    /// `cloud`: the link's state and owner.
    Cloud(Option<String>),
    /// `login`.
    Login {
        /// The connector's address.
        address: String,
        /// The code as typed.
        code: String,
    },
    /// `logout`.
    Logout(Option<String>),
    /// `whoami`.
    Whoami(Option<String>),
    /// `points`: the controller's stored positions and work zeros.
    Points {
        /// `--connector`.
        connector: Option<String>,
        /// The sub-verb.
        verb: PointsVerb,
    },
    /// `goto`: the head to typed work coordinates.
    Goto {
        /// `--connector`.
        connector: Option<String>,
        /// `--x`, `--y`, `--z` in work millimetres; an axis left out stays.
        typed: [Option<Millimetres>; 3],
    },
    /// `hook`: enable or remove the connector's input hook.
    Hook {
        /// `--connector`.
        connector: Option<String>,
        /// The sub-verb.
        verb: HookVerb,
    },
    /// `jog`: arm, disarm or ask about the connector's jog device.
    Jog {
        /// `--connector`.
        connector: Option<String>,
        /// The sub-verb.
        verb: JogVerb,
    },
    /// `fixed on|off`: set or lift the fixed-machine mark (on the connector's host only).
    Fixed {
        /// The connector, when named.
        connector: Option<String>,
        /// `on` sets the mark, `off` lifts it.
        on: bool,
    },
    /// `settings`: the controller's `$` settings.
    Settings {
        /// `--connector`.
        connector: Option<String>,
        /// The sub-verb.
        verb: SettingsVerb,
        /// `--yes`: a write to a settings file goes out (without it only the diff is printed).
        yes: bool,
    },
    /// `tools`: the machine's tool table on the connector.
    Tools {
        /// `--connector`.
        connector: Option<String>,
        /// The sub-verb.
        verb: ToolsVerb,
    },
}

pub(super) fn usage(command: &str, text: impl Into<String>) -> CtlError {
    CtlError::Usage {
        text: text.into(),
        usage: usage_of(command),
    }
}

/// Parses the words after the program name.
///
/// # Errors
/// A usage error (exit 2).
pub fn parse(words: &[String]) -> Result<Command, CtlError> {
    let Some((first, rest)) = words.split_first() else {
        return Ok(Command::Help(None));
    };
    if matches!(first.as_str(), "--help" | "-h" | "help") {
        return Ok(Command::Help(None));
    }
    let Some(help) = command_help(first) else {
        return Err(if first.starts_with('-') {
            CtlError::usage(format!("unknown option {first}"))
        } else {
            CtlError::usage(format!("unknown command {first}"))
        });
    };
    let command = help.name;
    if rest.iter().any(|w| w == "--help" || w == "-h") {
        return Ok(Command::Help(Some(command)));
    }
    let line = split(command, rest)?;
    Ok(match command {
        "version" => Command::Version,
        "analyse" => Command::Analyse {
            file: line
                .first()
                .map(PathBuf::from)
                .ok_or_else(|| usage(command, "analyse needs <file>"))?,
            accel: line.value("--accel").map(|v| accel(&v)).transpose()?,
            rapid: line
                .value("--rapid")
                .map(|v| {
                    v.parse::<u32>()
                        .ok()
                        .filter(|n| (1..=100_000).contains(n))
                        .ok_or_else(|| {
                            usage("analyse", "--rapid needs a whole number from 1 to 100000")
                        })
                })
                .transpose()?,
        },
        "identify" => Command::Identify(target(&line)),
        "ports" => Command::Ports(target(&line)),
        "apply-config" => Command::ApplyConfig {
            target: target(&line),
            file: line
                .value("-f")
                .map(PathBuf::from)
                .ok_or_else(|| usage(command, "apply-config needs -f <file>"))?,
            fingerprint: line
                .value("--fingerprint")
                .map(|f| fingerprint(&f))
                .transpose()?,
        },
        "get-config" => Command::GetConfig(line.first()),
        "status" => Command::Status(line.first()),
        "confirm-start" => Command::ConfirmStart(line.positionals),
        "stop" => Command::Stop(line.first()),
        "unlock" => Command::Unlock(line.first()),
        "fixed" => fixed_command(command, &line)?,
        "jobs" => Command::Jobs(line.first(), last(command, &line)?),
        "audit" => Command::Audit(line.first(), last(command, &line)?),
        "pair" => Command::Pair {
            connector: line.first(),
            name: line
                .value("--name")
                .ok_or_else(|| usage(command, "pair needs --name <name>"))?,
            owner: line.flags.iter().any(|f| f == "--owner"),
        },
        "clients" => Command::Clients(line.first()),
        "revoke" => {
            let mut p = line.positionals;
            let name = p
                .pop()
                .ok_or_else(|| usage(command, "revoke needs <name>"))?;
            Command::Revoke(p.pop(), name)
        }
        "reset" => Command::Reset(
            line.first(),
            line.value("--confirm")
                .ok_or_else(|| usage(command, "reset needs --confirm <connector name>"))?,
        ),
        "rotate" | "log" | "enrol" | "cloud" => rotate_or_log(command, &line)?,
        "login" => {
            let address = line
                .first()
                .ok_or_else(|| usage(command, "login needs <addr>"))?;
            let code = line
                .value("--code")
                .ok_or_else(|| usage(command, "login needs --code <code>"))?;
            if normalise(&code).is_none() {
                return Err(usage(command, "--code is not a pairing code"));
            }
            Command::Login { address, code }
        }
        "logout" => Command::Logout(line.first()),
        "points" => points_command(&line)?,
        "goto" => goto_command(&line)?,
        "hook" | "jog" => hook_or_jog(command, &line)?,
        "settings" => settings_command(&line)?,
        "tools" => tools_command(&line)?,
        _ => Command::Whoami(line.first()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    fn text(line: &str) -> String {
        parse(&words(line)).unwrap_err().to_string()
    }

    #[test]
    fn a22_commands_options_and_usage_errors() {
        assert_eq!(
            parse(&words("pair --name Phone --owner")).unwrap(),
            Command::Pair {
                connector: None,
                name: "Phone".into(),
                owner: true
            }
        );
        assert_eq!(
            parse(&words("revoke workshop-laser Phone")).unwrap(),
            Command::Revoke(Some("workshop-laser".into()), "Phone".into())
        );
        assert_eq!(
            parse(&words("jobs --last 5")).unwrap(),
            Command::Jobs(None, 5)
        );
        assert_eq!(
            parse(&words("identify --insecure 192.168.1.20")).unwrap(),
            Command::Identify(Target::Insecure("192.168.1.20".into()))
        );
        assert_eq!(text("frob"), "unknown command frob");
        assert_eq!(text("reset --forse"), "unknown option --forse");
        assert_eq!(text("pair --name"), "--name needs a value");
        assert_eq!(text("reset"), "reset needs --confirm <connector name>");
        assert_eq!(
            text("jobs --last 0"),
            "--last needs a whole number from 1 to 1000"
        );
        assert_eq!(
            text("login 10.0.0.2 --code K7QM-4XT"),
            "--code is not a pairing code"
        );
        assert!(parse(&words("login 10.0.0.2 --code k7qm4xtr")).is_ok());
        assert_eq!(
            parse(&words("pair --help")).unwrap(),
            Command::Help(Some("pair"))
        );
        assert_eq!(parse(&[]).unwrap(), Command::Help(None));
        assert_eq!(parse(&words("frob")).unwrap_err().exit_code(), 2);
    }

    #[test]
    fn a23_the_fingerprint_takes_all_32_hex_characters_in_any_grouping() {
        let want = fingerprint("3F2A9C1077B4E2D10A5C61F89B3E4D27").unwrap();
        assert_eq!(
            fingerprint("3f2a-9c10-77b4-e2d1-0a5c-61f8-9b3e-4d27").unwrap(),
            want
        );
        assert_eq!(
            fingerprint("3F2A 9C10 77B4 E2D1 0A5C 61F8 9B3E 4D27").unwrap(),
            want
        );
        for bad in [
            "3F2A-9C10",
            "3F2A9C1077B4E2D10A5C61F89B3E4D2",
            "3F2A9C1077B4E2D10A5C61F89B3E4D2X",
            "0x3F2A9C1077B4E2D10A5C61F89B3E4D",
        ] {
            assert_eq!(
                fingerprint(bad).unwrap_err().to_string(),
                "--fingerprint needs 32 hex characters",
                "{bad}"
            );
        }
    }
}
