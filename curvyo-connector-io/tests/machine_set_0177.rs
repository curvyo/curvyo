//! `specs/0177` criteria 14, 29, 30, 42, 43, 45, 47, 53 to 56: machines are added, renamed and
//! removed while the connector runs. "Goes on" is a line count that grows after the change.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::path::Path;

use common::raw_client::AllMachines;
use common::service::fake_config;
use common::shop::{
    Shop, both_running, code_of, grbl, idle, long_job, machine, sim, started, text_of, until,
};
use curvyo_connector_core::addon::AddonConfig;
use curvyo_connector_core::cloud::EnrolFailure;
use curvyo_connector_core::log_chain::{entries, verify};
use curvyo_connector_core::{
    AddedMachine, ClientKind, ConfigEdit, ConnectorConfig, ConnectorMachine, ControllerConfig,
    ErrorCode, IntervalCall, JogAxis, JogDirection, JogStep, MachineId, Message, State,
};
use curvyo_connector_io::state_dir;
use serde_json::json;

fn fake(name: &str) -> ConnectorMachine {
    let controller = ControllerConfig::Fake {
        lines_per_second: 20,
        alarm_at_line: None,
        spindle: false,
    };
    machine(name, controller)
}

fn edit(edits: Vec<ConfigEdit>) -> Message {
    Message::EditConfig { edits }
}

fn rename(id: MachineId, from: &str, to: &str) -> ConfigEdit {
    ConfigEdit::Rename {
        id,
        from: from.into(),
        to: to.into(),
    }
}

/// The machines an accepted change added.
#[track_caller]
fn added(answer: Message) -> Vec<AddedMachine> {
    match answer {
        Message::ConfigApplied { token: None, added } => added,
        other => panic!("{other:?}"),
    }
}

fn apply(config: ConnectorConfig) -> Message {
    Message::ApplyConfig {
        config,
        client_name: "curvyoctl@test".into(),
    }
}

fn names(shop: &Shop) -> Vec<String> {
    let config = shop.config();
    config.machines.into_iter().map(|m| m.name).collect()
}

/// The lines of `admin.log` about the set of machines: event, name and detail.
fn told(dir: &Path) -> Vec<(String, String, String)> {
    let text = std::fs::read_to_string(dir.join("admin.log")).unwrap();
    assert!(verify(&text).intact(), "{text}");
    entries(&text)
        .lines()
        .map(|l| l.split('\t').map(str::to_owned).collect::<Vec<_>>())
        .filter(|f| f[1].starts_with("machine-") && !f[1].ends_with("-set"))
        .map(|f| (f[1].clone(), f[3].clone(), f[4].clone()))
        .collect()
}

fn files(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn heights() -> Message {
    Message::SetMachineConfig {
        config: json!({"format": 1, "laser": {"dialect": "laser-grbl"}}),
        base: None,
    }
}

fn tool_table(name: &str) -> Message {
    Message::SetToolTable {
        table: json!({"format": 1, "tools": [{"number": 7, "name": name}]}),
        base: None,
    }
}

#[test]
fn a_machine_comes_gets_a_name_and_goes_beside_a_running_job() {
    let (a, b) = (sim(), sim());
    let shop = Shop::new(vec![machine("Laser", grbl(&a))]);
    let mut client = shop.open(&shop.owner);
    let id_a = client.ids()[0];
    client.wait_state(id_a, State::Idle);
    client.run(id_a, "a.gcode", &long_job());
    let entry_a = shop.config().machines.remove(0);

    let mut wanted = machine("Router", grbl(&b));
    // The id is the connector's to give.
    wanted.id = Some(id_a);
    let made = added(client.ask_connector(&edit(vec![ConfigEdit::Add { machine: wanted }])));
    assert_eq!((made.len(), made[0].name.as_str()), (1, "Router"));
    let id_b = made[0].id;
    assert_ne!(id_b, id_a);
    // The same connection uses the new machine, and A's job never noticed.
    client.wait_state(id_b, State::Idle);
    client.gets_on(id_a);
    client.run(id_b, "b.gcode", &long_job());

    // A name is free to change while both run; id and folder stay.
    let answer = client.ask_connector(&edit(vec![rename(id_b, "Router", "Mill")]));
    assert_eq!(added(answer), []);
    assert_eq!(names(&shop), ["Laser", "Mill"]);
    assert_eq!(shop.config().machines[1].id, Some(id_b));
    assert!(shop.file(id_b, "machine.json").contains("Mill"));
    client.gets_on(id_a);
    client.gets_on(id_b);

    let made = added(client.ask_connector(&edit(vec![ConfigEdit::Add {
        machine: fake("Spare"),
    }])));
    let gone = vec![ConfigEdit::Remove { id: made[0].id }];
    assert_eq!(added(client.ask_connector(&edit(gone))), []);
    client.gets_on(id_a);
    client.gets_on(id_b);
    assert_eq!(shop.config().machines[0], entry_a, "A's entry is as it was");
    let events: Vec<_> = told(shop.dir.path())
        .into_iter()
        .map(|(event, name, _)| (event, name))
        .collect();
    let line = |event: &str, name: &str| (event.to_owned(), name.to_owned());
    assert_eq!(
        events,
        [
            line("machine-added", "Router"),
            line("machine-renamed", "Mill"),
            line("machine-added", "Spare"),
            line("machine-removed", "Spare"),
        ]
    );
}

#[test]
fn remove_is_refused_while_busy() {
    let (a, b) = (sim(), sim());
    let shop = Shop::two(&a, &b);
    let (mut client, id_a, id_b) = idle(&shop);
    let remove = |id| edit(vec![ConfigEdit::Remove { id }]);
    client.send(
        Some(id_b),
        &Message::Jog {
            axis: JogAxis::X,
            direction: JogDirection::Plus,
            step: JogStep::Ten,
            hold: true,
        },
    );
    client.wait_state(id_b, State::Jogging);
    let answer = client.refused(None, &remove(id_b));
    assert_eq!(text_of(&answer), "Plotter: The machine is moving.");
    client.send(Some(id_b), &Message::JogStop);
    client.wait_state(id_b, State::Idle);

    let job = client.run(id_b, "b.gcode", &long_job());
    let answer = client.refused(None, &remove(id_b));
    assert_eq!(code_of(&answer), ErrorCode::WrongState);
    let text = "Plotter: A job is running on this machine.";
    assert_eq!(text_of(&answer), text);
    // All or none: the new name of A is not taken either, nor is it by a whole file.
    let both = vec![
        rename(id_a, "Laser", "Mine"),
        ConfigEdit::Remove { id: id_b },
    ];
    assert_eq!(text_of(&client.refused(None, &edit(both))), text);
    let mut file = shop.config();
    file.machines.remove(1);
    assert_eq!(text_of(&client.refused(None, &apply(file))), text);
    assert_eq!(names(&shop), ["Laser", "Plotter"]);
    client.gets_on(id_b);

    // Stopped, it waits in the list to be continued.
    client.send(Some(id_b), &Message::Stop);
    client.status(id_b, |s| {
        matches!(common::state_of(s), State::Done { .. } | State::Idle)
    });
    let answer = client.refused(None, &remove(id_b));
    assert_eq!(
        text_of(&answer),
        "Plotter: Jobs are waiting on this machine."
    );
    client.send(Some(id_b), &Message::RemoveJob { job_id: job });
    client.next(|from, m| {
        from == Some(id_b) && matches!(m, Message::JobList { waiting, .. } if waiting.is_empty())
    });
    assert_eq!(added(client.ask_connector(&remove(id_b))), []);
    assert_eq!(names(&shop), ["Laser"]);
}

#[test]
fn last_machine_removed_stays_configured() {
    let shop = Shop::new(vec![fake("Laser")]);
    let mut client = shop.open(&shop.owner);
    let id = client.ids()[0];
    client.wait_state(id, State::Idle);
    let remove = edit(vec![ConfigEdit::Remove { id }]);
    assert_eq!(added(client.ask_connector(&remove)), []);
    drop(client);
    let shop = shop.restarted();
    assert_eq!(names(&shop), Vec::<String>::new(), "configured, and empty");
    let mut client = shop.open(&shop.owner);
    assert_eq!(client.ids(), []);
    assert_eq!(shop.server.state(), State::NoController);
    let add = ConfigEdit::Add {
        machine: fake("Laser"),
    };
    let made = added(client.ask_connector(&edit(vec![add])));
    assert_ne!(made[0].id, id, "an id is never given again");
    client.wait_state(made[0].id, State::Idle);
}

#[test]
fn a_removed_machine_leaves_its_records_and_backups_and_the_head_of_its_log() {
    let (a, b) = (sim(), sim());
    let shop = Shop::two(&a, &b);
    let (mut client, id_a, id_b) = idle(&shop);
    for (id, name) in [(id_a, "Drill A"), (id_b, "Drill B")] {
        client.ask(id, &tool_table(name));
        client.ask(id, &heights());
        client.ask(
            id,
            &Message::AddServiceTask {
                name: "Clean lens".into(),
                interval: IntervalCall::Tenths(10),
                units: false,
            },
        );
        let job = client.run(id, "x.gcode", &long_job());
        client.send(Some(id), &Message::Stop);
        client.status(id, |s| {
            matches!(common::state_of(s), State::Done { .. } | State::Idle)
        });
        client.send(Some(id), &Message::RemoveJob { job_id: job });
        client.next(|from, m| {
            from == Some(id) && matches!(m, Message::JobList { waiting, .. } if waiting.is_empty())
        });
    }
    let folder = |id: MachineId| shop.dir.path().join("machines").join(id.to_string());
    std::fs::create_dir_all(folder(id_b).join("backups")).unwrap();
    std::fs::write(folder(id_b).join("backups/config-1"), "old").unwrap();
    let kept_a = files(&folder(id_a));
    let phone = shop.open(&shop.member);
    let head = phone.listed[1].jobs_head.clone().unwrap();
    let remove = edit(vec![ConfigEdit::Remove { id: id_b }]);
    assert_eq!(added(client.ask_connector(&remove)), []);
    let late = client.refused(Some(id_b), &tool_table("Drill C"));
    assert_eq!(code_of(&late), ErrorCode::UnknownMachine);
    drop((client, phone));

    let line = (
        "machine-removed".to_owned(),
        "Plotter".to_owned(),
        format!("{id_b} last job log line n={} hash={}", head.n, head.hash),
    );
    assert_eq!(told(shop.dir.path()), std::slice::from_ref(&line));
    let shop = shop.restarted();
    assert_eq!(told(shop.dir.path()), [line], "told once");
    let machines = shop.dir.path().join("machines");
    assert_eq!(files(&machines), [id_a.to_string()]);
    assert_eq!(files(&machines.join(id_a.to_string())), kept_a);
    let aside = shop.dir.path().join("removed").join(id_b.to_string());
    assert_eq!(
        files(&aside),
        [
            "backups",
            "machine-config.json",
            "machine.json",
            "tool-table.json"
        ]
    );
    assert_eq!(files(&aside.join("backups")), ["config-1"]);
}

/// A removal that a power cut stopped, or an entry deleted by hand: finished once at the start.
#[test]
fn an_unclaimed_folder_is_removed_at_the_start_and_its_id_is_refused() {
    let shop = Shop::new(vec![fake("Laser"), fake("Router")]);
    let mut client = shop.open(&shop.owner);
    let [id_a, id_b] = client.ids()[..] else {
        panic!()
    };
    client.ask(id_b, &tool_table("Drill"));
    drop(client);
    shop.server.close();
    let dir = shop.dir.path().to_owned();
    let mut file = shop.config();
    let router = file.machines.remove(1);
    curvyo_connector_io::config_file::store(&dir, &file).unwrap();
    drop(shop.server);
    for _ in 0..2 {
        started(&dir, shop.hooks.path()).close();
        let lines = told(&dir);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0].1, "Router");
        let detail = &lines[0].2;
        assert!(detail.starts_with(&id_b.to_string()), "{detail}");
        assert!(detail.ends_with("local file"), "{detail}");
        assert_eq!(files(&dir.join("machines")), [id_a.to_string()]);
    }
    let aside = dir.join("removed").join(id_b.to_string());
    assert_eq!(files(&aside), ["machine.json", "tool-table.json"]);
    // The old id written back by hand is no way to its records.
    file.machines.push(router);
    curvyo_connector_io::config_file::store(&dir, &file).unwrap();
    let error = common::shop::try_start(&dir, shop.hooks.path())
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains(&id_b.to_string()), "{error}");
}

#[test]
fn a_whole_file_adds_and_removes() {
    let (a, b) = (sim(), sim());
    let shop = Shop::two(&a, &b);
    let (mut client, id_a, id_b) = idle(&shop);
    client.run(id_a, "a.gcode", &long_job());
    let mut file = shop.config();
    // Without ids the names say which is which.
    file.machines.iter_mut().for_each(|m| m.id = None);
    file.machines[1] = fake("Router");
    let made = added(client.ask_connector(&apply(file)));
    assert_eq!(made.len(), 1);
    assert_eq!(names(&shop), ["Laser", "Router"]);
    assert_eq!(shop.config().machines[0].id, Some(id_a));
    client.gets_on(id_a);
    client.wait_state(made[0].id, State::Idle);

    let mut file = shop.config();
    file.machines[1].id = Some(id_b);
    let answer = client.refused(None, &apply(file));
    assert_eq!(code_of(&answer), ErrorCode::UnknownMachine);
}

#[test]
fn a_fixed_machine_stays_and_another_may_come() {
    let mut fixed = fake("Laser");
    fixed.fixed = true;
    let shop = Shop::new(vec![fixed]);
    let mut client = shop.open(&shop.owner);
    let id = client.ids()[0];
    let reason = "fixed to this machine at the connector";
    let mut without = shop.config();
    without.machines.clear();
    for (message, field) in [
        (edit(vec![rename(id, "Laser", "Mine")]), "name"),
        (edit(vec![ConfigEdit::Remove { id }]), "machines"),
        (apply(without.clone()), "machines"),
    ] {
        let answer = client.refused(None, &message);
        assert_eq!(code_of(&answer), ErrorCode::InvalidConfig);
        assert_eq!(text_of(&answer), format!("{field}: {reason}"));
    }
    // Nor does `curvyoctl` on this computer drop it before the mark is lifted.
    let mut ctl = AllMachines::open_as(ClientKind::Ctl, &shop.address(), &shop.owner);
    let answer = ctl.refused(None, &apply(without));
    assert_eq!(code_of(&answer), ErrorCode::InvalidConfig);

    let mut marked = fake("Router");
    marked.fixed = true;
    let answer = client.refused(None, &edit(vec![ConfigEdit::Add { machine: marked }]));
    assert_eq!(code_of(&answer), ErrorCode::LockedAtConnector);
    let add = ConfigEdit::Add {
        machine: fake("Router"),
    };
    added(client.ask_connector(&edit(vec![add])));
    assert_eq!(names(&shop), ["Laser", "Router"]);
}

/// The first setup of a connector after its Reset, over the wire: the ids of its machines.
fn set_up(shop: &Shop, machines: Vec<ConnectorMachine>) -> (AllMachines, Vec<MachineId>) {
    let mut client = AllMachines::fresh(&shop.address());
    let mut config = fake_config(20);
    config.machines = machines;
    match client.ask_connector(&apply(config)) {
        Message::ConfigApplied {
            token: Some(_),
            added,
        } => (client, added.into_iter().map(|m| m.id).collect()),
        other => panic!("{other:?}"),
    }
}

#[test]
fn records_after_a_reset_go_to_the_machine_of_their_name() {
    let shop = Shop::new(vec![fake("Laser"), fake("Router")]);
    let mut client = shop.open(&shop.owner);
    let [laser, router] = client.ids()[..] else {
        panic!()
    };
    client.ask(laser, &tool_table("Pen"));
    client.ask(router, &tool_table("Drill"));
    drop(client);
    let reset = |shop: &Shop| {
        shop.server.close();
        state_dir::empty(shop.dir.path()).unwrap();
    };
    reset(&shop);
    let shop = shop.restarted();
    // Two machines before: a new name gets nothing, then or later.
    let (mut client, ids) = set_up(&shop, vec![fake("Cutter"), fake("router")]);
    assert!(!ids.contains(&laser) && !ids.contains(&router));
    assert_eq!(shop.file(ids[0], "tool-table.json"), "");
    assert!(shop.file(ids[1], "tool-table.json").contains("Drill"));
    let add = |name: &str| {
        edit(vec![ConfigEdit::Add {
            machine: fake(name),
        }])
    };
    let made = added(client.ask_connector(&add("Laser")));
    assert!(shop.file(made[0].id, "tool-table.json").contains("Pen"));
    drop(client);

    // One machine before: the first of the next setup gets them, whatever its name.
    let shop = Shop::new(vec![fake("Laser")]);
    let mut client = shop.open(&shop.owner);
    let id = client.ids()[0];
    client.ask(id, &tool_table("Pen"));
    drop(client);
    reset(&shop);
    let shop = shop.restarted();
    let (_client, ids) = set_up(&shop, vec![fake("One"), fake("Two")]);
    assert!(shop.file(ids[0], "tool-table.json").contains("Pen"));
    assert_eq!(shop.file(ids[1], "tool-table.json"), "");
}

/// Two kept folders of one name: the newer goes on, the records of the older are set aside.
#[test]
fn of_two_kept_machines_of_one_name_the_newer_goes_on() {
    let shop = Shop::new(vec![fake("Laser"), fake("Router")]);
    let mut client = shop.open(&shop.owner);
    let older = client.ids()[1];
    client.ask(older, &tool_table("Drill"));
    client.ask(older, &heights());
    drop(client);
    shop.server.close();
    state_dir::empty(shop.dir.path()).unwrap();
    let shop = shop.restarted();
    let (mut client, ids) = set_up(&shop, vec![fake("Laser"), fake("Mill")]);
    client.ask(ids[1], &tool_table("Saw"));
    // A new name of a machine is no way to the records kept under it.
    let answer = client.ask_connector(&edit(vec![rename(ids[1], "Mill", "Router")]));
    assert_eq!(added(answer), []);
    assert!(shop.file(ids[1], "tool-table.json").contains("Saw"));
    drop(client);
    shop.server.close();
    state_dir::empty(shop.dir.path()).unwrap();
    let shop = shop.restarted();
    let (_client, ids) = set_up(&shop, vec![fake("Router")]);
    assert!(shop.file(ids[0], "tool-table.json").contains("Saw"));
    let aside = shop.dir.path().join("removed").join(older.to_string());
    let table = std::fs::read_to_string(aside.join("tool-table.json")).unwrap();
    assert!(table.contains("Drill"));
    // Never the heights of one beside the tools of the other.
    assert_eq!(shop.file(ids[0], "machine-config.json"), "");
    assert!(aside.join("machine-config.json").exists());
}

/// An add-on switched on by hand is no job: the machine may go, and the pump goes off with it.
#[test]
fn an_add_on_switched_on_by_hand_ends_with_its_machine() {
    let mut router = fake("Router");
    router.addons = vec![AddonConfig {
        id: "air".into(),
        kind: "air-pump".into(),
        flow: true,
        hook: "record".into(),
        args: Vec::new(),
    }];
    let shop = Shop::new(vec![fake("Laser"), router]);
    let mut client = shop.open(&shop.owner);
    let id = client.ids()[1];
    client.wait_state(id, State::Idle);
    let config = json!({"format": 2, "outputs": [
        {"output": 1, "kind": "analog", "target": {"hook": {"id": "air", "safe": 0}}}
    ]});
    client.ask(id, &Message::SetMachineConfig { config, base: None });
    client.ask(id, &Message::GetAddons);
    let set = Message::SetOutput {
        output: 1,
        value: 50,
    };
    client.send(Some(id), &set);
    let calls = || {
        let text = std::fs::read_to_string(shop.hooks.path().join("record.out"));
        let of_it = format!("CURVYO_MACHINE={id}");
        text.unwrap_or_default()
            .split("--\n")
            .filter(|call| call.contains(&of_it))
            .filter_map(|call| {
                let event = call.lines().find_map(|l| l.strip_prefix("CURVYO_EVENT="))?;
                Some(event.to_owned())
            })
            .collect::<Vec<_>>()
    };
    until("the pump runs", || calls() == ["end", "start", "set"]);
    assert_eq!(
        added(client.ask_connector(&edit(vec![ConfigEdit::Remove { id }]))),
        []
    );
    assert_eq!(calls(), ["end", "start", "set", "end"]);
}

#[test]
fn several_machines_are_named_where_a_line_is_about_one() {
    let (a, b) = (sim(), sim());
    let shop = Shop::two(&a, &b);
    let (mut client, id_a, id_b) = both_running(&shop);
    let enrol = Message::Enrol {
        url: "wss://cloud.example.org".into(),
        replace: false,
    };
    client.send(None, &enrol);
    let failed = client
        .next(|_, m| matches!(m, Message::EnrolFailed { .. }))
        .1;
    let of = |busy: &[&str]| Message::EnrolFailed {
        reason: EnrolFailure::JobRunning,
        busy: busy.iter().map(|&n| n.to_owned()).collect(),
    };
    assert_eq!(failed, of(&["Laser", "Plotter"]));
    client.send(Some(id_b), &Message::Stop);
    client.status(id_b, |s| {
        matches!(common::state_of(s), State::Done { .. } | State::Idle)
    });
    client.gets_on(id_a);
    let lines: Vec<String> = shop.notices.try_iter().collect();
    let about = |job: &str| lines.iter().filter(|l| l.contains(job)).collect::<Vec<_>>();
    assert!(!about("b.gcode").is_empty(), "{lines:?}");
    assert!(
        about("b.gcode").iter().all(|l| l.starts_with("Plotter: ")),
        "{lines:?}"
    );
    assert!(
        about("a.gcode").iter().all(|l| l.starts_with("Laser: ")),
        "{lines:?}"
    );
}
