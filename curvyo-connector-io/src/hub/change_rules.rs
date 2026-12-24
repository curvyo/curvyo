//! The rules of a configuration change that hold no state: when it waits for a job or a motion, and
//! which fields it changes.

use curvyo_connector_core::{ConnectorConfig, ErrorCode, State};

use super::Refused;

/// Whether a job is held or running: a configuration change waits (A16).
pub(crate) fn job_in_hand(state: State) -> bool {
    matches!(
        state,
        State::Receiving
            | State::Ready
            | State::AwaitingLocalStart
            | State::Homing
            | State::Running
            | State::Paused
    )
}

/// Whether the machine moves for a jog, a frame, a go to point or its pulse: swapping the link
/// then would leave the motion unstopped (`specs/crx6` criterion 8, ADR 0071 A16).
fn machine_moving(state: State) -> bool {
    matches!(
        state,
        State::Jogging | State::Framing | State::Focusing | State::Pulsing
    )
}

/// The refusal of a change while a job is in hand or the machine moves.
pub(super) fn refuse_while_busy(state: State) -> Result<(), Refused> {
    let why = if job_in_hand(state) {
        "A job is held or running"
    } else if machine_moving(state) {
        "The machine is moving"
    } else {
        return Ok(());
    };
    Err(Refused {
        code: ErrorCode::WrongState,
        text: format!("{why}; the configuration is not changed."),
    })
}

/// The top-level fields that differ between two configurations, for `admin.log`.
pub(super) fn changed_fields(old: &ConnectorConfig, new: &ConnectorConfig) -> Vec<&'static str> {
    let mut fields = Vec::new();
    if old.controller != new.controller {
        fields.push("controller");
    }
    if old.listen != new.listen {
        fields.push("listen");
    }
    if old.require_home != new.require_home {
        fields.push("require_home");
    }
    if old.log_level != new.log_level {
        fields.push("log_level");
    }
    if old.advertise != new.advertise {
        fields.push("advertise");
    }
    if old.name != new.name {
        fields.push("name");
    }
    if old.owner != new.owner {
        fields.push("owner");
    }
    if old.addons != new.addons {
        fields.push("addons");
    }
    if old.locks != new.locks {
        fields.push("locks");
    }
    if old.fixed != new.fixed {
        fields.push("fixed");
    }
    fields
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crx6_a_change_is_refused_while_the_machine_jogs_frames_focuses_or_pulses() {
        for state in [
            State::Jogging,
            State::Framing,
            State::Focusing,
            State::Pulsing,
        ] {
            let refused = refuse_while_busy(state).unwrap_err();
            assert_eq!(refused.code, ErrorCode::WrongState, "{state:?}");
            assert!(
                refused.text.starts_with("The machine is moving"),
                "{state:?}"
            );
        }
        for state in [State::Running, State::Paused, State::Ready, State::Homing] {
            let refused = refuse_while_busy(state).unwrap_err();
            assert!(
                refused.text.starts_with("A job is held or running"),
                "{state:?}"
            );
        }
        assert!(refuse_while_busy(State::Idle).is_ok());
    }
}
