//! How the job machine takes one message of a peer.

use super::{
    ControllerCommand, Dialect, ErrorCode, JobKind, JobShape, Machine, Message, Output, Peer,
    RejectReason, State,
};

impl Machine {
    /// After a first termination signal no job is taken or started (`specs/yccg-cloud`
    /// criterion 124 a); Stop, Pause and the rest stay.
    fn exit_refuses(&self, message: &Message, out: &mut Output) -> bool {
        let refused = self.exit_after_job
            && matches!(
                message,
                Message::SubmitJob { .. }
                    | Message::Start { .. }
                    | Message::RestartFromLine { .. }
                    | Message::ContinueJob { .. }
            );
        if refused {
            Self::error(out, ErrorCode::WrongState, super::EXITS_AFTER_JOB);
        }
        refused
    }

    /// Who sent the Stop of the running job, for the end line and the status (criterion 119).
    fn note_stopper(&mut self, message: &Message, peer: &Peer) {
        let stops_job =
            matches!(self.state, State::Running | State::Paused) || self.waits_for_resume();
        if matches!(message, Message::Stop) && stops_job && !self.stop_pending {
            let name = if peer.name.is_empty() {
                super::TERMINAL_NAME
            } else {
                peer.name.as_str()
            };
            self.stopped_by = Some(name.to_owned());
        }
    }

    /// Whether `message` is answered before the dispatch: refused, or taken as a request.
    fn answered_first(&mut self, message: &Message, peer: &Peer, out: &mut Output) -> bool {
        if self.hook_refused(message, peer, out) {
            return true;
        }
        self.note_stopper(message, peer);
        self.exit_refuses(message, out)
            || self.takes_as_request(message, peer, out)
            || self.frame_refuses(message, out)
            || self.focus_refuses(message, out)
    }

    pub(super) fn on_message(&mut self, message: Message, peer: &Peer, out: &mut Output) {
        if self.answered_first(&message, peer, out) {
            return;
        }
        match message {
            Message::GetStatus => out.messages.push(self.status()),
            submit @ Message::SubmitJob { .. } => self.on_submit(submit, peer, out),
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
            Message::FrameKeep { job_id } => self.frame_keep(job_id, peer, out),
            Message::FrameLoopEnd { job_id } => self.frame_loop_end(job_id, peer, out),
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

    /// `SubmitJob`: a frame, a loop's replacement, or a job (ADR zc4t decision 1).
    fn on_submit(&mut self, message: Message, peer: &Peer, out: &mut Output) {
        match message {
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
                replaces: Some(replaces),
                ..
            } => self.submit_replacement((job_id, name), (bytes, sha256), (peer, replaces), out),
            Message::SubmitJob {
                job_id,
                name,
                kind: JobKind::Frame,
                bytes,
                sha256,
                looped,
                ..
            } => self.submit_frame((job_id, name), (bytes, sha256), (peer, looped), out),
            // A job never loops and replaces nothing (ADR zc4t decision 1).
            Message::SubmitJob { looped: true, .. }
            | Message::SubmitJob {
                replaces: Some(_), ..
            } => Self::error(
                out,
                ErrorCode::Malformed,
                "Only a frame loops or replaces a frame.",
            ),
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
                tools,
                looped: _,
                replaces: _,
            } => {
                let shape = JobShape {
                    kind,
                    dialect,
                    mode,
                };
                self.announced_tools = tools;
                self.submit(job_id, name, shape, (bytes, sha256), &peer.name, out);
                self.announced_tools.clear();
            }
            _ => {}
        }
    }
}
