//! How the job machine takes a settings write (ADR fv64): in which states the lines may go to the
//! controller. The wording is the read's (`settings_read.rs`).

use super::Machine;
use super::settings_read::state_words;
use crate::message::State;

impl Machine {
    /// Why a settings write is refused now, in a sentence for the `WrongState` error; `None` when
    /// it is taken. Taken in `Idle`, `Ready` and `Done`; refused in every other state, `Alarm`
    /// and `Receiving` included (a read is taken there, a write changes the controller).
    #[must_use]
    pub fn settings_write_refusal(&self) -> Option<String> {
        match self.state() {
            State::Idle | State::Ready | State::Done { .. } => None,
            other => Some(format!(
                "Settings are not written now: {}.",
                state_words(other)
            )),
        }
    }
}
