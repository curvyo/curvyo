//! The rules of a configuration change that hold no state: when it waits for a job or a motion, and
//! what the log says of it.

use curvyo_connector_core::{
    BusyCause, ConfigEdit, ConnectorConfig, ConnectorMachine, ErrorCode, State, busy_cause,
    busy_state,
};

use crate::admin_log::AdminEvent;
use crate::hub::Refused;

/// Whether a job is in hand: an enrolment waits (`specs/yccg-cloud` criterion 118). Homing counts,
/// because a job may home first.
pub(crate) fn job_in_hand(state: State) -> bool {
    state == State::Homing || busy_state(state) == Some(BusyCause::Job)
}

/// The refusal of a change while a job is in hand or the machine moves: swapping the link then
/// would leave the motion unstopped (`specs/crx6` criterion 8, ADR 0071 A16). `machine` names it on
/// a connector with several.
pub(super) fn refuse_while_busy(state: State, machine: Option<&str>) -> Result<(), Refused> {
    let why = match busy_state(state) {
        None => return Ok(()),
        Some(BusyCause::Job) => "A job is held or running",
        Some(cause) => cause.text(),
    };
    let whose = machine.map_or_else(String::new, |name| format!("{name}: "));
    Err(Refused {
        code: ErrorCode::WrongState,
        text: format!("{whose}{why}; the configuration is not changed."),
    })
}

/// Whether the machine is another one after the change, its name apart: such a change waits for
/// its job.
pub(crate) fn changes_setup(was: &ConnectorMachine, is: &ConnectorMachine) -> bool {
    ConnectorMachine {
        name: is.name.clone(),
        id: is.id,
        ..was.clone()
    } != *is
}

/// The refusal to remove the machine `was` in `state` with `waiting` jobs in its list (criterion
/// 29); `several` machines are named.
pub(super) fn refuse_removal(
    was: &ConnectorMachine,
    (state, waiting): (State, usize),
    several: bool,
) -> Result<(), Refused> {
    let Some(id) = was.id else { return Ok(()) };
    let Some(cause) = busy_cause(&ConfigEdit::Remove { id }, state, waiting) else {
        return Ok(());
    };
    let whose = if several {
        format!("{}: ", was.name)
    } else {
        String::new()
    };
    Err(Refused {
        code: ErrorCode::WrongState,
        text: format!("{whose}{}.", cause.text()),
    })
}

/// The `admin.log` lines of a change from `old` to `new`, whose ids are given: one for each
/// machine with a new name, one for the fields that changed, one for each new machine. A removed
/// machine's line is its remover's, who knows the end of its job log.
pub(crate) fn change_events(old: &ConnectorConfig, new: &ConnectorConfig) -> Vec<AdminEvent> {
    let machines = pairs(Some(old), new);
    let mut events = renamed(machines.iter().filter_map(|(was, is)| Some(((*was)?, *is))));
    let added = machines.iter().filter(|(was, _)| was.is_none());
    let added = added.filter_map(|(_, is)| {
        let (id, name) = (is.id?, is.name.clone());
        Some(AdminEvent::MachineAdded { id, name })
    });
    let added: Vec<AdminEvent> = added.collect();
    let fields = changed_fields(old, new);
    if !fields.is_empty()
        || (events.is_empty() && added.is_empty() && removed(old, new).next().is_none())
    {
        events.push(AdminEvent::ConfigChanged { fields });
    }
    events.extend(added);
    events
}

/// The machines of `old` that `new` does not have.
pub(crate) fn removed<'a>(
    old: &'a ConnectorConfig,
    new: &'a ConnectorConfig,
) -> impl Iterator<Item = &'a ConnectorMachine> {
    let stays = |was: &ConnectorMachine| was.id.is_some_and(|id| new.machine(id).is_some());
    old.machines.iter().filter(move |was| !stays(was))
}

/// The lines for the machines of `changes` (before, after) that got another name.
fn renamed<'a>(
    changes: impl Iterator<Item = (&'a ConnectorMachine, &'a ConnectorMachine)>,
) -> Vec<AdminEvent> {
    changes
        .filter(|(was, is)| was.name != is.name)
        .filter_map(|(was, is)| {
            Some(AdminEvent::MachineRenamed {
                id: is.id?,
                from: was.name.clone(),
                name: is.name.clone(),
            })
        })
        .collect()
}

/// The entries of `new`, whose ids are given, each with the one of `old` it means.
pub(super) fn pairs<'a>(
    old: Option<&'a ConnectorConfig>,
    new: &'a ConnectorConfig,
) -> Vec<(Option<&'a ConnectorMachine>, &'a ConnectorMachine)> {
    let of = |m: &ConnectorMachine| old?.machines.iter().find(|was| was.id == m.id);
    new.machines.iter().map(|m| (of(m), m)).collect()
}

/// The fields that differ between two configurations, for `admin.log`; a machine's field is there
/// once, whichever machine it is.
fn changed_fields(old: &ConnectorConfig, new: &ConnectorConfig) -> Vec<&'static str> {
    let machines = pairs(Some(old), new);
    let machine = |same: fn(&ConnectorMachine, &ConnectorMachine) -> bool| {
        machines
            .iter()
            .any(|(was, is)| was.is_some_and(|was| !same(was, is)))
    };
    let fields = [
        ("controller", machine(|a, b| a.controller == b.controller)),
        ("listen", old.listen != new.listen),
        (
            "require_home",
            machine(|a, b| a.require_home == b.require_home),
        ),
        ("log_level", old.log_level != new.log_level),
        ("advertise", old.advertise != new.advertise),
        ("name", old.name != new.name),
        ("owner", old.owner != new.owner),
        ("addons", machine(|a, b| a.addons == b.addons)),
        ("locks", machine(|a, b| a.locks == b.locks)),
        ("fixed", machine(|a, b| a.fixed == b.fixed)),
    ];
    fields
        .into_iter()
        .filter_map(|(name, differs)| differs.then_some(name))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crx6_a_change_is_refused_while_the_machine_homes_jogs_frames_focuses_or_pulses() {
        for state in [
            State::Homing,
            State::Jogging,
            State::Framing,
            State::Focusing,
            State::Pulsing,
        ] {
            let refused = refuse_while_busy(state, None).unwrap_err();
            assert_eq!(refused.code, ErrorCode::WrongState, "{state:?}");
            assert!(
                refused.text.starts_with("The machine is moving"),
                "{state:?}"
            );
        }
        for state in [State::Running, State::Paused, State::Ready] {
            let refused = refuse_while_busy(state, None).unwrap_err();
            assert!(
                refused.text.starts_with("A job is held or running"),
                "{state:?}"
            );
        }
        assert!(refuse_while_busy(State::Idle, None).is_ok());
    }
}
