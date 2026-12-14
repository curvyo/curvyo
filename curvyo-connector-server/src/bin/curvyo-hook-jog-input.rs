//! The shipped input hook `jog-input` (`specs/3q0n` S6, ADR 2sak), installed as
//! `/usr/lib/curvyo-connector/hooks/jog-input`: jogs the machine from a dial, a button box or a
//! D-pad plugged into this computer. The connector starts it, puts its token on stdin and its
//! address in the environment. An optional first argument is a device file to read instead of
//! scanning (tests); the connector passes none.

use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use curvyo_connector_io::hooks::jog_input::{
    EXIT_BAD_INPUT, EXIT_CONNECTION_LOST, EXIT_DEVICE_GONE, EXIT_NO_CONNECTOR, find_device, params,
    run,
};
use curvyo_connector_io::token::Token;

const SYSFS_INPUT: &str = "/sys/class/input";
const DEV_INPUT: &str = "/dev/input";

fn main() -> ExitCode {
    let device = std::env::args_os().nth(1).map(PathBuf::from);
    let params = match params(|name| std::env::var(name).ok(), device) {
        Ok(params) => params,
        Err(reason) => return bad(&reason),
    };
    let mut stdin = std::io::BufReader::new(std::io::stdin());
    let mut line = String::new();
    if stdin.read_line(&mut line).is_err() {
        return bad("no token on stdin");
    }
    let Some(token) = Token::from_hex(line.trim()) else {
        return bad("the first line of stdin is not a token");
    };
    let find = || find_device(Path::new(SYSFS_INPUT), Path::new(DEV_INPUT));
    let code = run(&params, &token, stdin, find);
    if let Some(reason) = reason(code) {
        eprintln!("jog-input: {reason}");
    }
    ExitCode::from(code)
}

/// What stderr says about an exit code; nothing for a clean end.
fn reason(code: u8) -> Option<&'static str> {
    match code {
        EXIT_NO_CONNECTOR => Some("no connection to the connector"),
        EXIT_DEVICE_GONE => Some("the input device is gone or none is plugged in"),
        EXIT_CONNECTION_LOST => Some("the connection to the connector was lost"),
        _ => None,
    }
}

fn bad(reason: &str) -> ExitCode {
    eprintln!("jog-input: {reason}");
    ExitCode::from(EXIT_BAD_INPUT)
}
