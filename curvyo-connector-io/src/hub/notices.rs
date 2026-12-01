//! The lines of the connector's stdout journal, filtered by `log_level` (ADR 0107 decision 8).

use std::sync::mpsc::{SendError, Sender, channel};

use curvyo_connector_core::LogLevel;

/// The sending end of the notices: a line is passed on only when the level shows it.
pub(crate) struct Notices {
    tx: Sender<String>,
    level: LogLevel,
}

impl Notices {
    pub(crate) fn new(tx: Sender<String>) -> Self {
        Self {
            tx,
            level: LogLevel::Info,
        }
    }

    /// A line of level `info`, today's output.
    pub(crate) fn send(&self, line: impl Into<String>) -> Result<(), SendError<String>> {
        self.send_at(LogLevel::Info, line)
    }

    /// A line of `level`; dropped when the connector's level does not show it.
    pub(crate) fn send_at(
        &self,
        level: LogLevel,
        line: impl Into<String>,
    ) -> Result<(), SendError<String>> {
        if self.level.shows(level) {
            self.tx.send(line.into())
        } else {
            Ok(())
        }
    }

    pub(crate) fn set_level(&mut self, level: LogLevel) {
        self.level = level;
    }

    pub(crate) fn level(&self) -> LogLevel {
        self.level
    }

    /// Ends the notices: the receiver reads what was sent, then its end.
    pub(crate) fn close(&mut self) {
        self.tx = channel().0;
    }
}

/// The lines of the controller exchange `debug` shows: `bytes` split into lines, each prefixed
/// with `arrow`; status polls (`?`, `<Idle|...>`) are left out, control bytes are spelled `^X`.
pub(crate) fn exchange_lines(arrow: &str, bytes: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(bytes)
        .split('\n')
        .map(|line| {
            line.chars()
                .filter(|c| *c != '\r')
                .map(|c| {
                    if c.is_control() {
                        format!("^{}", char::from(((c as u8) & 0x1f) | 0x40))
                    } else {
                        c.to_string()
                    }
                })
                .collect::<String>()
        })
        .filter(|line| !line.is_empty() && line != "?" && !line.starts_with('<'))
        .map(|line| format!("Controller {arrow} {line}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(level: LogLevel) -> Vec<String> {
        let (tx, rx) = channel();
        let mut notices = Notices::new(tx);
        notices.set_level(level);
        let _ = notices.send_at(LogLevel::Error, "error");
        let _ = notices.send_at(LogLevel::Warn, "warn");
        let _ = notices.send("info");
        let _ = notices.send_at(LogLevel::Debug, "debug");
        drop(notices);
        rx.iter().collect()
    }

    #[test]
    fn the_exchange_leaves_out_polls_and_spells_control_bytes() {
        let got = exchange_lines(">", b"$H\n?\n\x18");
        assert_eq!(got, ["Controller > $H", "Controller > ^X"]);
        let got = exchange_lines(
            "<",
            b"<Idle|MPos:0,0,0>\r\nok\r\n[MSG:Reset to continue]\r\n",
        );
        assert_eq!(
            got,
            ["Controller < ok", "Controller < [MSG:Reset to continue]"]
        );
    }

    #[test]
    fn each_level_shows_itself_and_what_is_more_severe() {
        assert_eq!(lines(LogLevel::Error), ["error"]);
        assert_eq!(lines(LogLevel::Warn), ["error", "warn"]);
        assert_eq!(lines(LogLevel::Info), ["error", "warn", "info"]);
        assert_eq!(lines(LogLevel::Debug), ["error", "warn", "info", "debug"]);
    }
}
