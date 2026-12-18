//! A controller that takes Stop and settings only (`LinuxCNC`, S10a-C9): Stop goes to it, every
//! motion, point and job message is refused before the job machine or a byte.

use std::time::Instant;

use curvyo_connector_core::{ControllerCommand, ErrorCode, Message};

use super::Hub;

/// Whether `message` moves the machine, writes a point or handles a job: the messages a
/// Stop-only controller answers `NotForController` (ADR rgmg decision 2 and 9).
fn refused_by_stop_only(message: &Message) -> bool {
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
        if matches!(message, Message::Stop) {
            if let Some(controller) = inner.controller.as_mut() {
                controller.command(&ControllerCommand::Stop, None, at);
            }
            return Some(super::with_addon_cause(&inner, inner.machine.status()));
        }
        refused_by_stop_only(message).then(|| Message::Error {
            code: ErrorCode::NotForController,
            message: format!("Not for {name} yet"),
        })
    }
}
