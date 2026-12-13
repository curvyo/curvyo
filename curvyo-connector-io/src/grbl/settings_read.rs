//! The controller's answer to a `$$` the app asked for (`specs/0174` J15): one read in flight,
//! fresh every time, ended by its `ok`, an `error:<n>`, the limit, a reset, an alarm or a lost
//! link. The restart's own `$$` is `restart.rs`.

use std::time::Duration;

use curvyo_connector_core::Event;

use crate::grbl::controller::GrblController;
use crate::grbl::home::Owed;
use crate::grbl::restart::SETTINGS_LINE;
use crate::grbl::settings::Settings;
use crate::grbl::texts;

/// A read waits for its `ok` this long.
const LIMIT: Duration = Duration::from_secs(5);

/// A read in flight.
#[derive(Debug, Clone)]
pub(super) struct Read {
    fresh: Settings,
    deadline: Duration,
}

impl Read {
    /// Takes one `$<n>=<value>` line of the answer.
    pub(super) fn set(&mut self, number: u16, value: &str) {
        self.fresh.set(number, value);
    }
}

impl GrblController {
    /// `ControllerCommand::ReadSettings`: refused with nothing written unless the controller
    /// stands Idle or in Alarm with nothing of the connector's own in flight.
    pub(super) fn read_settings(&mut self) {
        let busy = self.stream.is_some()
            || self.stop.is_some()
            || self.jog.is_some()
            || self.pulse.is_some()
            || self.recheck.is_some()
            || self.read.is_some()
            || self.write.is_some()
            || self.home_in_flight();
        if busy || !matches!(self.state.as_str(), "Idle" | "Alarm") {
            let word = if self.state.is_empty() {
                "unknown"
            } else {
                &self.state
            };
            self.events
                .push(Event::SettingsRefused(format!("Controller state: {word}")));
            return;
        }
        self.start_read();
    }

    /// Sends `$$` and waits for its answer.
    pub(super) fn start_read(&mut self) {
        self.out.extend_from_slice(SETTINGS_LINE);
        self.owed.push_back(Owed::Settings);
        self.read = Some(Read {
            fresh: Settings::default(),
            deadline: self.now + LIMIT,
        });
    }

    /// The owed `ok` or `error:<n>` of the read's `$$` arrived.
    pub(super) fn on_read_answer(&mut self, code: Option<u16>) {
        let Some(read) = self.read.as_ref() else {
            return;
        };
        let result = match code {
            Some(code) => Err(texts::read_error(code)),
            None if read.fresh.is_empty() => Err(texts::READ_EMPTY.to_owned()),
            None => Ok(read.fresh.clone()),
        };
        self.end_read(result);
    }

    /// Ends the read in flight, if any: the cache is replaced only by a good answer.
    pub(super) fn end_read(&mut self, result: Result<Settings, String>) {
        if self.read.take().is_none() {
            return;
        }
        if self.write.is_some() {
            return self.write_read_ended(result);
        }
        match result {
            Ok(fresh) => {
                self.take_settings(fresh);
                self.events.push(Event::SettingsRead(
                    self.settings.to_wire(),
                    self.settings.to_table(),
                ));
            }
            Err(sentence) => self.events.push(Event::SettingsNotRead(sentence)),
        }
    }

    /// The limit of the read passed.
    pub(super) fn read_time(&mut self, at: Duration) {
        if self.read.as_ref().is_some_and(|r| at >= r.deadline) {
            self.end_read(Err(texts::READ_TIMEOUT.to_owned()));
        }
    }
}
