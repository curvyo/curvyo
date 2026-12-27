//! `LinuxCNC` as a controller kind (ADR rgmg, `specs/bkdk` slice 1): the INI file on this host is its
//! settings, `linuxcncrsh` its link (`rsh.rs`), what that says its facts (`status.rs`), a job a
//! file run (`run.rs`); every motion is refused.

pub mod pin;
pub mod rsh;
mod run;
mod run_file;
pub mod status;
#[cfg(test)]
mod tests;
mod travel;

use std::path::PathBuf;
use std::time::Duration;

use curvyo_connector_core::STATUS_FRESH;
use curvyo_connector_core::canonical::{CanonicalFacts, Family, dialect_keys};
use curvyo_connector_core::{
    ControllerCommand, ControllerInfo, Dialect, ErrorCode, Event, Job, JobMode, Millimetres,
    SettingKey, SettingsSource,
};

use crate::controller::{Advance, Controller};
use crate::file_settings::FileSettings;
use crate::settings_file::{FileSystem, IniStore};

pub use crate::file_settings::{Stamp, backup_dir, utc_stamp};
pub use curvyo_connector_core::NEEDS_ADAPTER;
pub use run_file::EXTENSION;

/// The words of a job message on a connector that is not on the `LinuxCNC` host (ADR 3vpj
/// decision 9; adrs C18).
pub const JOBS_NEED_ADAPTER: &str = "Jobs need the Curvyo adapter on the LinuxCNC host";

/// The `LinuxCNC` controller.
#[allow(clippy::struct_excessive_bools)] // independent facts of one link, not a state machine
pub struct LinuxcncController {
    files: FileSettings,
    link_name: String,
    lines: rsh::Lines,
    facts: status::Facts,
    out: Vec<u8>,
    link_up: bool,
    next_poll: Duration,
    now: Duration,
    has_ini: bool,
    runs: Option<run_file::Runs>,
    run: Option<run::Run>,
    word: Option<&'static str>,
    alarm: Option<&'static str>,
    position: Option<([f64; 3], [f64; 3])>,
    homed: bool,
    notices: Vec<String>,
    pin_said: bool,
    told_tool: Option<i64>,
}

impl LinuxcncController {
    /// A controller on the link `link_name`, with the INI store when `ini` was configured.
    #[must_use]
    pub fn new(link_name: &str, store: Option<IniStore>, stamp: Stamp) -> Self {
        Self {
            has_ini: store.is_some(),
            files: FileSettings::new(SettingsSource::LinuxcncIni, store, stamp),
            link_name: link_name.to_owned(),
            lines: rsh::Lines::default(),
            facts: status::Facts::default(),
            out: Vec::new(),
            link_up: false,
            next_poll: Duration::ZERO,
            now: Duration::ZERO,
            runs: None,
            run: None,
            word: None,
            alarm: None,
            position: None,
            homed: false,
            notices: Vec::new(),
            pin_said: false,
            told_tool: None,
        }
    }

    /// Jobs run from files this controller writes in `dir` through `fs`; the folder is made when
    /// the first job starts. Without it no job runs.
    #[must_use]
    pub fn with_runs(mut self, dir: PathBuf, fs: Box<dyn FileSystem>) -> Self {
        self.runs = Some(run_file::Runs::new(dir, fs));
        self
    }

    /// The facts the replies reported.
    #[must_use]
    pub fn facts(&self) -> &status::Facts {
        &self.facts
    }

    /// Why the INI is not written now: a program runs, the machine is on, or the state is unknown.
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

    fn write_lines(&mut self, lines: &[String]) {
        for line in lines {
            self.out.extend_from_slice(rsh::get_line(line).as_bytes());
        }
    }

    /// A run begins at `at` for `job`, from the whole text or from `from` with the `entry` lines
    /// before it (Continue): the file is written first, then the verify-before-run sequence.
    fn begin(
        &mut self,
        job: Option<&Job>,
        from: Option<(u32, &[String])>,
        at: Duration,
    ) -> Vec<Event> {
        let refuse = |text: &str| {
            vec![Event::StartRefused {
                text: text.to_owned(),
            }]
        };
        let Some(job) = job else {
            return refuse("No job to run");
        };
        if !self.link_up {
            return refuse(run::LINK_LOST);
        }
        let Some(runs) = self.runs.as_mut() else {
            return refuse(JOBS_NEED_ADAPTER);
        };
        let (path, map) = match runs.write(job, from) {
            Ok(written) => written,
            Err(why) => return refuse(&why),
        };
        let (run, out) = run::Run::begin(path, map, at);
        let run = run.with_m6_lines(run_file::m6_lines(&job.text));
        self.pin_said = false;
        self.run = Some(run);
        self.write_lines(&out.write);
        out.events
    }

    /// What a turn of the run gave: its lines out, its events back, a lost control remembered.
    fn take(&mut self, out: run::Out) -> Vec<Event> {
        self.write_lines(&out.write);
        if let Some(word) = out.alarm {
            self.alarm = Some(word);
        }
        if self.run.as_ref().is_some_and(run::Run::is_over) {
            self.run = None;
        }
        out.events
    }

    /// The events the facts add: the controller's word, an alarm that cleared, the head's place,
    /// the homed state.
    fn facts_events(&mut self, events: &mut Vec<Event>) {
        let word = if self.facts.estop == Some(true) {
            Some("E-stop")
        } else if self.facts.machine_on == Some(false) {
            Some("Machine off")
        } else {
            None
        };
        if word != self.word {
            self.word = word;
            events.push(Event::ControllerWord(word.map(str::to_owned)));
        }
        if self.alarm.is_some()
            && self.facts.estop == Some(false)
            && self.facts.machine_on == Some(true)
        {
            self.alarm = None;
            events.push(Event::AlarmCleared);
            // The alarm took the job machine's homed flag: the joints say it again below.
            self.homed = false;
        }
        if self.facts.tool != self.told_tool {
            self.told_tool = self.facts.tool;
            events.push(Event::ControllerTool(self.told_tool));
        }
        let position = self.facts.machine_position();
        if position != self.position
            && let Some((machine, offset)) = position
        {
            events.push(Event::MachinePosition {
                machine: Some(machine.map(Millimetres)),
                offset: Some(offset.map(Millimetres)),
            });
        }
        self.position = position;
        // Homed is a level: told when the joints say YES, and again when one says NO.
        match self.facts.all_homed() {
            Some(true) if !self.homed => {
                self.homed = true;
                events.push(Event::Homed);
            }
            Some(false) if self.homed => {
                self.homed = false;
                events.push(Event::NotHomed);
            }
            _ => {}
        }
    }
}

impl Controller for LinuxcncController {
    fn info(&self) -> Option<ControllerInfo> {
        Some(ControllerInfo {
            // Present and empty: the connector takes no job until the adapter is set up (the app
            // greys Send with the adapter words, UX 1.3).
            dialect_keys: Some(if self.job_refusal().is_some() {
                Vec::new()
            } else {
                dialect_keys(Family::LinuxCnc)
            }),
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
        job: Option<&Job>,
        at: Duration,
    ) -> Vec<Event> {
        self.now = at;
        match command {
            ControllerCommand::SetPin { line } => crate::controller::pin_refused(line, "LinuxCNC"),
            ControllerCommand::ReadSettings => vec![self.files.read()],
            ControllerCommand::WriteSettings { rows, file_base } => {
                let refusal = self.write_refusal();
                self.files.write(rows, file_base.as_ref(), refusal)
            }
            ControllerCommand::Start { .. } => self.begin(job, None, at),
            ControllerCommand::StartAt {
                from_line, entry, ..
            } => self.begin(job, Some((*from_line, entry.as_slice())), at),
            ControllerCommand::Pause => self
                .run
                .as_ref()
                .map(run::Run::pause)
                .map_or_else(Vec::new, |out| self.take(out)),
            ControllerCommand::Resume => self
                .run
                .as_ref()
                .map(run::Run::resume)
                .map_or_else(Vec::new, |out| self.take(out)),
            ControllerCommand::Stop => {
                if let Some(run) = self.run.as_mut() {
                    let out = run.abort();
                    return self.take(out);
                }
                // No run of ours: an abort for a program somebody else started (S10a-C9).
                if self.link_up {
                    self.out.extend_from_slice(rsh::ABORT.as_bytes());
                }
                Vec::new()
            }
            // Every other command is refused before it reaches here (S1-C27); none has a byte.
            _ => Vec::new(),
        }
    }

    fn advance(&mut self, read: &[u8], at: Duration) -> Advance {
        self.now = at;
        let mut events = Vec::new();
        for line in self.lines.feed(read) {
            self.facts.take_at(&line, at);
            let reply = rsh::Reply::parse(&line);
            if let Some(run) = self.run.as_mut() {
                let out = run.take(&reply, at);
                events.extend(self.take(out));
            }
        }
        if let Some(run) = self.run.as_mut() {
            let out = run.tick(at);
            events.extend(self.take(out));
        } else if self.link_up && at >= self.next_poll {
            for line in status::poll_lines() {
                self.out.extend_from_slice(rsh::get_line(line).as_bytes());
            }
            self.next_poll = at + rsh::POLL_EVERY;
        }
        if self.link_up {
            self.facts_events(&mut events);
        }
        Advance {
            events,
            write: std::mem::take(&mut self.out),
            notices: std::mem::take(&mut self.notices),
            ..Advance::default()
        }
    }

    fn link(&mut self, up: bool) -> Vec<Event> {
        self.link_up = up;
        self.lines = rsh::Lines::default();
        self.next_poll = Duration::ZERO;
        self.out.clear();
        let mut events = Vec::new();
        if let Some(mut run) = self.run.take() {
            events.extend(run.lost(self.now));
        }
        if up {
            self.out.extend_from_slice(rsh::HELLO.as_bytes());
            self.out.extend_from_slice(rsh::ENABLE.as_bytes());
            self.out.extend_from_slice(rsh::VERBOSE.as_bytes());
            events.push(Event::ControllerFacts(CanonicalFacts {
                family: Family::LinuxCnc,
                s_max: None,
            }));
            // The INI's limits name the Z top a continue retracts to.
            events.push(Event::Travel(
                self.files.text().and_then(|text| travel::travel_box(&text)),
            ));
            // `get program_line` is the executing line: a restart goes back one motion line.
            events.push(Event::Planner { blocks: 1 });
        } else {
            // What was reported while the link was up is not known any more.
            self.facts = status::Facts::default();
            self.told_tool = None;
            self.position = None;
            self.homed = false;
            if self.word.take().is_some() {
                events.push(Event::ControllerWord(None));
            }
        }
        events
    }

    fn stop_only(&self) -> Option<&'static str> {
        Some("LinuxCNC")
    }

    fn takes_jobs(&self) -> bool {
        true
    }

    fn job_refusal(&self) -> Option<&'static str> {
        (!self.has_ini || self.runs.is_none()).then_some(JOBS_NEED_ADAPTER)
    }

    fn start_refusal(&self, at: Duration) -> Option<(ErrorCode, String)> {
        let fresh = self
            .facts
            .state_at
            .is_some_and(|seen| at.saturating_sub(seen) <= STATUS_FRESH);
        let off = self.facts.estop == Some(true) || self.facts.machine_on == Some(false);
        if !(self.link_up && fresh) {
            return None;
        }
        // Another session's program runs: `set open` would replace it under the operator's eyes.
        if off {
            Some((ErrorCode::WrongState, run::OFF.to_owned()))
        } else if self.facts.program_active == Some(true) && self.run.is_none() {
            Some((ErrorCode::WrongState, "A program is running".to_owned()))
        } else {
            None
        }
    }

    fn wants_pin(&self) -> bool {
        self.run.as_ref().is_some_and(run::Run::is_running)
    }

    fn sample_pin(&mut self, value: Option<bool>) -> Vec<Event> {
        let Some(run) = self.run.as_mut() else {
            return Vec::new();
        };
        if value.is_none() && !self.pin_said {
            self.pin_said = true;
            self.notices.push(
                "halcmd gave no answer: the tool-change wait of the job is not shown".to_owned(),
            );
        }
        run.pin(value, self.now)
    }
}

/// Whether `key` is a key of the INI source (used by the hub's routing and the tests).
#[must_use]
pub fn is_ini_key(key: &SettingKey) -> bool {
    key.kind().source().is_file()
}
