//! `specs/0177-connector-multi-machine` criteria 29, 42, 54 and 56 as pure rules.

#![allow(clippy::unwrap_used)]

use curvyo_connector_core::{
    BusyCause, ConfigEdit, ConnectorConfig, ConnectorFields, ControllerConfig, EditRefused,
    MachineFields, MachineId, State, Uuid, apply_edits, busy_cause, match_machines,
};

fn id(n: u128) -> MachineId {
    MachineId::new(Uuid::from_u128(n))
}

fn config() -> ConnectorConfig {
    let text = format!(
        "format = 12\nname = \"PC\"\n\
         [[machines]]\nid = \"{}\"\nname = \"Laser\"\n[machines.controller]\nkind = \"fake\"\n\
         [[machines]]\nid = \"{}\"\nname = \"Router\"\nfixed = true\n\
         [machines.controller]\nkind = \"fake\"\n",
        id(1),
        id(2)
    );
    toml::from_str(&text).unwrap()
}

fn fields(pace: u32, require_home: bool) -> MachineFields {
    MachineFields {
        controller: ControllerConfig::Fake {
            lines_per_second: pace,
            alarm_at_line: None,
            spindle: false,
        },
        require_home,
    }
}

fn rename(of: u128, from: &str, to: &str) -> ConfigEdit {
    ConfigEdit::Rename {
        id: id(of),
        from: from.to_owned(),
        to: to.to_owned(),
    }
}

#[test]
fn busy_refuses_only_that_machine() {
    let set = ConfigEdit::Set {
        id: id(1),
        from: fields(20, false),
        to: fields(30, false),
    };
    let remove = ConfigEdit::Remove { id: id(1) };
    assert_eq!(set.disturbs(), Some(id(1)));
    for (state, cause) in [
        (State::Running, BusyCause::Job),
        (State::AwaitingLocalStart, BusyCause::Job),
        (State::Jogging, BusyCause::Moving),
        (State::Homing, BusyCause::Moving),
    ] {
        assert_eq!(busy_cause(&set, state, 0), Some(cause), "{state:?}");
        assert_eq!(busy_cause(&remove, state, 0), Some(cause), "{state:?}");
        // Adding, renaming and the connector's keys never wait for a job.
        assert_eq!(busy_cause(&rename(1, "Laser", "L"), state, 0), None);
    }
    assert_eq!(
        busy_cause(&remove, State::Idle, 1),
        Some(BusyCause::Waiting)
    );
    assert_eq!(busy_cause(&set, State::Idle, 1), None);
    assert_eq!(busy_cause(&remove, State::Idle, 0), None);
}

#[test]
fn fixed_machine_refuses_rename_and_remove() {
    let config = config();
    let refused = |edit| apply_edits(&config, &[edit]).unwrap_err().to_string();
    assert_eq!(
        refused(rename(2, "Router", "Mill")),
        "name: fixed to this machine at the connector"
    );
    assert!(
        refused(ConfigEdit::Remove { id: id(2) })
            .ends_with("fixed to this machine at the connector")
    );
    assert!(
        refused(ConfigEdit::Set {
            id: id(2),
            from: fields(20, false),
            to: fields(30, false),
        })
        .starts_with("controller.lines_per_second:")
    );
    // Require Home stays editable, the connector's name is free and the neighbour is not fixed.
    let from = ConnectorFields::of(&config);
    let mut to = from.clone();
    to.name = "Workshop".to_owned();
    let changed = apply_edits(
        &config,
        &[
            ConfigEdit::Connector { from, to },
            ConfigEdit::Set {
                id: id(2),
                from: fields(20, false),
                to: fields(20, true),
            },
            rename(1, "Laser", "Big laser"),
        ],
    )
    .unwrap();
    assert_eq!(changed.name, "Workshop");
    assert_eq!(changed.machines[0].name, "Big laser");
    assert_eq!(changed.machines[0].id, Some(id(1)));
    assert!(changed.machines[1].require_home);
}

#[test]
fn a_stale_or_broken_edit_changes_nothing() {
    let config = config();
    let stale = [rename(1, "Laser", "A"), rename(1, "Laser", "B")];
    assert_eq!(apply_edits(&config, &stale), Err(EditRefused::Changed));
    let gone = [ConfigEdit::Remove { id: id(9) }];
    assert_eq!(
        apply_edits(&config, &gone),
        Err(EditRefused::UnknownMachine)
    );
    let taken = [rename(1, "Laser", "router")];
    assert!(matches!(
        apply_edits(&config, &taken),
        Err(EditRefused::Invalid(_))
    ));
}

#[test]
fn file_entries_match_by_id_then_name() {
    let current = config();
    let mut file = current.clone();
    file.machines.swap(0, 1);
    file.machines[1].id = None;
    file.machines[1].name = "laser".to_owned();
    match_machines(&current, &mut file).unwrap();
    assert_eq!(file.machines[1].id, Some(id(1)));

    let mut file = current.clone();
    file.machines[0].id = None;
    file.machines[0].name = "Cutter".to_owned();
    match_machines(&current, &mut file).unwrap();
    assert_eq!(file.machines[0].id, None, "a new machine");

    let mut file = current.clone();
    file.machines[0].id = Some(id(9));
    assert_eq!(
        match_machines(&current, &mut file),
        Err(EditRefused::UnknownMachine)
    );

    let mut one = current.clone();
    one.machines.truncate(1);
    let mut file = one.clone();
    file.machines[0].id = None;
    file.machines[0].name = "Renamed by hand".to_owned();
    match_machines(&one, &mut file).unwrap();
    assert_eq!(file.machines[0].id, Some(id(1)));
}
