//! The gate of a file-source controller (`LinuxCNC`, Smoothieware, Duet): Stop goes to it, every other
//! motion, point or job message is refused before the job machine or a byte, but the job messages
//! of a controller that takes jobs (`LinuxCNC`, S1-C27 of `specs/bkdk`).

use std::time::Instant;

use curvyo_connector_core::{ControllerCommand, ErrorCode, Message, State};

use super::Hub;

/// The messages a controller that takes jobs lets through to the job machine (S1-C27); a change
/// plan is not one, the connector plans a canonical job's changes itself and `LinuxCNC` has none.
fn takes_job_message(message: &Message) -> bool {
    // A frame moves the head: not for LinuxCNC yet.
    if matches!(
        message,
        Message::SubmitJob {
            kind: curvyo_connector_core::JobKind::Frame,
            ..
        }
    ) {
        return false;
    }
    matches!(
        message,
        Message::SubmitJob { .. }
            | Message::SubmitJobMap { .. }
            | Message::JobChunk { .. }
            | Message::Start { .. }
            | Message::Pause
            | Message::Resume { .. }
            | Message::ContinueJob { .. }
    )
}

/// Whether `message` moves the machine, writes a point or handles a job: the messages a
/// Stop-only controller answers `NotForController` (ADR rgmg decision 2 and 9).
fn refused_by_stop_only(message: &Message, jobs: bool) -> bool {
    if jobs && takes_job_message(message) {
        return false;
    }
    matches!(
        message,
        Message::Home
            | Message::Jog { .. }
            | Message::JogBy { .. }
            | Message::JogKeep
            | Message::JogStop
            | Message::MovePath { .. }
            | Message::GoToPoint { .. }
            | Message::SetZero { .. }
            | Message::ReadPoints
            | Message::SetPoint { .. }
            | Message::FireTest { .. }
            | Message::Probe { .. }
            | Message::SubmitJob { .. }
            | Message::SubmitChangePlan { .. }
            | Message::SubmitJobMap { .. }
            | Message::JobChunk { .. }
            | Message::Start { .. }
            | Message::Pause
            | Message::Resume { .. }
            | Message::Unlock
            | Message::RestartFromLine { .. }
            | Message::ContinueJob { .. }
            | Message::ConfirmChangeRow { .. }
            | Message::RetryChange
    )
}

impl Hub {
    /// The answer of a Stop-only controller ("`LinuxCNC`") to `message`, or `None` when the
    /// controller is not one or the message is not for this gate: `Stop` goes to the controller
    /// (its abort line goes out with the next turn of the link) and the status answers; a
    /// motion, point or job message is `NotForController`, no byte sent.
    #[must_use]
    pub fn stop_only_answer(&self, message: &Message, now: Instant) -> Option<Message> {
        let at = self.at(now);
        let mut inner = self.lock();
        let name = inner.controller.as_ref().and_then(|c| c.stop_only())?;
        let jobs = inner.controller.as_ref().is_some_and(|c| c.takes_jobs());
        if jobs && takes_job_message(message) {
            // Without the adapter a job message is `NotForController`, no byte sent (adrs C18).
            let refusal = inner.controller.as_ref().and_then(|c| c.job_refusal());
            return refusal.map(|text| Message::Error {
                code: ErrorCode::NotForController,
                message: text.to_owned(),
            });
        }
        // Receiving, Ready and AwaitingLocalStart hold a job: Stop discards it in the machine and
        // `abort_for_held_job` sends the abort (S10a-C9).
        let in_job = matches!(
            inner.machine.state(),
            State::Receiving
                | State::Ready
                | State::AwaitingLocalStart
                | State::Running
                | State::Paused
        );
        if matches!(message, Message::Stop) && !(jobs && in_job) {
            if let Some(controller) = inner.controller.as_mut() {
                controller.command(&ControllerCommand::Stop, None, at);
            }
            return Some(super::with_addon_cause(&inner, inner.machine.status()));
        }
        refused_by_stop_only(message, jobs).then(|| Message::Error {
            code: ErrorCode::NotForController,
            message: format!("Not for {name} yet"),
        })
    }

    /// A Stop that reaches the job machine of a controller that takes jobs while a job is held:
    /// the abort goes out as well, for a program somebody else started (S10a-C9).
    pub(super) fn abort_for_held_job(&self, message: &Message, now: Instant) {
        if !matches!(message, Message::Stop) {
            return;
        }
        let at = self.at(now);
        let mut inner = self.lock();
        let held = matches!(
            inner.machine.state(),
            State::Receiving | State::Ready | State::AwaitingLocalStart
        );
        if held
            && let Some(controller) = inner.controller.as_mut()
            && controller.takes_jobs()
        {
            controller.command(&ControllerCommand::Stop, None, at);
        }
    }
}
