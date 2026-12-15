//! The `linuxcncrsh` line protocol Curvyo speaks in slice 10a: the hello and enable lines, the
//! status `get`s and `set abort`, nothing else.
//!
//! **UNVERIFIED until the machine simulator (issue 57) shows it** (ADR rgmg, Risks): the
//! command spellings below are the ones the ADR names (`hello EMC <name> 1.0`, `set enable
//! EMCTOO`, `set abort`, `get ...`); the shape of a reply (`<NAME> <value>` per line, a
//! `HELLO ACK`-style first answer) and the names of the `get`s beyond the facts table are
//! assumptions. They are covered only by tests of our own parsing against a recording double,
//! never against a real `LinuxCNC`. `set machine on` and `set estop off` are never sent (S10a-C9);
//! no motion line exists in this module.

use std::time::Duration;

/// The hello line.
pub const HELLO: &str = "hello EMC curvyo 1.0\r\n";
/// The enable line: `linuxcncrsh`'s default password (the simulator's guide, ADR rgmg).
pub const ENABLE: &str = "set enable EMCTOO\r\n";
/// The abort line, Stop's only byte.
pub const ABORT: &str = "set abort\r\n";
/// How often the status is asked.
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
