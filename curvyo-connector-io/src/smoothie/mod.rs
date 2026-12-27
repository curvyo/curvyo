//! Smoothieware as a controller kind (ADR xc9v decision 2, slice 10b): the settings are its
//! `config` file, read over the console with `cat` and written per key with `config-set` and a
//! `config-get` read-back; from `specs/bkdk` slice 3 it also takes jobs and their Pause, Resume and
//! Stop (below), and every other motion message is refused before it reaches here (S10a-C9's gate).
//!
//! A write is a dialogue in steps, driven by the answers `advance` is given: read the file again
//! and compare its hash with the sender's base (a changed file writes nothing), keep a verified
//! backup of the bytes just read on this host, then one `config-set` and one `config-get` per
//! changed key, stopping at the first error or mismatch, and a last read of the file. The words
//! of the console are in `console.rs` and **unverified** until the machine simulator (issue 58).
//!
//! A job (`specs/bkdk` slice 3) is streamed one line at a time on the same link (`stream.rs`,
//! `job.rs`, driven from `jobs.rs`); settings and a job are never in flight together.

pub mod console;
mod job;
#[cfg(test)]
mod job_tests;
mod jobs;
mod stream;
#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::time::Duration;

use curvyo_connector_core::canonical::{Family, dialect_keys};
use curvyo_connector_core::ini::{FileHash, MAX_INI_BYTES, SettingsFile};
use curvyo_connector_core::{
    ControllerCommand, ControllerInfo, Dialect, ErrorCode, Event, Job, JobMode, Millimetres,
    SettingKey, SettingResult, SettingText, SettingWrite, SettingsSource, SettingsTable,
    WriteOutcome, apply_for, parse_for, rows_for,
};

use crate::controller::{Advance, Controller};
use crate::file_settings::{Stamp, changed_results};
use crate::settings_file::{FileError, FileSystem, hash_of, judge, keep_backup};
use console::Answers;

const SOURCE: SettingsSource = SettingsSource::SmoothieConfig;

/// A write in progress, after its backup.
struct Run {
    /// The rows to put, in order.
    rows: Vec<SettingWrite>,
    /// The results so far, one per requested row.
    results: Vec<SettingResult>,
    /// The file as it was before the first key.
    before: SettingsFile,
    /// Where its backup is.
    backup: PathBuf,
    /// The rows taken: key, old, new.
    taken: Vec<(SettingKey, SettingText, SettingText)>,
    /// The index of the row in flight.
    at: usize,
}

/// What the console is answering now.
enum Step {
    /// Nothing is in flight.
    Idle,
    /// A `cat` for a read.
    Read,
    /// A `cat` before a write: the rows and the base hash.
    Base(Vec<SettingWrite>, FileHash),
    /// A `config-set` of the row in flight.
    Set(Run),
    /// The `config-get` of the row in flight.
    Get(Run),
    /// The last `cat` after a write.
    After(Run),
}

/// The Smoothieware controller.
pub struct SmoothieController {
    link_name: String,
    config_file: String,
    fs: Box<dyn FileSystem>,
    backups: PathBuf,
    stamp: Stamp,
    answers: Answers,
    step: Step,
    out: Vec<u8>,
    link_up: bool,
    since: Duration,
    now: Duration,
    /// The job in flight, if any (`jobs.rs`).
    run: Option<job::Run>,
    /// The lines the board printed, for a job.
    lines: console::Lines,
    /// What a halting Stop left in flight is ignored until this time.
    quiet_until: Duration,
    /// The board halted a job (`!!`): it is asked until it is not in `Alarm` any more.
    alarmed: bool,
    next_alarm_poll: Duration,
    /// The last machine and work position a `?` report gave.
    told_position: Option<([Millimetres; 3], [Millimetres; 3])>,
}

fn file_of(path: &str, bytes: &[u8]) -> Result<SettingsFile, FileError> {
    let name = crate::file_settings::base_name(path).to_owned();
    if bytes.len() > MAX_INI_BYTES {
        return Err(FileError::TooLarge(name, MAX_INI_BYTES / 1024));
    }
    let text = String::from_utf8(bytes.to_vec()).map_err(|_| FileError::NotText(name))?;
    Ok(SettingsFile {
        path: path.to_owned(),
        text,
        hash: hash_of(bytes),
    })
}

impl SmoothieController {
    /// A controller on the link `link_name`, whose config the console names `config_file`; the
    /// backups of what is replaced go to `backups`, named by `stamp`.
    #[must_use]
    pub fn new(
        link_name: &str,
        config_file: &str,
        fs: Box<dyn FileSystem>,
        backups: PathBuf,
        stamp: Stamp,
    ) -> Self {
        Self {
            link_name: link_name.to_owned(),
            config_file: config_file.to_owned(),
            fs,
            backups,
            stamp,
            answers: Answers::default(),
            step: Step::Idle,
            out: Vec::new(),
            link_up: false,
            since: Duration::ZERO,
            now: Duration::ZERO,
            run: None,
            lines: console::Lines::default(),
            quiet_until: Duration::ZERO,
            alarmed: false,
            next_alarm_poll: Duration::ZERO,
            told_position: None,
        }
    }

    fn send(&mut self, line: &str) {
        self.answers.clear();
        self.out.extend_from_slice(line.as_bytes());
        self.since = self.now;
    }

    fn read_failed(cause: String) -> Event {
        Event::FileSettingsRead {
            source: SOURCE,
            table: SettingsTable::default(),
            file: None,
            cause: Some(cause),
            notes: Vec::new(),
        }
    }

    fn write_failed(code: ErrorCode, text: String) -> Event {
        Event::SettingsWriteFailed { code, text }
    }

    /// The answer of the `cat` of a read.
    fn took_read(&self, answer: &[u8]) -> Event {
        match file_of(&self.config_file, answer) {
            Ok(file) => {
                let table = rows_for(SOURCE, &file.text);
                let cause = table
                    .is_empty()
                    .then(|| format!("{} has no settings in it.", self.name()));
                Event::FileSettingsRead {
                    source: SOURCE,
                    table,
                    file: Some(file),
                    cause,
                    notes: Vec::new(),
                }
            }
            Err(e) => Self::read_failed(e.to_string()),
        }
    }

    fn name(&self) -> &str {
        crate::file_settings::base_name(&self.config_file)
    }

    /// A write's first answer: the file now. Compare, judge, back up, start the keys.
    fn took_base(&mut self, answer: &[u8], rows: &[SettingWrite], base: &FileHash) -> Vec<Event> {
        let file = match file_of(&self.config_file, answer) {
            Ok(file) => file,
            Err(e) => return vec![Self::write_failed(ErrorCode::WrongState, e.to_string())],
        };
        let table = rows_for(SOURCE, &file.text);
        if file.hash != *base {
            return vec![Event::FileSettingsWritten {
                results: changed_results(rows.iter().map(|r| &r.key)),
                table,
                file: Some(file),
            }];
        }
        let doc = parse_for(SOURCE, &file.text);
        let (results, open) = judge(&doc, &table, rows);
        if open.is_empty() {
            return vec![Event::FileSettingsWritten {
                results,
                table,
                file: Some(file),
            }];
        }
        if let Err(e) = apply_for(SOURCE, &file.text, &open) {
            return vec![Self::write_failed(ErrorCode::WrongState, e.to_string())];
        }
        let backup = match keep_backup(
            self.fs.as_ref(),
            &self.backups,
            self.name(),
            answer,
            &(self.stamp)(),
        ) {
            Ok(path) => path,
            Err(e) => return vec![Self::write_failed(ErrorCode::WrongState, e.to_string())],
        };
        let run = Run {
            rows: open,
            results,
            before: file,
            backup,
            taken: Vec::new(),
            at: 0,
        };
        self.set_next(run)
    }

    /// Sends the `config-set` of the row in flight.
    fn set_next(&mut self, run: Run) -> Vec<Event> {
        let row = &run.rows[run.at];
        let line = console::config_set(&console::console_key(&row.key), row.value.as_str());
        self.send(&line);
        self.step = Step::Set(run);
        Vec::new()
    }

    /// The write ends here: the rows not sent are `NotSent`, the failure is the stopped row's.
    fn stop(&mut self, mut run: Run, why: &str) -> Vec<Event> {
        let stopped = run.rows[run.at].key.clone();
        for result in &mut run.results {
            if result.key == stopped {
                result.outcome = WriteOutcome::Refused {
                    text: format!(
                        "{why} Backup: {}",
                        run.backup
                            .file_name()
                            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
                    ),
                };
            } else if matches!(result.outcome, WriteOutcome::Written)
                && !run.taken.iter().any(|(k, _, _)| *k == result.key)
            {
                result.outcome = WriteOutcome::NotSent;
            }
        }
        self.finish(run, None)
    }

    /// The events at the end of a write: one log line per taken key, then the result.
    fn finish(&mut self, run: Run, after: Option<SettingsFile>) -> Vec<Event> {
        let mut events = Vec::new();
        let backup = run.backup.to_string_lossy().into_owned();
        let mut table = rows_for(SOURCE, &run.before.text);
        for (key, old, new) in &run.taken {
            table.insert(key.clone(), new.clone());
            events.push(Event::FileSettingLogged {
                key: key.clone(),
                old: old.clone(),
                new: new.clone(),
                file: self.config_file.clone(),
                backup: backup.clone(),
            });
        }
        let table = after.as_ref().map_or(table, |f| rows_for(SOURCE, &f.text));
        events.push(Event::FileSettingsWritten {
            results: run.results,
            table,
            file: after,
        });
        events
    }

    /// One answer arrived for the step in flight.
    fn took(&mut self, answer: &[u8]) -> Vec<Event> {
        match std::mem::replace(&mut self.step, Step::Idle) {
            Step::Idle => Vec::new(),
            Step::Read => vec![self.took_read(answer)],
            Step::Base(rows, base) => self.took_base(answer, &rows, &base),
            Step::Set(run) => {
                if let Some(error) = console::error_line(answer) {
                    return self.stop(run, &format!("{error}."));
                }
                let key = console::console_key(&run.rows[run.at].key);
                self.send(&console::config_get(&key));
                self.step = Step::Get(run);
                Vec::new()
            }
            Step::Get(mut run) => {
                if let Err(why) = console::took(answer, &run.rows[run.at]) {
                    return self.stop(run, &why);
                }
                let row = run.rows[run.at].clone();
                let old = rows_for(SOURCE, &run.before.text)
                    .get(&row.key)
                    .cloned()
                    .unwrap_or_else(|| row.value.as_text());
                run.taken.push((row.key.clone(), old, row.value.as_text()));
                run.at += 1;
                if run.at < run.rows.len() {
                    return self.set_next(run);
                }
                let line = console::cat(&self.config_file);
                self.send(&line);
                self.step = Step::After(run);
                Vec::new()
            }
            Step::After(run) => {
                let after = file_of(&self.config_file, answer).ok();
                self.finish(run, after)
            }
        }
    }

    /// The events that end the step in flight because nothing came: a timeout or a lost link.
    fn give_up(&mut self, why: &str) -> Vec<Event> {
        match std::mem::replace(&mut self.step, Step::Idle) {
            Step::Idle => Vec::new(),
            Step::Read => vec![Self::read_failed(why.to_owned())],
            Step::Base(..) => vec![Self::write_failed(ErrorCode::WrongState, why.to_owned())],
            Step::Set(run) | Step::Get(run) => self.stop(run, &format!("{why}. Write stopped.")),
            Step::After(run) => self.finish(run, None),
        }
    }

    fn timeout(&self) -> Duration {
        match self.step {
            Step::Read | Step::Base(..) | Step::After(..) => console::CAT_TIMEOUT,
            _ => console::SET_TIMEOUT,
        }
    }
}

impl Controller for SmoothieController {
    fn info(&self) -> Option<ControllerInfo> {
        Some(ControllerInfo {
            dialect_keys: Some(dialect_keys(Family::Smoothie)),
            name: "Smoothieware".to_owned(),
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
        let busy = !matches!(self.step, Step::Idle);
        match command {
            ControllerCommand::SetPin { line } => {
                crate::controller::pin_refused(line, "Smoothieware")
            }
            ControllerCommand::Start { .. }
            | ControllerCommand::StartAt { .. }
            | ControllerCommand::Pause
            | ControllerCommand::Resume => self.job_command(command, job, at),
            ControllerCommand::ReadSettings if self.run.is_some() => {
                vec![Event::SettingsRefused(jobs::BUSY_JOB.to_owned())]
            }
            ControllerCommand::WriteSettings { .. } if self.run.is_some() => {
                vec![Self::write_failed(
                    ErrorCode::WrongState,
                    format!("Settings are not written now: {}.", jobs::BUSY_JOB),
                )]
            }
            ControllerCommand::ReadSettings if !self.link_up => {
                vec![Self::read_failed(SOURCE.unreachable_words().to_owned())]
            }
            ControllerCommand::ReadSettings if busy => vec![Event::SettingsRefused(
                "Smoothieware is busy with its settings".to_owned(),
            )],
            ControllerCommand::ReadSettings => {
                let line = console::cat(&self.config_file);
                self.send(&line);
                self.step = Step::Read;
                Vec::new()
            }
            ControllerCommand::WriteSettings { .. } if !self.link_up => {
                vec![Self::write_failed(
                    ErrorCode::NotAvailable,
                    SOURCE.unreachable_words().to_owned(),
                )]
            }
            ControllerCommand::WriteSettings { .. } if busy => vec![Self::write_failed(
                ErrorCode::WrongState,
                "Settings are not written now: Smoothieware is busy with its settings.".to_owned(),
            )],
            ControllerCommand::WriteSettings {
                file_base: None, ..
            } => vec![Self::write_failed(
                ErrorCode::WrongState,
                "Settings are not written now: The file was not read first.".to_owned(),
            )],
            ControllerCommand::WriteSettings {
                rows,
                file_base: Some(base),
            } => {
                let line = console::cat(&self.config_file);
                self.send(&line);
                self.step = Step::Base(rows.clone(), base.clone());
                Vec::new()
            }
            ControllerCommand::Stop => self.stop_command(at),
            // Every other command (motion, points, the change guide) is refused before it reaches
            // here (S10a-C9, S3j-C1); none has a byte.
            _ => Vec::new(),
        }
    }

    fn advance(&mut self, read: &[u8], at: Duration) -> Advance {
        self.now = at;
        let mut events = Vec::new();
        if matches!(self.step, Step::Idle) {
            events = self.job_advance(read, at);
        } else {
            match self.answers.feed(read) {
                Ok(Some(answer)) => events = self.took(&answer),
                Ok(None) => {
                    if at.saturating_sub(self.since) > self.timeout() {
                        events = self.give_up("Smoothieware did not answer");
                    }
                }
                Err(why) => events = self.give_up(why),
            }
        }
        Advance {
            events,
            write: std::mem::take(&mut self.out),
            ..Advance::default()
        }
    }

    fn link(&mut self, up: bool) -> Vec<Event> {
        self.link_up = up;
        self.answers.clear();
        self.out.clear();
        if up {
            self.link_events()
        } else {
            let mut events = self.give_up("Smoothieware was lost");
            events.extend(self.job_lost());
            events
        }
    }

    fn takes_jobs(&self) -> bool {
        true
    }

    fn abort_held(&mut self, at: Duration) {
        self.abort_held_job(at);
    }

    fn stop_only(&self) -> Option<&'static str> {
        Some("Smoothieware")
    }
}
