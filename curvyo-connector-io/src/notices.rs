//! The lines of the connector's stdout journal, filtered by `log_level` (ADR 0107 decision 8).

use std::sync::mpsc::{SendError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use curvyo_connector_core::{ConnectorConfig, LogLevel, MachineId};

/// The sending end of the notices, one for the connector and one for each of its machines: a line
/// is passed on only when the level shows it. Beside other machines, a machine's line begins with
/// its name.
#[derive(Clone)]
pub(crate) struct Notices {
    outlet: Arc<Mutex<Outlet>>,
    machine: Option<MachineId>,
}

struct Outlet {
    tx: Sender<String>,
    level: LogLevel,
    /// The machines of the configuration.
    names: Vec<(MachineId, String)>,
}

impl Notices {
    pub(crate) fn new(tx: Sender<String>) -> Self {
        let outlet = Outlet {
            tx,
            level: LogLevel::Info,
            names: Vec::new(),
        };
        Self {
            outlet: Arc::new(Mutex::new(outlet)),
            machine: None,
        }
    }

    /// The end of the machine `id`.
    pub(crate) fn of_machine(&self, id: MachineId) -> Self {
        Self {
            outlet: Arc::clone(&self.outlet),
            machine: Some(id),
        }
    }

    fn outlet(&self) -> MutexGuard<'_, Outlet> {
        self.outlet.lock().unwrap_or_else(PoisonError::into_inner)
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
        let outlet = self.outlet();
        if !outlet.level.shows(level) {
            return Ok(());
        }
        let several = outlet.names.len() > 1;
        let named = |id| outlet.names.iter().find(|(of, _)| *of == id);
        match self.machine.filter(|_| several).and_then(named) {
            Some((_, name)) => outlet.tx.send(format!("{name}: {}", line.into())),
            None => outlet.tx.send(line.into()),
        }
    }

    /// Takes the log level and the machines' names of `config`.
    pub(crate) fn follow(&self, config: &ConnectorConfig) {
        let mut outlet = self.outlet();
        outlet.level = config.log_level;
        outlet.names = config
            .machines
            .iter()
            .filter_map(|m| Some((m.id?, m.name.clone())))
            .collect();
    }

    pub(crate) fn level(&self) -> LogLevel {
        self.outlet().level
    }

    /// Ends the notices: the receiver reads what was sent, then its end.
    pub(crate) fn close(&self) {
        self.outlet().tx = channel().0;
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
        let notices = Notices::new(tx);
        notices.outlet().level = level;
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
