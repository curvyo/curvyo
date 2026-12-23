//! How the job machine takes one message of a peer.

use super::{
    ControllerCommand, Dialect, ErrorCode, JobKind, JobShape, Machine, Message, Output, Peer,
    RejectReason, State,
};

impl Machine {
    pub(super) fn on_message(&mut self, message: Message, peer: &Peer, out: &mut Output) {
        if self.hook_refused(&message, peer, out) {
            return;
        }
        if self.takes_as_request(&message, peer, out)
            || self.frame_refuses(&message, out)
            || self.focus_refuses(&message, out)
        {
            return;
        }
        match message {
            Message::GetStatus => out.messages.push(self.status()),
            Message::SubmitJob {
                job_id,
                kind: JobKind::Frame,
                dialect,
                ..
            } if dialect != Dialect::Gcode || self.speaks.0 != Dialect::Gcode => {
                Self::reject(out, job_id, RejectReason::DialectMismatch);
            }
            Message::SubmitJob {
                job_id,
                name,
                kind: JobKind::Frame,
                bytes,
                sha256,
                ..
            } => self.submit_frame((job_id, name), (bytes, sha256), peer, out),
            Message::SubmitJob {
                job_id,
                name,
                kind,
                dialect,
                mode,
                bytes,
                sha256,
                // The plotter step is the hub's, for the maintenance counters (`specs/zxzg` MM14).
                step_um: _,
            } => {
                let shape = JobShape {
                    kind,
                    dialect,
                    mode,
                };
                self.submit(job_id, name, shape, (bytes, sha256), &peer.name, out);
            }
            Message::MoveJob { .. } | Message::RemoveJob { .. } | Message::SetRunNext { .. } => {
                self.list_message(&message, peer, out);
            }
            Message::JobChunk {
                job_id,
                index,
                text,
            } => self.chunk(job_id, index, &text, out),
            Message::SubmitChangePlan { job_id, plan } => self.submit_plan(job_id, plan, out),
            Message::SubmitJobMap { job_id, map } => self.submit_map(job_id, map, out),
            Message::ConfirmChangeRow { row } => self.confirm_row(row, peer, out),
            Message::RetryChange => self.retry_change(out),
            Message::Start { job_id } => self.start(job_id, peer, out),
            Message::RestartFromLine { job_id, line } => {
                self.restart_from_line(job_id, line, peer, out);
            }
            Message::SetJobReference { job_id, index } => {
                self.set_job_reference(job_id, index, peer, out);
            }
            Message::ContinueJob {
                job_id,
                line,
                workpiece,
                references,
                tool,
            } => self.continue_confirmed(job_id, line, (workpiece, references, tool), peer, out),
            Message::Resume { .. }
                if self.state == State::Paused
                    && !self.stop_pending
                    && self.guide_resume(peer, out) => {}
            Message::Pause | Message::Resume { .. } | Message::Stop => self.control(&message, out),
            // Outside `Alarm` nothing is written; the caller answers with the status (G33).
            Message::Unlock if self.state == State::Alarm => {
                out.commands.push(ControllerCommand::Unlock);
            }
            Message::Unlock => {}
            Message::Home => self.home(peer, out),
            Message::Jog { .. } | Message::JogBy { .. } | Message::JogKeep | Message::JogStop => {
                self.jog_message(&message, peer, out);
            }
            Message::MovePath { legs } => self.move_path(legs, peer, out),
            Message::FireTest { s, dwell_ms } => self.fire_test(s, dwell_ms, peer, out),
            Message::Probe {
                axis,
                direction,
                max_travel,
                feed,
            } => self.probe(axis, direction, (max_travel, feed), peer, out),
            Message::SetZero { axes } => self.set_zero(axes, out),
            Message::GoToPoint { x, y, pulse } => self.go_to_point([x, y], pulse, peer, out),
            _ => Self::error(
                out,
                ErrorCode::UnexpectedMessage,
                "The connector does not accept this message.",
            ),
        }
    }
}
