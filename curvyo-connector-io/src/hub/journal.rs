//! Which changes of the job machine reach `jobs.log`, `admin.log` and the terminal, with the
//! clients behind them (`0064` Q18, `specs/0127` G7, `specs/0128` A14, A15, A18).

use std::time::Duration;

use curvyo_connector_core::{
    Confirmation, Confirms, InterruptCause, ListLog, LogLevel, Message, People, RejectReason, State,
};
use time::OffsetDateTime;
use uuid::Uuid;

use super::{Hub, Inner};
use crate::admin_log::AdminEvent;
use crate::hub_log::{logged_outcome, rejection_line, terminal_alarm};
use crate::job_log::{LogPeople, LogResult};

/// The shortest time between two terminal lines about a failed log write (J11).
const LOG_FAILURE_EVERY: Duration = Duration::from_secs(60);

/// The shortest time between two writes of the running job's line.
const LINE_PERIOD: Duration = Duration::from_secs(1);

impl Hub {
    /// The clients behind a line; a job started, or else sent, through the cloud names its
    /// member (`specs/yccg-cloud` criterion 93).
    fn log_people(&self, people: Option<&People>) -> LogPeople {
        let Some(p) = people else {
            return LogPeople::default();
        };
        let started_by = p.started_by.clone().unwrap_or_default();
        let members = self
            .cloud_members
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let acting = if started_by.is_empty() {
            &p.sent_by
        } else {
            &started_by
        };
        let cloud_member = members.get(acting).map(|m| m.chars().take(8).collect());
        LogPeople {
            sent_by: p.sent_by.clone(),
            started_by,
            confirmed_by: p.confirmed_by.clone().unwrap_or_default(),
            cloud_member,
        }
    }

    /// The peer `name` came through the cloud as the member `member` (64 hex).
    pub(crate) fn cloud_peer(&self, name: &str, member: &str) {
        self.cloud_members
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(name.to_owned(), member.to_owned());
    }

    /// One `admin.log` line by `by` from outside the hub's turn (the cloud link).
    pub(crate) fn admin_event(&self, by: &str, event: &AdminEvent) {
        let inner = self.lock();
        self.append_admin(&inner, by, event);
    }

    /// Appends one `jobs.log` line; a failure is a terminal line.
    pub(super) fn append_job_line(
        &self,
        inner: &Inner,
        name: &str,
        result: &LogResult,
        people: &LogPeople,
    ) {
        let at = OffsetDateTime::now_utc();
        // Any line ends the run of one client's jogs (`specs/0118` criterion 12).
        *self
            .jog_run
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        if let Err(e) = self.job_log.append(at, name, result, people) {
            self.log_write_failed(inner, &format!("Cannot write the job log: {e}"));
        }
    }

    /// Appends one `admin.log` line by `by` (empty: the host); a failure is a terminal line.
    pub(super) fn append_admin(&self, inner: &Inner, by: &str, event: &AdminEvent) {
        if let Err(e) = self.admin_log.append(OffsetDateTime::now_utc(), by, event) {
            self.log_write_failed(inner, &format!("Cannot write the admin log: {e}"));
        }
    }

    /// A failed log write (J11): one terminal line a minute at most; nothing waits and nothing
    /// reaches the job.
    fn log_write_failed(&self, inner: &Inner, line: &str) {
        let now = std::time::Instant::now();
        let mut told = self
            .log_failure_told
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if told.is_some_and(|at| now.saturating_duration_since(at) < LOG_FAILURE_EVERY) {
            return;
        }
        *told = Some(now);
        let _ = inner.notices.send_at(LogLevel::Error, line.to_owned());
    }

    /// A frame went to the controller: one `jobs.log` line `Frame: <client>` and one terminal
    /// line, never a result line (`specs/0118` 2b, adrs F6).
    pub(super) fn log_frame(&self, inner: &Inner, client: &str) {
        let result = LogResult::Frame(client.to_owned());
        self.append_job_line(inner, "", &result, &LogPeople::default());
        let _ = inner.notices.send(format!("Frame sent by {client}"));
    }

    /// The refusal of a submitted job: its log line and, for the settings refusals, its own
    /// terminal line (UX notes section 10).
    pub(super) fn log_rejection(&self, inner: &Inner, job_id: Uuid, reason: RejectReason) {
        let name = inner
            .submitted
            .iter()
            .rev()
            .find(|(id, _)| *id == job_id)
            .map(|(_, name)| name.clone())
            .unwrap_or_default();
        let result = LogResult::Rejected(format!("{reason:?}"));
        self.append_job_line(inner, &name, &result, &LogPeople::default());
        let line =
            rejection_line(reason).unwrap_or_else(|| format!("Job {name}: {}", result.text()));
        let _ = inner.notices.send(line);
    }

    /// A change of the job list that `admin.log` records (`specs/0132` L6).
    pub(super) fn log_list_change(&self, inner: &mut Inner, log: &ListLog) {
        match log {
            ListLog::Removed {
                job_id,
                name,
                sent_by,
                by,
            } => {
                let event = AdminEvent::JobRemoved {
                    job_name: name.clone(),
                    job_id: job_id.to_string(),
                    sent_by: sent_by.clone(),
                };
                self.append_admin(inner, by, &event);
            }
            ListLog::RunNext {
                job_id,
                name,
                by,
                on,
            } => {
                let event = AdminEvent::RunNextSet {
                    job_name: name.clone(),
                    job_id: job_id.to_string(),
                    on: *on,
                };
                self.append_admin(inner, by, &event);
            }
            ListLog::Continued {
                job_id,
                name,
                line,
                kind,
                confirmed,
                by,
            } => {
                // The terminal and both logs name the line the continue begins at (R10).
                inner.job_name.clone_from(name);
                let _ = inner.notices.send(format!(
                    "Continue {name} from line {} by {by}",
                    curvyo_connector_core::count(*line)
                ));
                let people = self.log_people(inner.machine.people());
                let result = LogResult::Restart {
                    line: *line,
                    by: by.clone(),
                };
                self.append_job_line(inner, name, &result, &people);
                let event = AdminEvent::ContinueJob {
                    job_name: name.clone(),
                    job_id: job_id.to_string(),
                    line: *line,
                    kind: *kind,
                    confirmed: *confirmed,
                };
                self.append_admin(inner, by, &event);
            }
            ListLog::JobReference {
                job_id,
                name,
                index,
                machine,
                work,
                by,
            } => {
                let event = AdminEvent::JobReference {
                    job_name: name.clone(),
                    job_id: job_id.to_string(),
                    index: *index,
                    machine: *machine,
                    work: *work,
                };
                self.append_admin(inner, by, &event);
            }
            ListLog::RestartReturned { name, line, .. } => {
                inner.restart_returned = true;
                let _ = inner.notices.send(format!(
                    "Not started: Continue {name} from line {}",
                    curvyo_connector_core::count(*line)
                ));
            }
        }
    }

    /// A stop's end as the logs keep it (`specs/yccg-cloud` criterion 119): the second signal's
    /// is [`LogResult::Interrupted`]; a client's or the terminal's stays "Stopped" in `jobs.log`
    /// and names the stopper in `admin.log`. Nothing else is touched.
    fn end_of(&self, inner: &Inner, result: LogResult, status: &Message, name: &str) -> LogResult {
        let Message::Status {
            stopped_by, job, ..
        } = status
        else {
            return result;
        };
        if result != LogResult::Stopped {
            return result;
        }
        if inner.machine.exit_stop() == Some(InterruptCause::Signal) {
            return LogResult::Interrupted {
                line: job.as_ref().map_or(0, |j| j.line),
                cause: InterruptCause::Signal,
            };
        }
        if let Some(by) = stopped_by {
            let event = AdminEvent::JobStopped {
                job_name: name.to_owned(),
            };
            self.append_admin(inner, by, &event);
        }
        result
    }

    /// What a restart dropped from the stored job list, one `admin.log` line each; a job found
    /// running without a stop is written interrupted at its last recorded line, and nothing
    /// starts (criterion 119, ADR m3wr J16).
    pub(super) fn log_restore(&self, loaded: &crate::job_store::Loaded) {
        let Ok(inner) = self.inner.lock() else { return };
        if let Some((name, line)) = &loaded.restored.unclean {
            let result = LogResult::Interrupted {
                line: *line,
                cause: InterruptCause::Unclean,
            };
            self.append_job_line(&inner, name, &result, &LogPeople::default());
            let _ = inner.notices.send(format!(
                "{name} was interrupted near line {}; it does not start by itself",
                curvyo_connector_core::count(*line)
            ));
        }
        if let Some(detail) = &loaded.list_dropped {
            let event = AdminEvent::JobListDropped {
                detail: detail.clone(),
            };
            self.append_admin(&inner, "", &event);
        }
        for dropped in &loaded.restored.dropped {
            let event = AdminEvent::JobDropped {
                job_name: dropped.name.clone(),
                detail: dropped.detail.clone(),
            };
            self.append_admin(&inner, "", &event);
        }
    }

    /// A tool-change row an owner confirmed, or its release: `change-confirm <change> <tool>
    /// <row> <client>` from the guide, by the client (`specs/3q0n` S7-C20).
    pub(super) fn log_change_confirm(&self, inner: &Inner, line: &str) {
        let rest = line.strip_prefix("change-confirm ").unwrap_or(line);
        let mut words = rest.splitn(4, ' ');
        let detail: Vec<&str> = words.by_ref().take(3).collect();
        let by = words.next().unwrap_or_default();
        let event = AdminEvent::ChangeConfirm {
            detail: detail.join(" "),
        };
        self.append_admin(inner, by, &event);
    }

    /// A start, resume or home that waited ran: `admin.log` and the terminal (A14,
    /// `specs/0118` 37).
    pub(super) fn log_confirmation(&self, inner: &Inner, confirmation: &Confirmation) {
        let name = match confirmation.what {
            Confirms::Home => "Home".to_owned(),
            Confirms::Frame => "Frame".to_owned(),
            _ => inner
                .machine
                .held_job()
                .map(|j| j.name.clone())
                .unwrap_or_default(),
        };
        let Some(owner) = &confirmation.confirmed_by else {
            // Enter on the terminal: the host confirmed.
            let event = Self::confirmed_event(confirmation, &name);
            self.append_admin(inner, "", &event);
            return;
        };
        let verb = match confirmation.what {
            Confirms::Start => "Started",
            Confirms::Resume => "Resumed",
            Confirms::Home => "Homing",
            Confirms::Frame => "Framing",
        };
        let line = if matches!(confirmation.what, Confirms::Home | Confirms::Frame) {
            format!(
                "{verb}, confirmed by {owner} for {}",
                confirmation.requested_by
            )
        } else {
            format!(
                "{verb} {name}, confirmed by {owner} for {}",
                confirmation.requested_by
            )
        };
        // The admin line first, so whoever reacts to the terminal line finds it in the file.
        let event = Self::confirmed_event(confirmation, &name);
        self.append_admin(inner, owner, &event);
        let _ = inner.notices.send(line);
    }

    fn confirmed_event(confirmation: &Confirmation, name: &str) -> AdminEvent {
        match confirmation.job_id {
            Some(job_id) => AdminEvent::StartConfirmed {
                requester: confirmation.requested_by.clone(),
                job_name: name.to_owned(),
                job_id: job_id.to_string(),
                resume: confirmation.what == Confirms::Resume,
            },
            None => AdminEvent::HomeConfirmed {
                requester: confirmation.requested_by.clone(),
            },
        }
    }

    /// The lines of a change from `before`; `people` are the held job's before the change.
    pub(super) fn log_outcome(&self, inner: &mut Inner, before: State, people: Option<People>) {
        let after = inner.machine.state();
        if after == before {
            return;
        }
        if inner.restart_returned {
            // A restart that ended before its line burned nothing: no result line (R8).
            inner.restart_returned = false;
            if let Some(line) = terminal_alarm(before, after, &inner.machine.status()) {
                let _ = inner.notices.send(line);
            }
            return;
        }
        let status = inner.machine.status();
        let current = inner.machine.people().cloned().or(people);
        let people = self.log_people(current.as_ref());
        let name = inner.job_name.clone();
        if let Some((result, shown)) = logged_outcome(before, after, &status) {
            let result = self.end_of(inner, result, &status, &name);
            let text = shown.unwrap_or_else(|| result.text());
            self.append_job_line(inner, &name, &result, &people);
            let _ = inner.notices.send(format!("Job {name}: {text}"));
        } else if let Some(line) = terminal_alarm(before, after, &status) {
            let _ = inner.notices.send(line);
        }
        let withdrawn = before == State::AwaitingLocalStart
            && after == State::Idle
            && current.is_some()
            && people.started_by.is_empty();
        if withdrawn {
            // A start that waited and was withdrawn or discarded (A14, UX notes V16).
            self.append_job_line(inner, &name, &LogResult::Discarded, &people);
            let _ = inner.notices.send(format!("Job {name}: Discarded"));
        }
        if after != State::AwaitingLocalStart {
            return;
        }
        // A waiting Home, frame or go to point carries no job (`specs/0118` M5, 2b, 2d).
        let job = match status {
            Message::Status {
                target: Some(_), ..
            } => "Focus point",
            Message::Status {
                frame_id: Some(_), ..
            } => "Frame",
            Message::Status { job: None, .. } => "Home",
            _ => inner.job_name.as_str(),
        };
        let line = match &status {
            Message::Status {
                requested_by: Some(member),
                frame_id: Some(_),
                ..
            } => format!("Frame requested by {member}"),
            Message::Status {
                requested_by: Some(member),
                job: None,
                ..
            } => format!("Home requested by {member}"),
            Message::Status {
                requested_by: Some(member),
                ..
            } => {
                let what = if inner.machine.waits_for_resume() {
                    "Resume"
                } else {
                    "Start"
                };
                format!("{what} of {job} requested by {member}")
            }
            _ => format!("Press Enter to start {job}"),
        };
        let _ = inner.notices.send(line);
    }
}

impl Inner {
    /// Writes the job list to the state directory when it changed: new texts, then the list,
    /// then deleted texts. The line of the running job is written at most once a second, or at
    /// once when `force_line`.
    pub(super) fn sync_store(&mut self, at: Duration, force_line: bool) {
        let inner = self;
        if inner.frozen {
            return;
        }
        let mut stored = inner.machine.stored_at(force_line);
        let texts = inner.machine.stored_texts();
        let ids: std::collections::HashSet<_> = texts.iter().map(|(id, _)| *id).collect();
        let line = stored.current.as_ref().map_or(0, |c| c.line);
        let write = match &inner.last_stored {
            None => true,
            Some((last, written_at)) => {
                let mut same = last.clone();
                let last_line = same.current.as_ref().map_or(0, |c| c.line);
                if let Some(c) = same.current.as_mut() {
                    c.line = line;
                }
                let due = at.saturating_sub(*written_at) >= LINE_PERIOD;
                same != stored || (line != last_line && (due || force_line))
            }
        };
        if !write {
            return;
        }
        let tables = inner.machine.stored_blocks();
        for (id, text) in texts {
            if inner.stored_ids.insert(id) {
                inner.store.write_text(id, text);
                // A canonical job's block table goes beside its text, before the list names it.
                if let Some((_, table)) = tables.iter().find(|(t, _)| *t == id) {
                    inner.store.write_blocks(id, table);
                }
            }
        }
        inner.store.write_list(&stored);
        let gone: Vec<_> = inner
            .stored_ids
            .iter()
            .filter(|id| !ids.contains(id))
            .copied()
            .collect();
        for id in gone {
            inner.stored_ids.remove(&id);
            inner.store.remove_text(id);
        }
        if let Some(c) = stored.current.as_mut() {
            c.line = line;
        }
        inner.last_stored = Some((stored, at));
    }
}
