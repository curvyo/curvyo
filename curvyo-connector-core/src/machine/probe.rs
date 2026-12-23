//! How the job machine takes one probing leg (`specs/3q0n` S16-C2 to C5, C11, ADR 658s decision
//! 1): taken only when `Idle`, run in the pulse's state and slot, ended by the controller's
//! answer, Stop, the clock, a hold, a door or a loss; every end answers `Probed` or an `Error`,
//! once. Nothing continues by itself: the next leg is the app's next message.

use super::focus::FocusRun;
use super::{ControllerCommand, Machine, Output, Peer};
use crate::fire_test::STATUS_FRESH;
use crate::jog::{Feed, JogAxis};
use crate::message::{ErrorCode, Message, State};
use crate::millimetres::Millimetres;
use crate::probe::{
    ProbeRefusal, ProbeResult, ProbeSign, probe_request_refusal, probe_travel_refusal,
};
use std::time::Duration;

/// How long past the leg's own time and the fresh status the connector waits for the controller's
/// answer before it stops the leg.
pub const PROBE_GRACE: Duration = Duration::from_secs(5);

impl Machine {
    /// `Probe` from `peer`: refused with its code and cause, nothing written, unless `Idle` with
    /// no controller word, homed when homing is on, inside the travel minus 1 mm; otherwise the
    /// command goes out and the state is `Pulsing` until the leg ends.
    pub(super) fn probe(
        &mut self,
        axis: JogAxis,
        direction: ProbeSign,
        (travel, feed): (Millimetres, Feed),
        peer: &Peer,
        out: &mut Output,
    ) {
        if let Some((code, text)) = self.probe_refusal(axis, direction, travel, feed.0) {
            Self::error(out, code, &text);
            return;
        }
        self.motion_from = self.state;
        let seconds = travel.0 / (feed.0 / 60.0);
        let deadline = self.now + STATUS_FRESH + Duration::from_secs_f64(seconds) + PROBE_GRACE;
        self.focus = Some(FocusRun::probe(peer.name.clone(), deadline));
        out.commands.push(ControllerCommand::Probe {
            axis,
            direction,
            travel,
            feed,
        });
        self.set(State::Pulsing, out);
    }

    fn probe_refusal(
        &self,
        axis: JogAxis,
        direction: ProbeSign,
        travel: Millimetres,
        feed: f64,
    ) -> Option<(ErrorCode, String)> {
        if let Some(r) = probe_request_refusal(travel, feed) {
            return Some((ErrorCode::Malformed, r.to_string()));
        }
        let idle = self.state == State::Idle && !self.stop_pending && self.focus.is_none();
        if !idle {
            let cause = match self.word.as_deref() {
                Some("Door") => "Controller state: Door.".to_owned(),
                Some(word) => format!("Controller state: {word}."),
                None => ProbeRefusal::NotIdle.to_string(),
            };
            return Some((ErrorCode::WrongState, cause));
        }
        if let Some(word) = self.word.as_deref() {
            return Some((ErrorCode::WrongState, format!("Controller state: {word}.")));
        }
        if self.homing_on == Some(true) && !self.homed {
            return Some((
                ErrorCode::HomeRequired,
                ProbeRefusal::HomeRequired.to_string(),
            ));
        }
        let from = self.mpos.map(|m| m.map(|v| v.0));
        let outside = from.and_then(|from| {
            probe_travel_refusal(
                from,
                axis,
                direction,
                travel,
                self.travel.as_ref(),
                self.homed,
            )
        });
        outside.map(|r| (ErrorCode::OutsideTravel, r.to_string()))
    }

    /// Records how the running probing leg ended, unless it was recorded already.
    pub(super) fn mark_probe(&mut self, result: ProbeResult) {
        if let Some(run) = self.focus.as_mut().and_then(|f| f.probe.as_mut()) {
            run.result.get_or_insert(result);
        }
    }

    /// The end of the running probing leg, if one runs: `Probed` with the contact or the words, or
    /// the `ProbeClosed` / `WrongState` error of a leg that never wrote; the slot is emptied, so
    /// it is said once.
    pub(super) fn finish_probe(&mut self, detail: Option<String>, next: State, out: &mut Output) {
        let Some(run) = self.focus.as_mut().and_then(|f| f.probe.take()) else {
            return;
        };
        // A leg that did not touch ends the measurement it belonged to: what it had is gone and
        // it starts again (criterion 19; S7-C17).
        if !matches!(run.result, Some(ProbeResult::Contact(_))) {
            self.forget_measure();
        }
        let words = |text: String| Message::Probed {
            contact: None,
            text: Some(text),
        };
        let message = match run.result {
            Some(ProbeResult::Contact(at)) => {
                self.note_contact(at);
                Message::Probed {
                    contact: Some(at),
                    text: None,
                }
            }
            Some(
                ProbeResult::NoContact { text: detail }
                | ProbeResult::Failed { detail }
                | ProbeResult::Refused { detail },
            ) => words(detail),
            Some(ProbeResult::Closed) => Message::Error {
                code: ErrorCode::ProbeClosed,
                message: "Probe is already closed.".to_owned(),
            },
            None => words(match (detail, next) {
                (Some(detail), _) => detail,
                (None, State::Alarm) => "Alarm.".to_owned(),
                (None, State::NoController) => "The controller was lost.".to_owned(),
                (None, _) => "Stopped.".to_owned(),
            }),
        };
        out.messages.push(message);
    }
}
