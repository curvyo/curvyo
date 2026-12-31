//! The hub's handling of one event through the job machine.

use std::collections::VecDeque;
use std::time::Instant;

use curvyo_connector_core::{
    ControllerCommand, Event, HookDisarmCause, Message, PointKey, WriteOutcome,
};

use super::{Hub, Inner, with_addon_cause};
use crate::admin_log::AdminEvent;
use crate::job_log::{LogPeople, LogResult};

impl Hub {
    /// Applies `event` and every event the controller answers its commands with, in order.
    pub(super) fn apply(
        &self,
        inner: &mut Inner,
        event: Event,
        now: Instant,
        direct: &mut Vec<Message>,
    ) {
        let at = self.at(now);
        let mut queue = VecDeque::from([event]);
        while let Some(event) = queue.pop_front() {
            let Some(event) = self.finish_operation(inner, event) else {
                continue;
            };
            if let Some(refusal) = self.closed_refusal(inner, &event) {
                self.route(inner, refusal, direct);
                continue;
            }
            if let Event::LineAdded { line } = &event {
                // The one line the connector adds to a job (`specs/0161` 99, adrs CN41).
                let name = inner.job_name.clone();
                self.append_job_line(
                    &name,
                    &LogResult::Added(line.clone()),
                    &LogPeople::default(),
                );
                let _ = inner.notices.send(format!("Job {name}: added line {line}"));
            }
            if let Event::Message(Message::SubmitJob { job_id, name, .. }, _) = &event {
                inner.submitted.retain(|(id, _)| id != job_id);
                inner.submitted.push((*job_id, name.clone()));
                if inner.submitted.len() > 64 {
                    inner.submitted.remove(0);
                }
            }

            let before = inner.machine.state();
            let people = inner.machine.people().cloned();
            let sender = match &event {
                Event::Message(_, peer) => Some(peer.name.clone()),
                _ => None,
            };
            inner.service_event(&event, at);
            let output = inner.machine.handle(event);
            for command in &output.commands {
                inner.service_start(command);
                if let ControllerCommand::StartAt { from_line, .. } = command {
                    inner.addons.restart_from = Some(*from_line);
                }
                if matches!(command, ControllerCommand::Start { .. }) {
                    inner.job_name = inner
                        .machine
                        .held_job()
                        .map(|j| j.name.clone())
                        .unwrap_or_default();
                }
                if matches!(command, ControllerCommand::Pulse { .. }) {
                    self.log_pulse(inner);
                }
                let is_frame = matches!(command, ControllerCommand::Frame { .. });
                if is_frame {
                    let client = (output.confirmed.as_ref())
                        .map(|c| c.requested_by.clone())
                        .or_else(|| sender.clone())
                        .unwrap_or_default();
                    self.log_frame(inner, &client);
                }
                let job = if is_frame || matches!(command, ControllerCommand::FrameLap { .. }) {
                    inner.machine.frame_job()
                } else {
                    inner.machine.held_job()
                };
                let locked_points: Vec<PointKey> = inner
                    .locks()
                    .keys()
                    .filter_map(|k| k.as_str().parse().ok())
                    .collect();
                let slot = &mut inner.controller;
                let failure = &mut inner.failure;
                queue.extend(failure.command(slot, locked_points, command, job, at));
            }
            if let Some(confirmation) = &output.confirmed {
                self.log_confirmation(inner, confirmation);
            }
            for log in &output.list_log {
                self.log_list_change(inner, log);
            }
            for line in &output.change_log {
                self.log_change_confirm(line);
            }
            // A disarm the connector took by itself; the caller of `jog_arm` writes its own.
            if let Some(cause) = output.disarmed.filter(|c| *c != HookDisarmCause::Command) {
                let event = AdminEvent::JogDisarmed {
                    cause: cause.word().to_owned(),
                };
                self.common.append_admin("connector", &event);
            }
            for message in output.messages {
                self.route(inner, message, direct);
            }
            self.log_outcome(inner, before, people);
            inner.service_observe(before, at);
            if let Some(next) = output.follow_up.and_then(|e| self.next_or_hold(inner, e)) {
                queue.push_front(next);
            }
            inner.sync_store(at, false);
        }
        if std::mem::take(&mut inner.failure.panicked) {
            self.controller_failed(inner, now);
        }
    }

    /// The end of a settings write or read or of a points operation goes to the connection that
    /// waits for it and the job machine never sees it; any other event comes back.
    fn finish_operation(&self, inner: &mut Inner, event: Event) -> Option<Event> {
        match event {
            Event::SettingsWritten { .. }
            | Event::FileSettingsWritten { .. }
            | Event::FileSettingLogged { .. }
            | Event::SettingLogged { .. }
            | Event::SettingsWriteFailed { .. } => self.finish_write(inner, event),
            Event::SettingsRead(..)
            | Event::FileSettingsRead { .. }
            | Event::SettingsNotRead(_)
            | Event::SettingsNotAvailable
            | Event::SettingsRefused(_) => Self::finish_read(inner, event),
            Event::PointsDone {
                outcome: WriteOutcome::Written,
                ref line,
                ..
            } => {
                // The machine learns of a written point, so a Z write counts for a new tool and
                // the list is announced (adrs X7).
                let written = Event::PointWritten { line: line.clone() };
                self.finish_points(inner, event);
                return Some(written);
            }
            Event::PinAnswered { .. } => self.finish_pin(inner, event),
            Event::PointsRead(_)
            | Event::PointsNotRead(_)
            | Event::PointsRefused(_)
            | Event::PointsDone { .. } => self.finish_points(inner, event),
            other => return Some(other),
        }
        None
    }

    pub(super) fn route(&self, inner: &mut Inner, message: Message, direct: &mut Vec<Message>) {
        let message = with_addon_cause(inner, message);
        match message {
            Message::Status { .. } | Message::JobList { .. } => inner
                .subscribers
                .retain(|s| s.send(message.clone()).is_ok()),
            Message::JobAccepted { .. } => {
                inner.job_name = inner
                    .machine
                    .held_job()
                    .map(|j| j.name.clone())
                    .unwrap_or_default();
                direct.push(message);
            }
            Message::JobRejected {
                job_id,
                reason,
                detail,
            } => {
                self.log_rejection(inner, job_id, reason);
                direct.push(Message::JobRejected {
                    job_id,
                    reason,
                    detail,
                });
            }
            Message::FireEnded { ref outcome } => {
                // One `admin.log` line per step that fired: a refusal wrote nothing.
                let fired = !matches!(outcome, curvyo_connector_core::FireOutcome::Refused { .. });
                if let Some((by, event)) = inner.fire_log.take()
                    && fired
                {
                    self.common.append_admin(&by, &event);
                }
                direct.extend(Self::route_fire_ended(inner, message));
            }
            Message::Probed { .. }
            | Message::Error {
                code: curvyo_connector_core::ErrorCode::ProbeClosed,
                ..
            } => direct.extend(Self::route_fire_ended(inner, message)),
            other => direct.push(other),
        }
    }
}
