//! The `linuxcncrsh` line protocol Curvyo speaks, from the hello line to the run's `set` lines (`set
//! mode auto`, `set open`, `set run`, `set pause`, `set resume`, `set abort`).
//!
//! Verified on 2026-12-23 and 2026-12-24 on the `LinuxCNC` 2.9.9 simulator (`specs/bkdk`, "Probe
//! result"): with `set verbose on` every command is echoed in the case it was sent and a `set`
//! is then answered `SET <NAME> ACK` or `SET <NAME> NAK`; a `get` is answered `<NAME> <value>`.
//! An ACK only means "received". `get spindle` ends `linuxcncrsh` and `LinuxCNC` with it, so it is
//! never sent. `set machine on` and `set estop off` are never sent: no such line exists here.

use std::time::Duration;

/// The hello line.
pub const HELLO: &str = "hello EMC curvyo 1.0\r\n";
/// The enable line: `linuxcncrsh`'s default password (the simulator's guide, ADR rgmg).
pub const ENABLE: &str = "set enable EMCTOO\r\n";
/// The line that makes every `set` answer with its own ACK or NAK.
pub const VERBOSE: &str = "set verbose on\r\n";
/// The abort line: Stop's byte.
pub const ABORT: &str = "set abort\r\n";
/// How often the status is asked while nothing runs.
pub const POLL_EVERY: Duration = Duration::from_secs(1);
/// The longest reply line kept, in bytes; a longer one is dropped.
const MAX_LINE: usize = 512;

/// Splits the bytes read into lines.
#[derive(Debug, Default)]
pub struct Lines {
    buf: Vec<u8>,
}

impl Lines {
    /// Takes `bytes`, gives every line they completed (without the line end).
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<String> {
        self.buf.extend_from_slice(bytes);
        let mut out = Vec::new();
        while let Some(at) = self.buf.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.buf.drain(..=at).collect();
            if line.len() <= MAX_LINE {
                let text = String::from_utf8_lossy(&line);
                let line = text.trim_end_matches(['\r', '\n']);
                if !line.is_empty() {
                    out.push(line.to_owned());
                }
            }
        }
        if self.buf.len() > MAX_LINE {
            self.buf.clear();
        }
        out
    }
}

/// The `get` line of a field, `get estop\r\n`.
#[must_use]
pub fn get_line(field: &str) -> String {
    format!("{field}\r\n")
}

/// A `set` line, `set mode auto\r\n`.
#[must_use]
pub fn set_line(command: &str) -> String {
    format!("set {command}\r\n")
}

/// One line the controller sent, read as what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// `SET <NAME> ACK`: received, nothing more.
    Ack(String),
    /// `SET <NAME> NAK`: refused, with no reason.
    Nak(String),
    /// `<NAME> <value>` to a `get`; the value is the rest of the line as it came.
    Value(String, String),
    /// The echo of a command sent after `set verbose on` (it starts in lower case), or an answer
    /// that names nothing.
    Other,
}

impl Reply {
    /// Reads one line without its line end.
    #[must_use]
    pub fn parse(line: &str) -> Self {
        let line = line.trim();
        let (name, rest) = line.split_once(' ').unwrap_or((line, ""));
        if name.is_empty() || name.chars().any(|c| c.is_ascii_lowercase()) {
            return Self::Other;
        }
        if name == "SET" || name == "GET" {
            let mut parts = rest.split_whitespace();
            return match (parts.next(), parts.next(), parts.next()) {
                (Some(what), Some("ACK"), None) if name == "SET" => Self::Ack(what.to_owned()),
                (Some(what), Some("NAK"), None) if name == "SET" => Self::Nak(what.to_owned()),
                _ => Self::Other,
            };
        }
        Self::Value(name.to_owned(), rest.trim().to_owned())
    }
}
