//! The commands about the machine behind a connector.

use super::line::Line;
use super::{Command, usage};
use crate::error::CtlError;
use crate::hook::HookVerb;
use crate::jog::JogVerb;
use crate::points::{PointsOptions, PointsVerb};
use crate::settings::{CalibrateOptions, SettingsVerb};
use crate::tools::ToolsVerb;

/// `fixed on|off [<connector>]`.
pub(super) fn fixed_command(command: &str, line: &Line) -> Result<Command, CtlError> {
    let on = match line.positionals.first().map(String::as_str) {
        Some("on") => true,
        Some("off") => false,
        _ => return Err(usage(command, "fixed needs on or off")),
    };
    Ok(Command::Fixed {
        connector: line.positionals.get(1).cloned(),
        on,
    })
}

/// The sub-verb of a `settings` line.
fn settings_verb(line: &Line) -> Result<SettingsVerb, CtlError> {
    SettingsVerb::parse(
        &line.positionals,
        line.value("-f").as_deref(),
        line.has("--all"),
        &CalibrateOptions {
            commanded: line.value("--commanded").as_deref(),
            measured: line.value("--measured").as_deref(),
            again: line.value("--again").as_deref(),
            write: line.has("--write"),
        },
    )
}

/// The `settings` command of a split line.
pub(super) fn settings_command(line: &Line) -> Result<Command, CtlError> {
    Ok(Command::Settings {
        connector: line.value("--connector"),
        verb: settings_verb(line)?,
        yes: line.has("--yes"),
    })
}

/// The `hook` or `jog` command of a split line (the jog device at the connector, ADR 2sak).
pub(super) fn hook_or_jog(command: &str, line: &Line) -> Result<Command, CtlError> {
    let connector = line.value("--connector");
    Ok(if command == "hook" {
        Command::Hook {
            connector,
            verb: HookVerb::parse(&line.positionals, line.value("--id"), &line.all("--arg"))?,
        }
    } else {
        Command::Jog {
            connector,
            verb: JogVerb::parse(&line.positionals)?,
        }
    })
}

/// The `tools` command of a split line.
pub(super) fn tools_command(line: &Line) -> Result<Command, CtlError> {
    Ok(Command::Tools {
        connector: line.value("--connector"),
        verb: ToolsVerb::parse(&line.positionals)?,
    })
}

/// The `goto` command of a split line.
pub(super) fn goto_command(line: &Line) -> Result<Command, CtlError> {
    Ok(Command::Goto {
        connector: line.value("--connector"),
        typed: crate::goto::parse(
            &line.positionals,
            &[line.value("--x"), line.value("--y"), line.value("--z")],
        )?,
    })
}

/// The `points` command of a split line.
pub(super) fn points_command(line: &Line) -> Result<Command, CtlError> {
    Ok(Command::Points {
        connector: line.value("--connector"),
        verb: PointsVerb::parse(
            &line.positionals,
            &PointsOptions {
                here: line.has("--here"),
                lower: line.has("--lower"),
                xyz: [line.value("--x"), line.value("--y"), line.value("--z")],
                axes: line.value("--axes"),
                raise: line.value("--raise"),
            },
        )?,
    })
}
