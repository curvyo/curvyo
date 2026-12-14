//! How the job machine takes `MovePath` and the point operations: the states they are taken in
//! and the checks before the first byte (`specs/3q0n` S4c-C2, C6, C10 to C12, ADR sznq).

use super::jog::JogRun;
use super::{ControllerCommand, Machine, Output, Peer};
use crate::message::{ErrorCode, State};
use crate::move_path::{Leg, PathError, check_path};
use crate::points::{PointKey, PointSet};

impl Machine {
    /// `MovePath` from the client `peer`: taken in the states a jog is taken in, never while
    /// another jog or path runs; checked against the travel and homing first (`check_path`).
    pub(super) fn move_path(&mut self, legs: Vec<Leg>, peer: &Peer, out: &mut Output) {
        if self.state == State::Jogging {
            Self::error(out, ErrorCode::WrongState, "Jogging.");
            return;
        }
        if let Some(message) = self.refusal() {
            Self::error(out, ErrorCode::WrongState, &message);
            return;
        }
        let Some(from) = self.mpos.map(|m| m.map(|v| v.0)) else {
            Self::error(
                out,
                ErrorCode::WrongState,
                "The head's position is not known yet.",
            );
            return;
        };
        if let Err(e) = check_path(
            &legs,
            from,
            self.travel.as_ref(),
            self.homed,
            self.homing_on,
        ) {
            let code = match e {
                PathError::Malformed => ErrorCode::Malformed,
                PathError::HomeRequired => ErrorCode::HomeRequired,
                PathError::OutsideTravel => ErrorCode::OutsideTravel,
            };
            Self::error(out, code, &e.to_string());
            return;
        }
        self.motion_from = self.state;
        out.commands.push(ControllerCommand::MovePath {
            legs,
            homed: self.homed,
        });
        self.jog = Some(JogRun::held_by(peer, self.now));
        self.set(State::Jogging, out);
    }

    /// Why points are not read now, in a sentence for the `WrongState` error; `None` when they
    /// are (the states a settings read is taken in).
    #[must_use]
    pub fn points_read_refusal(&self) -> Option<String> {
        self.settings_read_refusal()
            .map(|s| s.replace("Settings are not read", "Points are not read"))
    }

    /// Why a write on `key` is refused now: the code and a sentence; `None` when it is taken.
    /// Taken in the states Zero is taken in; a stored position needs a homed machine when the
    /// controller homes (S4c-C12), every other write is relative and needs none.
    #[must_use]
    pub fn point_write_refusal(&self, key: PointKey, how: PointSet) -> Option<(ErrorCode, String)> {
        let idle_like = matches!(self.state, State::Idle | State::Ready | State::Done { .. })
            || (self.state == State::Paused && self.in_change_hold());
        if !idle_like {
            let cause = match self.state {
                State::Alarm => "Alarm.",
                State::Homing => "Homing.",
                State::Jogging => "Jogging.",
                State::Running | State::Paused => "A job is running.",
                State::Receiving => "A job is arriving.",
                State::Framing => "Framing.",
                State::Focusing => "Focus point.",
                State::Pulsing => "Pulse.",
                State::NoController => "No controller.",
                _ => "Not now.",
            };
            return Some((ErrorCode::WrongState, cause.to_owned()));
        }
        if let Some(word) = self
            .word
            .as_deref()
            .filter(|w| super::BUSY_WORDS.contains(w))
        {
            return Some((ErrorCode::WrongState, format!("Controller state: {word}.")));
        }
        let stored =
            matches!(key, PointKey::G28 | PointKey::G30) && matches!(how, PointSet::Here { .. });
        (stored && self.homing_on == Some(true) && !self.homed)
            .then(|| (ErrorCode::HomeRequired, "Home first.".to_owned()))
    }
}
