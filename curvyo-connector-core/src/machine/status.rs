//! The status message of the job machine: what it shows of its state and detail.

use super::{Machine, Message, Progress, State, Waiting};

impl Machine {
    /// The cause of a refusal while `AwaitingLocalStart`, by what waits.
    pub(super) fn waiting_words(&self) -> &'static str {
        match self.waiting {
            Waiting::Home => "A home waits.",
            Waiting::Frame => "A frame waits.",
            Waiting::Point => "A focus point waits.",
            Waiting::Start | Waiting::Resume | Waiting::Restart => "A start waits at the machine.",
        }
    }

    pub(super) fn shown_detail(&self) -> Option<String> {
        if self.stop_pending {
            // A stop the connector began itself names its cause (`specs/0118` adrs P6).
            let cause = self.focus_failure().map(str::to_owned);
            return Some(cause.unwrap_or_else(|| "Stopping".to_owned()));
        }
        if self.state == State::Homing {
            // The state says it; the controller's `Home` word is not repeated (`specs/0118` M3).
            return None;
        }
        self.detail.clone().or_else(|| {
            self.word
                .as_ref()
                .map(|word| format!("Controller state: {word}"))
        })
    }

    /// The `Status` message for the current state.
    #[must_use]
    pub fn status(&self) -> Message {
        let carries_job = matches!(
            self.state,
            State::Ready
                | State::Running
                | State::Paused
                | State::AwaitingLocalStart
                | State::Homing
                | State::Jogging
                | State::Framing
                | State::Focusing
                | State::Pulsing
                | State::Done { .. }
        );
        // A waiting Home, frame or go to point starts no job, so it names none.
        let waits_home = self.state == State::AwaitingLocalStart
            && matches!(
                self.waiting,
                Waiting::Home | Waiting::Frame | Waiting::Point
            );
        let job = self
            .held
            .as_ref()
            .filter(|_| carries_job && !waits_home)
            .map(|h| Progress {
                job_id: h.job.job_id,
                line: h.line,
                lines: h.lines,
                elapsed_ms: h.elapsed_ms,
                from_line: h.from_line,
                entering: self.entering,
            });
        Message::Status {
            state: self.state,
            job,
            position: self.position,
            alarm: self.alarm.clone().filter(|_| self.state != State::Homing),
            detail: self.shown_detail(),
            pause_pending: self.pause_pending,
            requested_by: self.shown_requester(),
            job_name: self.shown_job().map(|h| h.job.name.clone()),
            sent_by: self.shown_job().map(|h| h.people.sent_by.clone()),
            homed: self.homed,
            machine_position: self.mpos,
            work_offset: self.wco,
            frame_id: self.shown_frame_id(),
            target: self.shown_target(),
            tool_change: self.shown_tool_change(),
            addon_failure: None,
            hook_armed: self.hook_arm.is_some(),
            change: self
                .guide
                .as_ref()
                .and_then(crate::change_guide::Guide::view),
            stopped_at: self.stopped_at.clone().map(Box::new),
            exit_after_job: self.exit_after_job,
            stopped_by: self.stopped_by.clone().filter(|_| {
                self.state
                    == State::Done {
                        result: crate::message::JobResult::Stopped,
                    }
            }),
            wait: if self.tool_wait && self.state == State::Paused {
                Some(crate::message::Wait::ToolChange)
            } else {
                (self.pause_pending && self.pause_drains && self.state == State::Running)
                    .then_some(crate::message::Wait::Draining)
            },
        }
    }
}
