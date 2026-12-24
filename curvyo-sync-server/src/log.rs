//! The server's log sink: one `key=value` line per event, at or above the configured level
//! (yccg-cloud criterion 99, adrs.md §e.4).
//!
//! A line is `time=<RFC 3339 UTC> level=<word> event=<word>` and the event's fields. A value is
//! quoted when it holds a space, a quote, an `=` or nothing; quotes and backslashes are escaped and
//! a line break is written `\n`, so one event is always one line. Callers pass fixed words, counts
//! and the server's own settings; a room id only at [`Level::Debug`]; never a client's address, a
//! secret, a ticket, a code, a session id, a cookie or a received byte.

use std::fmt::Write as _;
use std::io::Write;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

/// How much the log says; each level includes the ones before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Level {
    /// The server cannot do something it should.
    Error,
    /// Something the operator should look at.
    Warn,
    /// The lifecycle: start, settings, providers, shutdown (the default).
    #[default]
    Info,
    /// Also room ids (8 hex) and the paths of failed writes.
    Debug,
}

impl Level {
    /// The words of the setting `log_level`, in order.
    pub const WORDS: [&'static str; 4] = ["error", "warn", "info", "debug"];

    /// The level a word of the setting names.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        match word.trim() {
            "error" => Some(Self::Error),
            "warn" => Some(Self::Warn),
            "info" => Some(Self::Info),
            "debug" => Some(Self::Debug),
            _ => None,
        }
    }

    /// The word of this level.
    #[must_use]
    pub fn word(self) -> &'static str {
        Self::WORDS[self as usize]
    }
}

/// Where log lines go: stdout in the binary, a buffer in tests. Cheap to clone.
#[derive(Clone)]
pub struct Log {
    out: Arc<Mutex<Box<dyn Write + Send>>>,
    level: Level,
}

impl Log {
    /// A log writing to `out` at [`Level::Info`].
    pub fn new(out: impl Write + Send + 'static) -> Self {
        Self {
            out: Arc::new(Mutex::new(Box::new(out))),
            level: Level::Info,
        }
    }

    /// A log writing to the process's stdout (the container's log stream).
    #[must_use]
    pub fn stdout() -> Self {
        Self::new(std::io::stdout())
    }

    /// The same sink, writing the events at `level` and above.
    #[must_use]
    pub fn at(mut self, level: Level) -> Self {
        self.level = level;
        self
    }

    /// Writes one event when its level is enabled. `event` is a fixed word; `fields` are fixed
    /// keys with values that follow the module's rule.
    pub fn event(&self, level: Level, event: &str, fields: &[(&str, &str)]) {
        if level > self.level {
            return;
        }
        let line = line(unix_now(), level, event, fields);
        let mut out = self.out.lock().unwrap_or_else(PoisonError::into_inner);
        // A log that cannot be written must not stop the relay.
        let _ = writeln!(out, "{line}");
        let _ = out.flush();
    }

    /// An event with one field `msg`, the operator's sentence.
    pub fn say(&self, level: Level, event: &str, msg: &str) {
        self.event(level, event, &[("msg", msg)]);
    }

    /// [`Log::say`] at [`Level::Info`].
    pub fn info(&self, event: &str, msg: &str) {
        self.say(Level::Info, event, msg);
    }

    /// [`Log::say`] at [`Level::Warn`].
    pub fn warn(&self, event: &str, msg: &str) {
        self.say(Level::Warn, event, msg);
    }

    /// [`Log::say`] at [`Level::Error`].
    pub fn error(&self, event: &str, msg: &str) {
        self.say(Level::Error, event, msg);
    }
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// One line for Unix second `unix`.
fn line(unix: i64, level: Level, event: &str, fields: &[(&str, &str)]) -> String {
    let time = chrono::DateTime::from_timestamp(unix, 0)
        .unwrap_or_default()
        .format("%Y-%m-%dT%H:%M:%SZ");
    let mut out = format!("time={time} level={} event={}", level.word(), quoted(event));
    for (key, value) in fields {
        let _ = write!(out, " {key}={}", quoted(value));
    }
    out
}

/// A value as written: bare when it is a plain word, else quoted and escaped.
fn quoted(value: &str) -> String {
    let plain = !value.is_empty()
        && !value
            .chars()
            .any(|c| c == ' ' || c == '"' || c == '=' || c == '\\' || c.is_control());
    if plain {
        return value.to_owned();
    }
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{{{:x}}}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Default)]
    struct Buffer(Arc<Mutex<Vec<u8>>>);

    impl Write for Buffer {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_line_is_time_level_event_and_fields() {
        assert_eq!(
            line(
                1_766_498_531,
                Level::Info,
                "listening",
                &[("address", "127.0.0.1:8787")]
            ),
            "time=2025-12-23T14:02:11Z level=info event=listening address=127.0.0.1:8787"
        );
        assert_eq!(
            line(0, Level::Warn, "x", &[("msg", "a \"b\"\nc"), ("n", "")]),
            "time=1970-01-01T00:00:00Z level=warn event=x msg=\"a \\\"b\\\"\\nc\" n=\"\""
        );
    }

    #[test]
    fn a_line_below_the_level_is_not_written() {
        let buffer = Buffer::default();
        for level in [Level::Error, Level::Warn, Level::Info, Level::Debug] {
            let log = Log::new(buffer.clone()).at(level);
            log.error("e", "one");
            log.warn("w", "two");
            log.info("i", "three");
            log.event(Level::Debug, "d", &[("room", "3fa9c2d1")]);
        }
        let text = String::from_utf8(buffer.0.lock().unwrap().clone()).unwrap();
        let count = |event: &str| text.matches(&format!(" event={event} ")).count();
        assert_eq!(
            [count("e"), count("w"), count("i"), count("d")],
            [4, 3, 2, 1]
        );
    }

    #[test]
    fn the_level_words_parse() {
        for word in Level::WORDS {
            assert_eq!(Level::parse(word).unwrap().word(), word);
        }
        assert_eq!(Level::parse("verbose"), None);
        assert_eq!(Level::default(), Level::Info);
    }
}
