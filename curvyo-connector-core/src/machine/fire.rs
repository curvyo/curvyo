//! How the job machine takes a power test's fire step (`specs/3q0n` S12-C5 to C8, ADR p4a3
//! decision 10): taken only when `Idle`, run in the pulse's state and slot, ended by the block's
//! own `M5 S0`, Stop, the clock, a hold or door, a loss; every end answers `FireEnded`.

use super::focus::FocusRun;
use super::{ControllerCommand, Machine, Output, Peer};
use crate::fire_test::{FireOutcome, StateFacts, fire_state_refusal};
use crate::focus::PULSE_GRACE;
use crate::message::{ErrorCode, Message, State};
use std::time::Duration;

impl Machine {
    /// `FireTest` from `peer`: refused with `WrongState` and its cause unless `Idle` with no
    /// controller word and the laser mode on; otherwise the command goes out and the state is
    /// `Pulsing` until the step ends.
    pub(super) fn fire_test(&mut self, s: u32, dwell_ms: u32, peer: &Peer, out: &mut Output) {
        let facts = StateFacts {
            idle: self.state == State::Idle && !self.stop_pending && self.focus.is_none(),
            word: self.word.as_deref(),
            laser_unusable: self.laser_off || self.laser_unknown,
        };
        if let Some(refusal) = fire_state_refusal(s, dwell_ms, &facts) {
            Self::error(out, ErrorCode::WrongState, &refusal.to_string());
            return;
        }
        self.motion_from = self.state;
        let deadline = self.now + Duration::from_millis(u64::from(dwell_ms)) + PULSE_GRACE;
        self.focus = Some(FocusRun::fire(peer.name.clone(), deadline));
        out.commands.push(ControllerCommand::Fire { s, dwell_ms });
        self.set(State::Pulsing, out);
    }

    /// Records how the running fire step ended, unless it was recorded already.
    pub(super) fn mark_fire(&mut self, outcome: FireOutcome) {
        if let Some(run) = self.focus.as_mut().and_then(|f| f.fire.as_mut()) {
            run.outcome.get_or_insert(outcome);
        }
    }

    /// The end of the running fire step, if one runs: `FireEnded` with the recorded outcome, or
    /// with `detail` as the failure, or `Stopped` when nothing says otherwise and the state is
    /// not a loss; the slot is emptied, so it is said once.
    pub(super) fn finish_fire(&mut self, detail: Option<String>, next: State, out: &mut Output) {
        self.finish_probe(detail.clone(), next, out);
        let Some(run) = self.focus.as_mut().and_then(|f| f.fire.take()) else {
            return;
        };
        let outcome = run.outcome.unwrap_or(match (detail, next) {
            (Some(detail), _) => FireOutcome::Failed { detail },
            (None, State::Alarm) => FireOutcome::Failed {
                detail: "Alarm.".to_owned(),
            },
            (None, State::NoController) => FireOutcome::Lost,
            (None, _) => FireOutcome::Stopped,
        });
        out.messages.push(Message::FireEnded { outcome });
    }
}
