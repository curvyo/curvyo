//! A Duet / `RepRapFirmware` as a controller kind (ADR xc9v decision 3, slice 10c; jobs from
//! `specs/bkdk` slice 3, ADR fmbs): the settings are the `config.g` file the connector reaches at
//! the configured path (the virtual SD of an SBC such as `/opt/dsf/sd/sys/config.g`, or a mounted
//! card or share), through the same protocol as `LinuxCNC`'s INI (`settings_file.rs`: hash check,
//! verified backup, atomic replace, never any other file). A standalone board whose `config.g` is
//! reachable only through its HTTP file interface is **not built**.
//!
//! A job is uploaded over the board's web interface, read back, started with `M32` and polled
//! through the object model (`run.rs`, driven from `jobs.rs`, over the session client of
//! `client.rs`); every motion message but Pause, Resume, Stop and the job's own is refused
//! before it reaches here (S3j-C10). Settings and a job never touch the same link request.

mod client;
mod http;
mod jobs;
mod response;
mod run;
#[cfg(test)]
mod run_tests;
#[cfg(test)]
mod tests;

use std::time::Duration;

use curvyo_connector_core::canonical::{Family, dialect_keys};
use curvyo_connector_core::{
    ControllerCommand, ControllerInfo, Dialect, Event, Job, JobMode, Millimetres, SettingsSource,
    TravelBox,
};

use crate::controller::{Advance, Controller};
use crate::file_settings::{FileSettings, Stamp};
use crate::settings_file::IniStore;
use client::Client;

/// Who asked the request in flight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Owner {
    Run,
    Facts,
    Stop,
}

/// The Duet controller.
pub struct DuetController {
    files: FileSettings,
    link_name: String,
    client: Client,
    link_up: bool,
    now: Duration,
    /// The job in flight, if any (`jobs.rs`).
    run: Option<run::Run>,
    owner: Option<Owner>,
    /// A Stop with no job of ours: `M112` goes out when the client is free.
    stop_pending: u32,
    /// The facts a link-up tells were told; a lost link asks to tell them again.
    told_facts: bool,
    /// What `move.axes` said last.
    homed: Option<bool>,
    travel: Option<TravelBox>,
    position: Option<([Millimetres; 3], [Millimetres; 3])>,
    next_axes: Duration,
}

impl DuetController {
    /// A controller on the link `link_name` to `host`, with the `config.g` store when a path
    /// was configured.
    #[must_use]
    pub fn new(link_name: &str, host: &str, store: Option<IniStore>, stamp: Stamp) -> Self {
        Self {
            files: FileSettings::new(SettingsSource::DuetConfigG, store, stamp),
            link_name: link_name.to_owned(),
            client: Client::new(host),
            link_up: false,
            now: Duration::ZERO,
            run: None,
            owner: None,
            stop_pending: 0,
            told_facts: false,
            homed: None,
            travel: None,
            position: None,
            next_axes: Duration::ZERO,
        }
    }
}

impl Controller for DuetController {
    fn info(&self) -> Option<ControllerInfo> {
        Some(ControllerInfo {
            dialect_keys: Some(dialect_keys(Family::Duet)),
            name: "Duet".to_owned(),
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
        job: Option<&Job>,
        at: Duration,
    ) -> Vec<Event> {
        self.now = at;
        match command {
            ControllerCommand::SetPin { line } => crate::controller::pin_refused(line, "A Duet"),
            ControllerCommand::ReadSettings => vec![self.files.read()],
            ControllerCommand::WriteSettings { rows, file_base } => {
                let refusal = self.run.is_some().then_some(jobs::BUSY_JOB);
                self.files.write(rows, file_base.as_ref(), refusal)
            }
            ControllerCommand::Start { .. } => self.begin(job, None, at),
            ControllerCommand::StartAt {
                from_line, entry, ..
            } => self.begin(job, Some((*from_line, entry.as_slice())), at),
            ControllerCommand::Pause => self.with_run(run::Run::pause),
            ControllerCommand::Resume => {
                if let Some(run) = self.run.as_mut() {
                    run.resume();
                }
                Vec::new()
            }
            ControllerCommand::Stop => self.stop(at),
            // Every other command is refused before it reaches here (S3j-C10); none has a byte.
            _ => Vec::new(),
        }
    }

    fn advance(&mut self, read: &[u8], at: Duration) -> Advance {
        self.now = at;
        let events = self.turn(read, at);
        Advance {
            events,
            write: self.client.bytes_out(),
            reopen: self.client.take_close(),
            ..Advance::default()
        }
    }

    fn link(&mut self, up: bool) -> Vec<Event> {
        self.link_up = up;
        let at = self.now;
        let mut events = self
            .client
            .link(up, at)
            .map(|got| self.route(got, at))
            .unwrap_or_default();
        if up {
            events.extend(self.facts_at_link_up());
        } else {
            self.stop_pending = 0;
            self.told_facts = false;
        }
        events
    }

    fn board_closed(&mut self) -> bool {
        self.client.board_closed()
    }

    fn takes_jobs(&self) -> bool {
        true
    }

    /// A held job that never started has nothing on the board to stop (S3j-C12).
    fn abort_held(&mut self, _at: Duration) {}

    fn stop_only(&self) -> Option<&'static str> {
        Some("Duet")
    }
}
