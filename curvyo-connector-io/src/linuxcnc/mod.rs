//! `LinuxCNC` as a controller kind (ADR rgmg): settings from the INI file on this host, Stop as
//! `set abort`, and a refusal for everything else; the live interface is `rsh.rs`, what it says
//! becomes facts in `status.rs`.

pub mod rsh;
pub mod status;
#[cfg(test)]
mod tests;

use std::time::Duration;

use curvyo_connector_core::STATUS_FRESH;
use curvyo_connector_core::{
    ControllerCommand, ControllerInfo, Dialect, Event, Job, JobMode, SettingKey, SettingsSource,
};

use crate::controller::{Advance, Controller};
use crate::file_settings::FileSettings;
use crate::settings_file::IniStore;

pub use crate::file_settings::{Stamp, backup_dir, utc_stamp};
pub use curvyo_connector_core::NEEDS_ADAPTER;

/// The `LinuxCNC` controller.
pub struct LinuxcncController {
    files: FileSettings,
    link_name: String,
    lines: rsh::Lines,
    facts: status::Facts,
    out: Vec<u8>,
    link_up: bool,
    next_poll: Duration,
    now: Duration,
}

impl LinuxcncController {
    /// A controller on the link `link_name`, with the INI store when `ini` was configured.
    #[must_use]
    pub fn new(link_name: &str, store: Option<IniStore>, stamp: Stamp) -> Self {
        Self {
            files: FileSettings::new(SettingsSource::LinuxcncIni, store, stamp),
            link_name: link_name.to_owned(),
            lines: rsh::Lines::default(),
            facts: status::Facts::default(),
            out: Vec::new(),
            link_up: false,
            next_poll: Duration::ZERO,
            now: Duration::ZERO,
        }
    }

    /// The facts the replies reported.
    #[must_use]
    pub fn facts(&self) -> &status::Facts {
        &self.facts
    }

    /// is not running) the file is written.
    fn write_refusal(&self) -> Option<&'static str> {
        if self.facts.program_active == Some(true) {
            return Some("A program is running");
        }
        if self.facts.machine_on == Some(true) {
            return Some("Switch LinuxCNC off first");
        }
        if self.link_up {
            let fresh = self
                .facts
                .state_at
                .is_some_and(|at| self.now.saturating_sub(at) <= STATUS_FRESH);
            if !fresh || self.facts.machine_on.is_none() || self.facts.program_active.is_none() {
                return Some("LinuxCNC has not reported its state");
            }
        }
        None
    }
}

impl Controller for LinuxcncController {
    fn info(&self) -> Option<ControllerInfo> {
        Some(ControllerInfo {
            name: "LinuxCNC".to_owned(),
            firmware: String::new(),
            dialect: Dialect::Gcode,
            mode: Some(JobMode::Spindle),
            port: Some(self.link_name.clone()),
            baud: None,
            settings: None,
        })
    }

    fn command(
        &mut self,
        command: &ControllerCommand,
        _job: Option<&Job>,
        at: Duration,
    ) -> Vec<Event> {
        self.now = at;
        match command {
            ControllerCommand::ReadSettings => vec![self.files.read()],
            ControllerCommand::WriteSettings { rows, file_base } => {
                let refusal = self.write_refusal();
                self.files.write(rows, file_base.as_ref(), refusal)
            }
            ControllerCommand::Stop => {
                if self.link_up {
                    self.out.extend_from_slice(rsh::ABORT.as_bytes());
                }
                Vec::new()
            }
            // Every other command is refused before it reaches here (S10a-C9); none has a byte.
            _ => Vec::new(),
        }
    }

    fn advance(&mut self, read: &[u8], at: Duration) -> Advance {
        self.now = at;
        for line in self.lines.feed(read) {
            self.facts.take_at(&line, at);
        }
        if self.link_up && at >= self.next_poll {
            for line in status::poll_lines() {
                self.out.extend_from_slice(rsh::get_line(line).as_bytes());
            }
            self.next_poll = at + rsh::POLL_EVERY;
        }
        Advance {
            write: std::mem::take(&mut self.out),
            ..Advance::default()
        }
    }

    fn link(&mut self, up: bool) -> Vec<Event> {
        self.link_up = up;
        self.lines = rsh::Lines::default();
        self.next_poll = Duration::ZERO;
        self.out.clear();
        if up {
            self.out.extend_from_slice(rsh::HELLO.as_bytes());
            self.out.extend_from_slice(rsh::ENABLE.as_bytes());
        } else {
            // What was reported while the link was up is not known any more.
            self.facts = status::Facts::default();
        }
        Vec::new()
    }

    fn stop_only(&self) -> Option<&'static str> {
        Some("LinuxCNC")
    }
}

/// Whether `key` is a key of the INI source (used by the hub's routing and the tests).
#[must_use]
pub fn is_ini_key(key: &SettingKey) -> bool {
    key.kind().source().is_file()
}
