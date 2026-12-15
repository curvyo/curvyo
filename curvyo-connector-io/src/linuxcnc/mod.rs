//! `LinuxCNC` as a controller kind (ADR rgmg): settings from the INI file on this host, Stop as
//! `set abort`, and a refusal for everything else; the live interface is `rsh.rs`, what it says
//! becomes facts in `status.rs`.

pub mod rsh;
pub mod status;
#[cfg(test)]
mod tests;

use std::time::Duration;

use curvyo_connector_core::STATUS_FRESH;
use curvyo_connector_core::ini::IniDoc;
use curvyo_connector_core::{
    ControllerCommand, ControllerInfo, Dialect, ErrorCode, Event, Job, JobMode, SettingKey,
    SettingsTable, WriteOutcome,
};

use crate::controller::{Advance, Controller};
use crate::settings_file::{FileError, IniStore};

pub use curvyo_connector_core::NEEDS_ADAPTER;

/// The stamp of a backup's name, from the injected clock.
pub type Stamp = Box<dyn Fn() -> String + Send>;

/// The `LinuxCNC` controller.
pub struct LinuxcncController {
    store: Option<IniStore>,
    stamp: Stamp,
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
            store,
            stamp,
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

    fn read_settings(&self) -> Event {
        let Some(store) = &self.store else {
            return Event::FileSettingsRead {
                table: SettingsTable::default(),
                file: None,
                cause: Some(NEEDS_ADAPTER.to_owned()),
            };
        };
        match store.read() {
            Ok(file) => {
                let table = IniDoc::parse(&file.text).rows();
                let cause = table
                    .is_empty()
                    .then(|| format!("{} has no settings in it.", base_name(&file.path)));
                Event::FileSettingsRead {
                    table,
                    file: Some(file),
                    cause,
                }
            }
            Err(e) => Event::FileSettingsRead {
                table: SettingsTable::default(),
                file: None,
                cause: Some(e.to_string()),
            },
        }
    }

    /// Why the file is not written now, from what the machine reported; `None` when it may be.
    /// Cautious (S10a-C6, Proposal): a machine that is on or a program that runs refuses; while
    /// the link to `linuxcncrsh` is up a machine that has not reported its state, or not within
    /// the status deadline, refuses too ("on" cannot be excluded); with the link down (`LinuxCNC`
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

    fn write_settings(
        &self,
        rows: &[curvyo_connector_core::SettingWrite],
        base: Option<&curvyo_connector_core::ini::FileHash>,
    ) -> Vec<Event> {
        let failed = |text: String| {
            vec![Event::SettingsWriteFailed {
                code: ErrorCode::WrongState,
                text,
            }]
        };
        let Some(store) = &self.store else {
            return vec![Event::SettingsWriteFailed {
                code: ErrorCode::NotAvailable,
                text: NEEDS_ADAPTER.to_owned(),
            }];
        };
        if let Some(why) = self.write_refusal() {
            return failed(format!("Settings are not written now: {why}."));
        }
        if base.is_none() {
            // The staleness check is not optional for a file.
            return failed("Settings are not written now: The file was not read first.".to_owned());
        }
        match store.write(rows, base, &(self.stamp)()) {
            Ok(written) => {
                let table = IniDoc::parse(&written.file.text).rows();
                let mut events = Vec::new();
                if let Some(backup) = &written.backup {
                    for (key, old, new) in written.taken {
                        events.push(Event::FileSettingLogged {
                            key,
                            old,
                            new,
                            file: written.file.path.clone(),
                            backup: backup.to_string_lossy().into_owned(),
                        });
                    }
                }
                events.push(Event::FileSettingsWritten {
                    results: written.results,
                    table,
                    file: Some(written.file),
                });
                events
            }
            Err(FileError::Changed(_)) => {
                // The file counterpart of fv64's `base`: every row is `Changed`, the new text goes along.
                let file = store.read().ok();
                let table = file
                    .as_ref()
                    .map_or_else(SettingsTable::default, |f| IniDoc::parse(&f.text).rows());
                let results = rows
                    .iter()
                    .map(|row| curvyo_connector_core::SettingResult {
                        key: row.key.clone(),
                        outcome: WriteOutcome::Changed,
                    })
                    .collect();
                vec![Event::FileSettingsWritten {
                    results,
                    table,
                    file,
                }]
            }
            Err(e) => failed(e.to_string()),
        }
    }
}

fn base_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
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
            ControllerCommand::ReadSettings => vec![self.read_settings()],
            ControllerCommand::WriteSettings { rows, file_base } => {
                self.write_settings(rows, file_base.as_ref())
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

    fn link(&mut self, up: bool) {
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

/// The folder of a machine's backups: `<state>/backups/<machine>`, the machine's name made safe
/// for a file name.
#[must_use]
pub fn backup_dir(state_dir: &std::path::Path, machine: &str) -> std::path::PathBuf {
    let safe: String = machine
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let safe = if safe.is_empty() || safe.chars().all(|c| c == '.') {
        "machine".to_owned()
    } else {
        safe
    };
    state_dir.join("backups").join(safe)
}

/// The real clock's stamp, UTC, as a file name wants it: `20261215T101530Z`.
pub fn utc_stamp() -> Stamp {
    Box::new(|| {
        let now = time::OffsetDateTime::now_utc();
        format!(
            "{:04}{:02}{:02}T{:02}{:02}{:02}Z",
            now.year(),
            u8::from(now.month()),
            now.day(),
            now.hour(),
            now.minute(),
            now.second()
        )
    })
}
