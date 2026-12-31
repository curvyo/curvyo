//! The acts on a connector's machines (`specs/0177` criteria 15, 25, 27, 29, 42, 48, 61).

use super::*;
use crate::config::ControllerConfig;
use crate::local_settings::NetworkMachine;

const A: &str = "0b9a4c1e-8f4d-4e1b-9c55-2f6d7a3b1c01";
const B: &str = "0b9a4c1e-8f4d-4e1b-9c55-2f6d7a3b1c02";

fn machine(id: &str, kind: &str, state: Option<State>) -> Listed {
    let json = serde_json::json!({ "id": id, "name": "M", "kind": kind });
    let mut listed: Listed = serde_json::from_value(json).unwrap();
    listed.state = state;
    listed
}

fn owner() -> ListFacts {
    ListFacts {
        owner: Some(true),
        reachable: true,
        ..ListFacts::default()
    }
}

/// Criteria 25, 52, 54: who gets Add, rename and the trash, greyed or not at all.
#[test]
fn c25_owner_member_cloud_and_browser_controls() {
    let mut fixed = machine(B, "grbl-serial", Some(State::Running));
    fixed.fixed = true;
    let list = [machine(A, "grbl-serial", Some(State::Idle)), fixed];
    let of = |facts| {
        let c = controls(&list, facts);
        let row = &c.rows[0];
        (c.add, c.add_cause, c.line, row.slot, row.cause, row.rename)
    };
    assert_eq!(of(owner()), (true, None, None, Slot::Trash, None, true));
    let away = Some("Not connected");
    let gone = ListFacts {
        reachable: false,
        ..owner()
    };
    assert_eq!(of(gone), (true, away, None, Slot::Trash, away, false));
    let cloud = ListFacts {
        cloud: true,
        ..owner()
    };
    let path = Some("Use the local network for this");
    assert_eq!(of(cloud), (true, path, None, Slot::Trash, path, false));
    let browser = ListFacts {
        browser: true,
        ..cloud
    };
    assert_eq!(of(browser), (false, None, None, Slot::Empty, None, false));
    let member = ListFacts {
        owner: Some(false),
        ..owner()
    };
    let line = Some("Only an owner changes the connector setup.");
    assert_eq!(of(member), (false, None, line, Slot::Empty, None, false));
    let unpaired = ListFacts {
        owner: None,
        ..owner()
    };
    assert_eq!(of(unpaired), (false, None, None, Slot::Empty, None, false));
    let fixed = &controls(&list, owner()).rows[1];
    assert_eq!(
        (fixed.slot, fixed.cause, fixed.rename),
        (Slot::Lock, None, false)
    );
}

#[test]
fn c29_the_trash_is_greyed_while_a_job_runs_or_waits_or_the_machine_moves() {
    let cause = |state, waiting| {
        let mut one = machine(A, "grbl-serial", state);
        one.waiting = waiting;
        controls(&[one], owner()).rows[0].cause
    };
    let job = [
        State::Receiving,
        State::Ready,
        State::AwaitingLocalStart,
        State::Running,
        State::Paused,
    ];
    for state in job {
        assert_eq!(
            cause(Some(state), 1),
            Some("A job is running on this machine")
        );
    }
    let moving = [
        State::Homing,
        State::Jogging,
        State::Framing,
        State::Focusing,
        State::Pulsing,
    ];
    for state in moving {
        assert_eq!(cause(Some(state), 1), Some("The machine is moving"));
    }
    let waiting = Some("Jobs are waiting on this machine");
    assert_eq!(cause(Some(State::Idle), 1), waiting);
    assert_eq!(cause(None, 2), waiting, "a stopped connector's file");
    assert_eq!(cause(Some(State::Alarm), 0), None);
}

#[test]
fn c27_a_name_is_refused_in_the_connectors_words_and_a_preset_is_free() {
    let names = |list: &[&str]| list.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
    let others = names(&["Router", "Machine 1"]);
    for bad in ["", "x\u{7}", &"x".repeat(65)] {
        assert_eq!(name_fault(bad, &others), Some("1 to 64 characters"));
    }
    assert!(name_fault(A, &others).is_some());
    assert_eq!(
        name_fault("rOUTER", &others),
        Some("Another machine has this name")
    );
    assert_eq!(name_fault("Laser", &others), None);
    assert_eq!(free_name(None, &others), "Machine 2");
    assert_eq!(free_name(None, &names(&["Machine 2"])), "Machine 1");
    assert_eq!(free_name(Some("Ortur"), &others), "Ortur");
    assert_eq!(free_name(Some("Router"), &others), "Router 2");
    let long = "x".repeat(80);
    let first = free_name(Some(&long), &others);
    let second = free_name(Some(&long), &names(&[&first]));
    assert_eq!((first.len(), second.len()), (64, 64));
    assert!(second.ends_with(" 2"));
}

/// Two machines, a serial one and one on the network.
fn config() -> ConnectorConfig {
    let serial = LocalSettings {
        port: Some("/dev/ttyUSB0".into()),
        ..LocalSettings::default()
    };
    let mut config = serial.apply(None, "Shop");
    let mut second = config.machines[0].clone();
    "Router".clone_into(&mut second.name);
    second.controller = ControllerConfig::GrblTcp {
        host: "Mill.local".into(),
        port: 23,
        spindle: true,
        homing_timeout_s: 60,
    };
    config.machines.push(second);
    config.machines[0].id = A.parse().ok();
    config.machines[1].id = B.parse().ok();
    config
}

#[test]
fn c15_a_device_of_another_machine_is_named_under_each_of_its_names() {
    let taken = taken_devices(&config(), |_| vec!["/dev/serial/by-id/ch340".into()]);
    let serial = |own, port| used_by(&taken, own, port, None);
    assert_eq!(serial(B, "/dev/ttyUSB0").as_deref(), Some("Used by Shop"));
    assert_eq!(
        serial("", "/dev/serial/by-id/ch340").as_deref(),
        Some("Used by Shop")
    );
    assert_eq!(serial(A, "/dev/ttyUSB0"), None, "its own");
    let net = |own, host, port| used_by(&taken, own, "", Some((host, port)));
    assert_eq!(net(A, "MILL.local", 23).as_deref(), Some("Used by Router"));
    assert_eq!(net(A, "mill.local", 24), None);
    assert_eq!(net(B, "mill.local", 23), None);
}

/// Criteria 42, 58: a job stands in the way of its own machine's rows only.
#[test]
fn c58_only_a_changed_machine_row_waits_for_the_machine() {
    let config = config();
    let from = SetupRead::of(&config, config.machines[1].id);
    let shown = from.settings();
    let level = LocalSettings {
        listen_port: 7450,
        ..shown.clone()
    };
    let home = LocalSettings {
        require_home: true,
        network: Some(NetworkMachine {
            host: "10.0.0.2".into(),
            port: 23,
        }),
        ..level.clone()
    };
    let cause = |wanted: &_, state, several| apply_cause(&from, wanted, state, several);
    assert_eq!(cause(&level, State::Running, true), None);
    let running = Some("A job is running on this machine");
    assert_eq!(cause(&home, State::Running, true), running);
    assert_eq!(
        cause(&home, State::Running, false),
        Some("A job is running")
    );
    let moving = Some("The machine is moving");
    assert_eq!(cause(&home, State::Homing, true), moving);
    assert_eq!(cause(&home, State::Alarm, true), None);
}

#[test]
fn c61_only_a_machine_that_is_not_mine_can_be_added() {
    let laser = machine(A, "fake", None);
    let cutter = machine(B, "hpgl-serial", None);
    let facts = |bound: &[&str], open| MineFacts {
        bound: bound.iter().map(|id| (*id).to_owned()).collect(),
        open,
        families: ["laser", "plotter"].map(str::to_owned).to_vec(),
    };
    let both = [laser.clone(), cutter];
    assert_eq!(addable(&both, &facts(&[], false)), [true, true]);
    assert_eq!(addable(&both, &facts(&[B], true)), [true, false]);
    let one = [laser];
    assert_eq!(addable(&one, &facts(&[], false)), [true]);
    assert_eq!(addable(&one, &facts(&[], true)), [false]);
    let nameless = [machine("", "fake", None), machine(B, "duet-http", None)];
    let shown = addable(&nameless, &facts(&[], false));
    assert_eq!(shown, [false, false], "no id; a mill, switched off");
}

#[test]
fn c48_the_form_has_two_parts_once_the_pick_shows() {
    let parts = |here, pick, unbound| {
        let p = form_parts(here, pick, unbound);
        [p.name, p.log_level, p.machine]
    };
    assert_eq!(parts(true, false, false), [false, false, true]);
    assert_eq!(parts(false, false, false), [true, false, true]);
    assert_eq!(parts(true, true, false), [true, true, true]);
    assert_eq!(parts(false, true, true), [true, true, false]);
}

/// Criteria 15, 29: the connector's refusals in the words of the row.
#[test]
fn c15_29_a_refusal_of_a_race_names_its_cause() {
    use crate::config::device_holder;

    let mut config = config();
    config.machines[1].controller = config.machines[0].controller.clone();
    let refusal = config.check_devices(str::to_owned).unwrap_err().to_string();
    assert_eq!(device_holder(&refusal, "Router"), Some("Shop"));
    assert_eq!(device_holder(&refusal, "Shop"), Some("Router"));
    assert_eq!(device_holder("controller.baud: 0", "Shop"), None);
    let busy = "Router: Jobs are waiting on this machine.";
    assert_eq!(BusyCause::named_in(busy), Some(BusyCause::Waiting));
    assert_eq!(BusyCause::named_in("The connector is not set up."), None);
}
