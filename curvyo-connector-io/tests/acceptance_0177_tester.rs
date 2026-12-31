//! `specs/0177` criteria 2, 3, 4, 5, 7 to 10, 12, 14, 15, 17, 22, 29, 30, 47, 50, 55 and 56,
//! written from the specification against a connector in this process with GRBL simulators over
//! TCP and the fake controller. Every wait is for a state or an event, never for a time.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]
// Three machines are x, y, z and their simulators a, b, c.
#![allow(clippy::many_single_char_names, clippy::items_after_statements)]

mod common;

use std::time::Instant;

use common::raw_client::{AllMachines, Raw, raw};
use common::service::fake_config;
use common::shop::{Shop, code_of, grbl, idle, long_job, machine, sim, text_of};
use common::{WAIT, state_of};
use curvyo_connector_core::{
    ClientKind, ConfigEdit, ConnectorConfig, ConnectorFields, ConnectorMachine, ControllerConfig,
    ErrorCode, JobResult, LogName, MachineFields, MachineId, Message, State,
};
use curvyo_connector_io::{config_file, machine_dir, state_dir};
use serde_json::{Value, json};

fn fake(name: &str) -> ConnectorMachine {
    machine(
        name,
        ControllerConfig::Fake {
            lines_per_second: 20,
            alarm_at_line: None,
            spindle: false,
        },
    )
}

fn edit(edit: ConfigEdit) -> Message {
    Message::EditConfig { edits: vec![edit] }
}

#[track_caller]
fn accepted(client: &mut AllMachines, message: &Message) -> Vec<MachineId> {
    match client.ask_connector(message) {
        Message::ConfigApplied { added, .. } => added.into_iter().map(|a| a.id).collect(),
        other => panic!("{other:?}"),
    }
}

fn connector_toml(shop: &Shop) -> Vec<u8> {
    std::fs::read(shop.dir.path().join("connector.toml")).unwrap()
}

/// The names in the waiting list of `id`, as a client that just came is told them.
fn listed_jobs(shop: &Shop, id: MachineId) -> Vec<String> {
    let mut client = shop.open(&shop.member);
    let found = client.next(|from, m| from == Some(id) && matches!(m, Message::JobList { .. }));
    match found.1 {
        Message::JobList { waiting, .. } => waiting.into_iter().map(|e| e.name).collect(),
        _ => unreachable!(),
    }
}

fn job_log(client: &mut AllMachines, id: MachineId) -> String {
    let get = Message::GetLog {
        log: LogName::Jobs,
        last: 50,
    };
    match client.ask(id, &get) {
        Message::LogLines { lines, .. } => lines.join("\n"),
        other => panic!("{other:?}"),
    }
}

/// Criteria 7 to 10 with a third machine: a Stop, an alarm, and the third goes on.
#[test]
fn c07_to_c10_three_machines_fail_one_by_one_and_the_last_goes_on() {
    let (a, b, c) = (sim(), sim(), sim());
    let shop = Shop::new(vec![
        machine("Laser", grbl(&a)),
        machine("Plotter", grbl(&b)),
        machine("Router", grbl(&c)),
    ]);
    let mut client = shop.open(&shop.owner);
    let [x, y, z] = client.ids()[..] else {
        panic!()
    };
    for id in [x, y, z] {
        client.wait_state(id, State::Idle);
        client.run(id, &format!("{id}.gcode"), &long_job());
    }
    client.send(Some(x), &Message::Stop);
    client.wait_state(
        x,
        State::Done {
            result: JobResult::Stopped,
        },
    );
    client.gets_on(y);
    client.gets_on(z);
    b.sim.lock().unwrap().inject_alarm(1);
    client.wait_state(y, State::Alarm);
    client.gets_on(z);
    c.refuse();
    client.wait_state(z, State::NoController);
    client.wait_state(y, State::Alarm);
    c.accept_again();
}

/// Criteria 14, 30 and 55: the machine in the middle goes, the two beside it run on, their
/// folders and `admin.log` stay.
#[test]
fn c14_removing_the_middle_of_three_machines_touches_no_other() {
    let (a, c) = (sim(), sim());
    let shop = Shop::new(vec![
        machine("Laser", grbl(&a)),
        fake("Spare"),
        machine("Router", grbl(&c)),
    ]);
    let mut client = shop.open(&shop.owner);
    let [x, y, z] = client.ids()[..] else {
        panic!()
    };
    for id in [x, z] {
        client.wait_state(id, State::Idle);
        client.run(id, "n.gcode", &long_job());
    }
    let tables = |shop: &Shop| [x, z].map(|id| shop.file(id, "tool-table.json"));
    for (id, tool) in [(x, "Pen"), (z, "Drill")] {
        client.ask(
            id,
            &Message::SetToolTable {
                table: json!({"format": 1, "tools": [{"number": 7, "name": tool}]}),
                base: None,
            },
        );
    }
    let held = tables(&shop);
    assert!(
        held[0].contains("Pen") && held[1].contains("Drill"),
        "{held:?}"
    );
    let before = shop.config();
    assert_eq!(
        accepted(&mut client, &edit(ConfigEdit::Remove { id: y })),
        []
    );
    client.gets_on(x);
    client.gets_on(z);
    let now = shop.config();
    assert_eq!(
        now.machines,
        [before.machines[0].clone(), before.machines[2].clone()]
    );
    assert_eq!(tables(&shop), held);
    assert!(
        !shop
            .dir
            .path()
            .join("machines")
            .join(y.to_string())
            .exists()
    );
    let admin = std::fs::read_to_string(shop.dir.path().join("admin.log")).unwrap();
    assert_eq!(admin.matches("\tmachine-removed\t").count(), 1, "{admin}");
}

/// Criterion 12: after a restart each machine has its own waiting jobs and its own log.
#[test]
fn c12_a_restart_keeps_each_machines_queue_and_log_apart() {
    let (a, b) = (sim(), sim());
    let shop = Shop::two(&a, &b);
    let (mut client, x, y) = idle(&shop);
    for (id, name) in [(x, "alpha"), (y, "bravo")] {
        client.run(id, &format!("{name}-runs.gcode"), &long_job());
        let job_id = client.submit(id, &format!("{name}-waits.gcode"), "G21\n");
        client.next(|from, m| {
            from == Some(id) && matches!(m, Message::JobAccepted { job_id: j, .. } if *j == job_id)
        });
        client.send(Some(id), &Message::Stop);
        client.wait_state(
            id,
            State::Done {
                result: JobResult::Stopped,
            },
        );
    }
    let before = [listed_jobs(&shop, x), listed_jobs(&shop, y)];
    drop(client);
    let shop = shop.restarted();
    let mut client = shop.open(&shop.owner);
    assert_eq!(client.ids(), [x, y], "the same ids in the same order");
    for (i, (id, own, other)) in [(x, "alpha", "bravo"), (y, "bravo", "alpha")]
        .into_iter()
        .enumerate()
    {
        let jobs = listed_jobs(&shop, id);
        assert_eq!(jobs, before[i]);
        assert!(
            jobs.iter().any(|n| n == &format!("{own}-waits.gcode")),
            "{jobs:?}"
        );
        assert!(jobs.iter().all(|n| n.starts_with(own)), "{jobs:?}");
        let log = job_log(&mut client, id);
        assert!(log.contains(own) && !log.contains(other), "{log}");
    }
}

/// Criteria 4 and 5: with two machines nothing is guessed, and nothing happens.
#[test]
fn c04_c05_two_machines_need_a_name_and_a_wrong_name_runs_nothing() {
    let (a, b) = (sim(), sim());
    let shop = Shop::two(&a, &b);
    let (mut client, x, y) = idle(&shop);
    let job = client.submit(y, "b.gcode", &long_job());
    client.wait_state(y, State::Ready);
    let answer = client.refused(None, &Message::Start { job_id: job });
    assert!(text_of(&answer).contains("Name a machine"), "{answer:?}");
    let unknown: MachineId = "33333333-3333-4333-8333-333333333333".parse().unwrap();
    let answer = client.refused(Some(unknown), &Message::Start { job_id: job });
    assert_eq!(code_of(&answer), ErrorCode::UnknownMachine);
    assert!(text_of(&answer).contains("Unknown machine"), "{answer:?}");
    let answer = client.refused(Some(x), &Message::GetMachines);
    assert_eq!(code_of(&answer), ErrorCode::Malformed, "{answer:?}");
    client.wait_state(y, State::Ready);
    client.wait_state(x, State::Idle);
}

/// Criteria 4 and 30: a connector with no machine is configured, stays empty over a restart and
/// refuses a machine's request.
#[test]
fn c04_c30_a_connector_without_a_machine_says_so() {
    let shop = Shop::new(vec![fake("Laser")]);
    let mut client = shop.open(&shop.owner);
    let id = client.ids()[0];
    client.wait_state(id, State::Idle);
    accepted(&mut client, &edit(ConfigEdit::Remove { id }));
    drop(client);
    let shop = shop.restarted();
    let mut client = shop.open(&shop.owner);
    assert_eq!(client.ids(), []);
    let answer = client.refused(None, &Message::Stop);
    assert!(
        text_of(&answer).contains("No machine on this connector"),
        "{answer:?}"
    );
    let text = String::from_utf8(connector_toml(&shop)).unwrap();
    assert!(text.contains("format = 12"), "{text}");
}

/// Criterion 3 over the wire: a taken, empty, long or id-shaped name changes nothing.
#[test]
fn c03_a_bad_name_is_refused_by_add_and_rename() {
    let shop = Shop::new(vec![fake("Laser"), fake("Router")]);
    let mut client = shop.open(&shop.owner);
    let [x, y] = client.ids()[..] else { panic!() };
    let file = connector_toml(&shop);
    let long = "n".repeat(65);
    let id_like = "33333333-3333-4333-8333-333333333333";
    for name in ["LASER", "", long.as_str(), id_like] {
        let add = edit(ConfigEdit::Add {
            machine: fake(name),
        });
        client.refused(None, &add);
        let rename = edit(ConfigEdit::Rename {
            id: y,
            from: "Router".into(),
            to: name.into(),
        });
        client.refused(None, &rename);
    }
    assert_eq!(connector_toml(&shop), file);
    // Another case of its own name takes no other machine's.
    let own = edit(ConfigEdit::Rename {
        id: x,
        from: "Laser".into(),
        to: "LASER".into(),
    });
    accepted(&mut client, &own);
    assert_eq!(shop.config().machines[0].name, "LASER");
    assert_eq!(shop.config().machines[0].id, Some(x));
}

/// Criteria 15 and 26: a port in use is refused for Add and for a change, the running machine is
/// not disturbed.
#[test]
fn c15_a_port_in_use_is_refused_by_add_and_set() {
    let (a, b) = (sim(), sim());
    let shop = Shop::two(&a, &b);
    let (mut client, x, y) = idle(&shop);
    client.run(x, "a.gcode", &long_job());
    let file = connector_toml(&shop);
    let add = edit(ConfigEdit::Add {
        machine: machine("Mill", grbl(&a)),
    });
    let answer = client.refused(None, &add);
    assert!(
        text_of(&answer).contains("Laser") && text_of(&answer).contains("Mill"),
        "{answer:?}"
    );
    let from = MachineFields::of(&shop.config().machines[1]);
    let set = edit(ConfigEdit::Set {
        id: y,
        to: MachineFields {
            controller: grbl(&a),
            ..from.clone()
        },
        from,
    });
    client.refused(None, &set);
    assert_eq!(connector_toml(&shop), file);
    client.gets_on(x);
}

/// Criterion 50: one stale value refuses the whole Apply.
#[test]
fn c50_one_stale_value_writes_nothing_of_a_batch() {
    let shop = Shop::new(vec![fake("Laser"), fake("Router")]);
    let mut client = shop.open(&shop.owner);
    let y = client.ids()[1];
    let file = connector_toml(&shop);
    let config = shop.config();
    let now = ConnectorFields::of(&config);
    let good = ConfigEdit::Connector {
        to: ConnectorFields {
            name: "Renamed shop".into(),
            ..now.clone()
        },
        from: now,
    };
    let held = MachineFields::of(&config.machines[1]);
    let stale = ConfigEdit::Set {
        id: y,
        from: MachineFields {
            require_home: true,
            ..held.clone()
        },
        to: held,
    };
    client.refused(
        None,
        &Message::EditConfig {
            edits: vec![good, stale],
        },
    );
    assert_eq!(connector_toml(&shop), file);
}

/// Criterion 29: every state the criterion names keeps the machine, also between the two
/// presses, and the other machine can still go.
#[test]
fn c29_ready_paused_waiting_for_a_start_and_queued_all_keep_the_machine() {
    let (a, b) = (sim(), sim());
    let shop = Shop::two(&a, &b);
    let (mut owner, x, y) = idle(&shop);
    let mut member = shop.open(&shop.member);
    let remove = edit(ConfigEdit::Remove { id: y });
    #[track_caller]
    fn kept(client: &mut AllMachines, remove: &Message, cause: &str) {
        let answer = client.refused(None, remove);
        assert!(text_of(&answer).contains(cause), "{answer:?}");
    }
    let running = "A job is running on this machine";

    let job = member.submit(y, "m.gcode", &long_job());
    owner.wait_state(y, State::Ready);
    kept(&mut owner, &remove, running);
    member.send(Some(y), &Message::Start { job_id: job });
    owner.wait_state(y, State::AwaitingLocalStart);
    kept(&mut owner, &remove, running);
    owner.send(Some(y), &Message::Start { job_id: job });
    owner.wait_state(y, State::Running);
    owner.send(Some(y), &Message::Pause);
    owner.wait_state(y, State::Paused);
    kept(&mut owner, &remove, running);
    owner.send(Some(y), &Message::Stop);
    owner.wait_state(
        y,
        State::Done {
            result: JobResult::Stopped,
        },
    );
    kept(&mut owner, &remove, "Jobs are waiting on this machine");
    assert_eq!(shop.config().machines.len(), 2);
    accepted(&mut owner, &edit(ConfigEdit::Remove { id: x }));
    assert_eq!(shop.config().machines[0].id, Some(y));
}

/// Criteria 47 and 55: records set aside by Remove are never picked up again, also not by the
/// same name after a Reset.
#[test]
fn c47_c55_a_removed_machines_tools_never_come_back() {
    let shop = Shop::new(vec![fake("Laser"), fake("Router")]);
    let mut client = shop.open(&shop.owner);
    let [laser, router] = client.ids()[..] else {
        panic!()
    };
    for (id, tool) in [(laser, "Pen"), (router, "Drill")] {
        client.ask(
            id,
            &Message::SetToolTable {
                table: json!({"format": 1, "tools": [{"number": 7, "name": tool}]}),
                base: None,
            },
        );
    }
    accepted(&mut client, &edit(ConfigEdit::Remove { id: router }));
    drop(client);
    shop.server.close();
    state_dir::empty(shop.dir.path()).unwrap();
    let shop = shop.restarted();
    let mut client = AllMachines::fresh(&shop.address());
    let mut config = fake_config(20);
    config.machines = vec![fake("Laser"), fake("Router")];
    let ids = accepted(
        &mut client,
        &Message::ApplyConfig {
            config,
            client_name: "curvyoctl@test".into(),
        },
    );
    assert!(!ids.contains(&laser) && !ids.contains(&router), "new ids");
    assert!(shop.file(ids[0], "tool-table.json").contains("Pen"));
    assert_eq!(shop.file(ids[1], "tool-table.json"), "");
}

/// Criterion 56: a one-machine file with neither id nor the old name is that machine.
#[test]
fn c56_a_one_machine_file_without_an_id_means_that_machine() {
    let shop = Shop::new(vec![fake("Laser")]);
    let mut client = shop.open(&shop.owner);
    let id = client.ids()[0];
    client.wait_state(id, State::Idle);
    let mut file: ConnectorConfig = shop.config();
    file.machines = vec![fake("Another name")];
    let added = accepted(
        &mut client,
        &Message::ApplyConfig {
            config: file,
            client_name: "curvyoctl@test".into(),
        },
    );
    assert_eq!(added, [], "no machine was added");
    assert_eq!(shop.config().machines[0].id, Some(id));
    assert_eq!(shop.config().machines[0].name, "Another name");
}

fn say(socket: &mut Raw, value: &Value) {
    socket
        .send(tungstenite::Message::text(value.to_string()))
        .unwrap();
}

fn hear(socket: &mut Raw) -> Value {
    let deadline = Instant::now() + WAIT;
    while Instant::now() < deadline {
        if let tungstenite::Message::Text(text) = socket.read().unwrap() {
            return serde_json::from_str(text.as_str()).unwrap();
        }
    }
    panic!("silence");
}

/// Frames up to the first of type `kind`, none of which may tell of a machine.
#[track_caller]
fn hear_without_machines(socket: &mut Raw, kind: &str) -> Value {
    loop {
        let frame = hear(socket);
        if frame["type"] == kind {
            return frame;
        }
        assert_ne!(frame["type"], "Machines", "{frame}");
        assert_ne!(frame["type"], "Status", "{frame}");
    }
}

fn greeted(address: &str, protocol: u32) -> Raw {
    let mut socket = raw(address);
    hear_without_machines(&mut socket, "Hello");
    say(
        &mut socket,
        &json!({"type": "Hello", "protocol": protocol, "software": "curvyo-app", "version": "1"}),
    );
    socket
}

/// Criterion 22: nothing about machines before the login, then one entry per machine.
#[test]
fn c22_nothing_before_the_login_and_one_entry_per_machine_after_it() {
    let (a, b) = (sim(), sim());
    let shop = Shop::two(&a, &b);
    let mut socket = greeted(&shop.address(), 2);
    hear_without_machines(&mut socket, "Welcome");
    say(&mut socket, &json!({"type": "GetMachines"}));
    hear_without_machines(&mut socket, "Error");
    say(
        &mut socket,
        &json!({"type": "Auth", "token": shop.member.to_hex().as_str()}),
    );
    hear_without_machines(&mut socket, "Authenticated");
    let list = loop {
        let frame = hear(&mut socket);
        if frame["type"] == "Machines" {
            break frame;
        }
    };
    let machines = list["machines"].as_array().unwrap();
    assert_eq!(machines.len(), 2);
    for m in machines {
        for key in ["id", "name", "kind", "state", "waiting"] {
            assert!(!m[key].is_null(), "{key}: {m}");
        }
    }
}

/// Criterion 22 (and `adrs.md` MM5, "No port is in it"): a member's list names no port.
#[test]
fn c22_the_list_of_a_member_names_no_port() {
    let (a, b) = (sim(), sim());
    let shop = Shop::two(&a, &b);
    let (_owner, _, _) = idle(&shop);
    let member = shop.open(&shop.member);
    for machine in &member.listed {
        let port = machine.controller.as_ref().and_then(|c| c.port.as_deref());
        assert_eq!(port, None, "{}", machine.name);
    }
}

/// Criterion 17: protocol 1 is refused, and what it sends next starts nothing.
#[test]
fn c17_a_client_of_protocol_one_starts_no_job() {
    let shop = Shop::new(vec![fake("Laser")]);
    let mut client = shop.open(&shop.owner);
    let id = client.ids()[0];
    client.wait_state(id, State::Idle);
    let job = client.submit(id, "held.gcode", &long_job());
    client.wait_state(id, State::Ready);
    let mut old = greeted(&shop.address(), 1);
    let error = hear_without_machines(&mut old, "Error");
    assert!(
        error["message"].as_str().unwrap().contains("Update Curvyo"),
        "{error}"
    );
    // The connector may have closed the socket already: then nothing can be sent at all.
    let auth = json!({"type": "Auth", "token": shop.owner.to_hex().as_str()});
    let start = json!({"type": "Start", "job_id": job});
    for frame in [auth, start] {
        if old
            .send(tungstenite::Message::text(frame.to_string()))
            .is_err()
        {
            break;
        }
    }
    // Until the connector closes it, or answers: no `Authenticated`.
    while let Ok(frame) = old.read() {
        if let tungstenite::Message::Text(text) = frame {
            let value: Value = serde_json::from_str(text.as_str()).unwrap();
            assert_ne!(value["type"], "Authenticated", "{value}");
            if value["type"] == "Error" {
                break;
            }
        }
    }
    let after = client.status(id, |_| true);
    assert_eq!(state_of(&after), State::Ready, "{after:?}");
}

/// Criterion 2: every old fixture reads as one machine named after the connector, its id stays
/// over restarts and no byte of the file moves; what is written afterwards is format 12.
#[test]
fn c02_every_old_file_is_one_machine_with_a_stable_id_and_is_not_rewritten() {
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/config");
    let mut formats = Vec::new();
    for entry in std::fs::read_dir(&fixtures).unwrap().map(Result::unwrap) {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "toml") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let old: toml::Value = toml::from_str(&text).unwrap();
        formats.push(old["format"].as_integer().unwrap());
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("connector.toml"), &text).unwrap();
        let ids: Vec<_> = (0..3)
            .map(|_| {
                let mut config = config_file::load(dir.path()).unwrap().unwrap();
                let (folders, _) = machine_dir::claim_all(dir.path(), &mut config).unwrap();
                assert_eq!(folders.len(), 1, "{path:?}");
                assert_eq!(config.machines.len(), 1, "{path:?}");
                assert_eq!(config.machines[0].name, config.name, "{path:?}");
                assert_eq!(config.machines[0].id, Some(folders[0].id), "{path:?}");
                folders[0].id
            })
            .collect();
        assert_eq!(ids, [ids[0]; 3], "{path:?}");
        let on_disk = std::fs::read_to_string(dir.path().join("connector.toml")).unwrap();
        assert_eq!(on_disk, text, "{path:?}");

        let mut config = config_file::load(dir.path()).unwrap().unwrap();
        machine_dir::claim_all(dir.path(), &mut config).unwrap();
        config_file::store(dir.path(), &config).unwrap();
        let written = std::fs::read_to_string(dir.path().join("connector.toml")).unwrap();
        assert!(written.contains("format = 12"), "{path:?}: {written}");
        let mut again = config_file::load(dir.path()).unwrap().unwrap();
        let (folders, _) = machine_dir::claim_all(dir.path(), &mut again).unwrap();
        assert_eq!(folders[0].id, ids[0], "{path:?}");
        assert_eq!(again.machines, config.machines, "{path:?}");
    }
    formats.sort_unstable();
    formats.dedup();
    assert!(formats.len() >= 8, "{formats:?}");
}

/// Criterion 16: the role decides, not the program.
#[test]
fn c16_a_member_with_curvyoctl_adds_no_machine() {
    let shop = Shop::new(vec![fake("Laser")]);
    let mut ctl = AllMachines::open_as(ClientKind::Ctl, &shop.address(), &shop.member);
    let add = edit(ConfigEdit::Add {
        machine: fake("Router"),
    });
    let answer = ctl.refused(None, &add);
    assert_eq!(code_of(&answer), ErrorCode::OwnerRequired);
    assert_eq!(shop.config().machines.len(), 1);
}
