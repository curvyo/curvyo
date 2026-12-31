//! The commands about a connector's trust: rotate, log verify, cloud enrolment.

use std::path::PathBuf;

use super::line::Line;
use super::{Command, usage};
use crate::error::CtlError;

/// `rotate --confirm <name>`, `log verify [--state-dir <dir>]`, `enrol --cloud <address>
/// [--replace]` and `cloud` (`specs/yccg-cloud` 89).
pub(super) fn rotate_or_log(command: &'static str, line: &Line) -> Result<Command, CtlError> {
    match command {
        "enrol" => {
            return Ok(Command::Enrol {
                connector: line.first(),
                cloud: line
                    .value("--cloud")
                    .ok_or_else(|| usage(command, "enrol needs --cloud <address>"))?,
                replace: line.flags.iter().any(|f| f == "--replace"),
            });
        }
        "cloud" => return Ok(Command::Cloud(line.first())),
        _ => {}
    }
    if command == "rotate" {
        return Ok(Command::Rotate(
            line.first(),
            line.value("--confirm")
                .ok_or_else(|| usage(command, "rotate needs --confirm <connector name>"))?,
        ));
    }
    if line.first().as_deref() != Some("verify") {
        return Err(usage(command, "log needs verify"));
    }
    Ok(Command::LogVerify(line.value("--state-dir").map_or_else(
        || PathBuf::from(crate::log_verify::SERVICE_STATE_DIR),
        PathBuf::from,
    )))
}
