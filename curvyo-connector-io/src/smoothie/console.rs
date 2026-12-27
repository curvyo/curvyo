//! The words Curvyo speaks to a Smoothieware console and how it reads the answers (ADR xc9v
//! decision 2, slice 10b).
//!
//! **UNVERIFIED until the machine simulator (issue 58) shows it.** Everything below is the
//! documentation as remembered (smoothieware.org: the console commands `cat`, `config-get`,
//! `config-set`, `M112`, and the `ok` that ends an answer) and each point of it is an
//! assumption, named here once:
//!
//! 1. A command is one line ending in `\r\n`; the console does not echo it.
//! 2. Every answer ends with a line that is exactly `ok`; what stands before it is the answer.
//! 3. `cat <file>` answers with the file's bytes unchanged (line ends included).
//! 4. `config-set sd <key> <value>` writes the value into the file on the SD card and answers
//!    `ok`; a refusal is a line that starts with `error`.
//! 5. `config-get sd <key>` answers one line that holds the key and ends with the value.
//! 6. `M112` stops the machine at once (an emergency halt that needs a reset); the documentation
//!    gives no softer stop Curvyo could name, so Stop is `M112`.
//! 7. No line of the file itself is exactly `ok`; one would end the `cat` answer early and the
//!    backup would be a truncated file.
//!
//! Only our own parsing of these shapes is tested, against recording doubles. No line here moves
//! an axis, heats or starts a job; the one write is `config-set` (the documented setting write).

use std::time::Duration;

use curvyo_connector_core::{SettingKey, SettingText, SettingWrite, same};

/// How long an answer may take: a `cat` of a big config over a slow line, and a `config-set`.
pub const CAT_TIMEOUT: Duration = Duration::from_secs(30);
/// How long a `config-set` or `config-get` may take.
pub const SET_TIMEOUT: Duration = Duration::from_secs(10);
/// The longest answer kept, in bytes (a config is at most 256 KiB, ADR rgmg decision 3).
pub const MAX_ANSWER: usize = 300 * 1024;
/// Stop: the emergency halt.
pub const STOP: &str = "M112\r\n";

/// The `cat` line of the config file (the path was checked by the configuration).
#[must_use]
pub fn cat(path: &str) -> String {
    format!("cat {path}\r\n")
}

/// The `config-set` line of one row; the key and the value are what `SettingKey` and
/// `WriteValue` allow, so no blank, line break or `#` is in either.
#[must_use]
pub fn config_set(key: &str, value: &str) -> String {
    format!("config-set sd {key} {value}\r\n")
}

/// The `config-get` line of one key.
#[must_use]
pub fn config_get(key: &str) -> String {
    format!("config-get sd {key}\r\n")
}

/// The name of a key as the console spells it: the key without its `smoothie:` prefix.
#[must_use]
pub fn console_key(key: &SettingKey) -> String {
    key.as_str()
        .strip_prefix(curvyo_connector_core::SMOOTHIE_PREFIX)
        .unwrap_or_else(|| key.as_str())
        .to_owned()
}

/// Splits answers out of the bytes read: an answer is everything up to a line that is `ok`.
#[derive(Debug, Default)]
pub struct Answers {
    buf: Vec<u8>,
    over: bool,
}

impl Answers {
    /// Takes `bytes`; gives the answer they completed, without its `ok` line, or `None`. `Err`
    /// when more than [`MAX_ANSWER`] bytes came without an `ok`.
    ///
    /// # Errors
    /// The answer is too long to be a config.
    pub fn feed(&mut self, bytes: &[u8]) -> Result<Option<Vec<u8>>, &'static str> {
        if self.over {
            return Err("The answer was too long");
        }
        self.buf.extend_from_slice(bytes);
        let mut from = 0;
        while let Some(at) = self.buf[from..].iter().position(|b| *b == b'\n') {
            let end = from + at;
            let line = &self.buf[from..end];
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            if line == b"ok" {
                let answer = self.buf[..from].to_vec();
                self.buf.drain(..=end);
                return Ok(Some(answer));
            }
            from = end + 1;
        }
        if self.buf.len() > MAX_ANSWER {
            self.over = true;
            self.buf.clear();
            return Err("The answer was too long");
        }
        Ok(None)
    }

    /// Forgets everything read (a new command starts).
    pub fn clear(&mut self) {
        self.buf.clear();
        self.over = false;
    }
}

/// The lines a job run reads: complete lines of the bytes read, without their line ends, none
/// empty. A line that never ends is dropped once it passes [`MAX_ANSWER`].
#[derive(Debug, Default)]
pub struct Lines {
    buf: Vec<u8>,
}

impl Lines {
    /// Takes `bytes`; gives the lines they completed.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<String> {
        self.buf.extend_from_slice(bytes);
        let mut lines = Vec::new();
        while let Some(at) = self.buf.iter().position(|b| *b == b'\n') {
            let raw: Vec<u8> = self.buf.drain(..=at).collect();
            let text = String::from_utf8_lossy(&raw[..at]).trim().to_owned();
            if !text.is_empty() {
                lines.push(text);
            }
        }
        if self.buf.len() > MAX_ANSWER {
            self.buf.clear();
        }
        lines
    }

    /// Forgets what was read.
    pub fn clear(&mut self) {
        self.buf.clear();
    }
}

/// The first line of `answer` that starts with `error`, in the console's words.
#[must_use]
pub fn error_line(answer: &[u8]) -> Option<String> {
    String::from_utf8_lossy(answer)
        .lines()
        .map(str::trim)
        .find(|l| l.to_ascii_lowercase().starts_with("error"))
        .map(|l| l.chars().take(120).collect())
}

/// The value a `config-get` answer gives for `key`: the last word of the line that holds it.
#[must_use]
pub fn value_of(answer: &[u8], key: &str) -> Option<SettingText> {
    String::from_utf8_lossy(answer)
        .lines()
        .find(|l| l.contains(key))
        .and_then(|l| l.split_whitespace().last())
        .and_then(|v| SettingText::new(v.trim_end_matches('.')).ok())
}

/// Whether `answer` says `row`'s value was taken: the read-back equals what was sent.
///
/// # Errors
/// The words of the mismatch or of the missing answer, ending "Write stopped.".
pub fn took(answer: &[u8], row: &SettingWrite) -> Result<(), String> {
    let key = console_key(&row.key);
    match value_of(answer, &key) {
        Some(read) if same(&read, &row.value.as_text()) => Ok(()),
        Some(read) => Err(format!(
            "{key} reads back {read}, sent {}. Write stopped.",
            row.value.as_str()
        )),
        None => Err(format!(
            "{key} gave no answer to config-get. Write stopped."
        )),
    }
}
