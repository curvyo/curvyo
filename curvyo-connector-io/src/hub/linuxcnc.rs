//! The hub's side of a `LinuxCNC` job: the start refused before a byte, then the HAL pin the link
//! thread reads outside the lock (`specs/bkdk` S1-C31, S1-C42).

use std::time::Instant;

use curvyo_connector_core::{ErrorCode, Message, State};

use super::Hub;

impl Hub {
    /// The answer of a controller that cannot start a job now, for a `Start`, a `ContinueJob` or a
    /// `RestartFromLine` of a machine that is not running one: `LinuxCNC` off or in E-stop answers
    /// `WrongState` with no `set` sent (S1-C42).
    pub(super) fn start_refusal(&self, message: &Message, now: Instant) -> Option<Message> {
        if !matches!(
            message,
            Message::Start { .. } | Message::ContinueJob { .. } | Message::RestartFromLine { .. }
        ) {
            return None;
        }
        let at = self.at(now);
        let inner = self.lock();
        if matches!(inner.machine.state(), State::Running | State::Paused) {
            return None;
        }
        let (code, text) = inner.controller.as_ref()?.start_refusal(at)?;
        debug_assert_eq!(code, ErrorCode::WrongState);
        Some(Message::Error {
            code,
            message: text,
        })
    }

    /// Whether the link thread is to read the tool-change pin now (a job runs on `LinuxCNC`).
    #[must_use]
    pub fn wants_pin(&self) -> bool {
        self.lock()
            .controller
            .as_ref()
            .is_some_and(|c| c.wants_pin())
    }

    /// What `halcmd getp iocontrol.0.tool-change` said (`None`: it gave no answer): the wait is
    /// the job's `Paused` while it is TRUE.
    pub fn pin_sample(&self, value: Option<bool>, now: Instant) {
        let mut inner = self.lock();
        let events = inner
            .controller
            .as_mut()
            .map(|c| c.sample_pin(value))
            .unwrap_or_default();
        for event in events {
            self.apply(&mut inner, event, now, &mut Vec::new());
        }
    }
}
