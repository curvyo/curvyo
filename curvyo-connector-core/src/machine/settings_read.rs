//! How the job machine takes a settings read (`specs/0174` J14): in which states a `$$` may go to
//! the controller. The read changes no state; the hub keeps the waiting connections.

use super::Machine;
use crate::message::State;

impl Machine {
    /// Why a settings read is refused now, in a sentence for the `WrongState` error; `None` when
    /// it is taken. Taken in `Idle`, `Receiving` (an upload moves nothing), `Ready`, `Done` and
    /// `Alarm` (GRBL answers `$$` in an alarm); refused while anything runs or moves.
    #[must_use]
    pub fn settings_read_refusal(&self) -> Option<String> {
        match self.state() {
            State::Idle | State::Receiving | State::Ready | State::Done { .. } | State::Alarm => {
                None
            }
            other => Some(format!(
                "Settings are not read now: {}.",
                state_words(other)
            )),
        }
    }
}

/// The cause a state gives for refusing a settings read or write, the words the panel greys its
/// buttons with.
pub(super) fn state_words(state: State) -> &'static str {
    match state {
        State::Idle | State::Ready | State::Done { .. } => "Idle",
        State::Receiving => "A job is being received",
        State::Alarm => "The machine is in Alarm",
        State::NoController => "No controller",
        State::Running => "A job is running",
        State::Paused => "A job is paused",
        State::AwaitingLocalStart => "A start waits for the button on the connector",
        State::Homing => "The controller is homing",
        State::Jogging => "The head is jogging",
        State::Framing => "A frame is running",
        State::Focusing => "The head moves to a focus point",
        State::Pulsing => "A focus pulse is firing",
    }
}
