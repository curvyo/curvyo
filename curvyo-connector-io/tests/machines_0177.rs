//! `specs/0177` criteria 1, 7 to 10, 12, 14, 16, 22, 38, 39, 42, 43 and 46: one connector drives
//! two GRBL simulators over TCP. Waiting is by status; "goes on" is a line count that grows after
//! the other machine's event, never a time.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::raw_client::AllMachines;
use common::shop::{
    Shop, both_running, code_of, grbl, idle, long_job, machine, sim, text_of, until,
};
use common::tcp_sim::TcpSim;
use common::{line_of, state_of};
use curvyo_connector_core::addon::AddonConfig;
use curvyo_connector_core::{
    ClientKind, ConfigEdit, ConnectorConfig, ConnectorFields, ConnectorMachine, ControllerConfig,
    ErrorCode, InputConfig, IntervalCall, JobMode, JobResult, JogAxis, JogDirection, JogStep,
    LogName, MachineFields, MachineId, Message, Millimetres, PointKey, PointSet, SettingWrite,
    State, WriteValue,
};
use serde_json::json;

/// A frame with the laser off.
const FRAME: &str = "G21\nG90\nM5\nM9\nG1 X5.000 Y0.000 F3000 S0\nG1 X5.000 Y5.000 F3000 S0\nG1 X0.000 Y0.000 F3000 S0\n";

#[test]
fn two_machines_listed_with_distinct_ids() {
    let (a, b) = (sim(), sim());
    let shop = Shop::two(&a, &b);
    let (mut client, id_a, id_b) = idle(&shop);
    assert_ne!(id_a, id_b);
    assert_eq!(
        shop.config()
            .machines
            .iter()
            .map(|m| m.id)
            .collect::<Vec<_>>(),
        [Some(id_a), Some(id_b)]
    );
    client.run(id_b, "b.gcode", &long_job());
    client.submit(id_b, "next.gcode", "G21\n");
    client.next(|from, m| {
        from == Some(id_b) && matches!(m, Message::JobList { waiting, .. } if waiting.len() == 1)
    });
    let mut phone = shop.open(&shop.member);
    phone.send(None, &Message::GetMachines);
    let list = phone.list();
    let told: Vec<_> = list
        .iter()
        .map(|m| (m.id, m.name.as_str(), m.kind.as_str(), m.waiting))
        .collect();
    assert_eq!(
        told,
        [
            (id_a, "Laser", "grbl-tcp", 0),
            (id_b, "Plotter", "grbl-tcp", 1)
        ]
    );
    assert_eq!(
        (list[0].state, list[1].state),
        (State::Idle, State::Running)
    );
    assert!(list[0].job.is_none());
    assert_eq!(list[1].job_name.as_deref(), Some("b.gcode"));
}

/// The kind decides first: `LinuxCNC`, Smoothieware and Duet have no `spindle` key and are mills.
#[test]
fn the_list_says_which_machines_are_mills() {
    let at = |kind: &str, more: serde_json::Value| -> ControllerConfig {
        let mut value = json!({"kind": kind, "host": "127.0.0.1", "port": 9});
        value
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        serde_json::from_value(value).unwrap()
    };
    let shop = Shop::new(vec![
        machine("Lathe", at("linuxcnc-rsh", json!({}))),
        machine("Router", at("smoothie-tcp", json!({"port": 10}))),
        machine("Printer", at("duet-http", json!({"port": 11}))),
        machine("Mill", at("grbl-tcp", json!({"port": 12, "spindle": true}))),
        machine("Laser", at("grbl-tcp", json!({"port": 13}))),
        machine(
            "Try out",
            serde_json::from_value(json!({"kind": "fake", "spindle": true})).unwrap(),
        ),
    ]);
    let client = shop.open(&shop.member);
    let spindles: Vec<_> = client.listed.iter().map(|m| m.spindle).collect();
    assert_eq!(spindles, [true, true, true, true, false, true]);
}

#[test]
fn two_jobs_run_at_once() {
    let (a, b) = (sim(), sim());
    let shop = Shop::two(&a, &b);
    let (mut client, id_a, id_b) = both_running(&shop);
    // Each gets on while the other runs: neither waits for the other.
    client.gets_on(id_a);
    client.gets_on(id_b);
    client.gets_on(id_a);
    let name = |m: &Message| match m {
        Message::Status { job: Some(job), .. } => job.job_id,
        other => panic!("{other:?}"),
    };
    let on_a = client.status(id_a, |_| true);
    let on_b = client.status(id_b, |_| true);
    assert_ne!(name(&on_a), name(&on_b));
}

#[test]
fn stop_of_a_leaves_b_running() {
    let (a, b) = (sim(), sim());
    let shop = Shop::two(&a, &b);
    let (mut client, id_a, id_b) = both_running(&shop);
    client.send(Some(id_a), &Message::Stop);
    client.wait_state(
        id_a,
        State::Done {
            result: JobResult::Stopped,
        },
    );
    client.gets_on(id_b);
}

#[test]
fn alarm_of_a_leaves_b() {
    let (a, b) = (sim(), sim());
    let shop = Shop::two(&a, &b);
    let (mut client, id_a, id_b) = both_running(&shop);
    a.sim.lock().unwrap().inject_alarm(1);
    client.wait_state(id_a, State::Alarm);
    client.gets_on(id_b);
}

#[test]
fn lost_controller_of_a_leaves_b() {
    let (a, b) = (sim(), sim());
    let shop = Shop::two(&a, &b);
    let (mut client, id_a, id_b) = both_running(&shop);
    a.refuse();
    let lost = client.wait_state(id_a, State::NoController);
    let Message::Status {
        detail: Some(detail),
        ..
    } = &lost
    else {
        panic!("{lost:?}");
    };
    assert!(detail.starts_with("Lost the controller"), "{detail}");
    client.gets_on(id_b);
}

/// The names in the list of `machine`, each with whether it was interrupted, as a client that
/// just came is told them.
fn names(shop: &Shop, machine: MachineId) -> Vec<(String, bool)> {
    let mut client = shop.open(&shop.member);
    let list = client.next(|from, m| from == Some(machine) && matches!(m, Message::JobList { .. }));
    match list.1 {
        Message::JobList { waiting, .. } => waiting
            .into_iter()
            .map(|e| (e.name.clone(), e.interrupted_at.is_some()))
            .collect(),
        _ => unreachable!(),
    }
}

/// The `jobs.log` of `machine` as the wire tells it.
fn log(client: &mut AllMachines, machine: MachineId) -> String {
    let answer = client.ask(
        machine,
        &Message::GetLog {
            log: LogName::Jobs,
            last: 50,
        },
    );
    match answer {
        Message::LogLines { lines, .. } => lines.join("\n"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn queue_log_and_continue_are_per_machine() {
    let (a, b) = (sim(), sim());
    let shop = Shop::two(&a, &b);
    let (mut client, id_a, id_b) = both_running(&shop);
    client.submit(id_b, "waits.gcode", "G21\n");
    client.next(|from, m| {
        from == Some(id_b) && matches!(m, Message::JobList { waiting, .. } if waiting.len() == 1)
    });
    a.refuse();
    client.wait_state(id_a, State::NoController);
    {
        // GRBL's planner runs out while the link is down (no software can undo that).
        let mut sim = a.sim.lock().unwrap();
        while sim.planner_busy() {
            sim.step();
        }
    }
    a.accept_again();
    client.wait_state(id_a, State::Idle);

    let on_a = [("a.gcode".to_owned(), true)];
    assert_eq!(names(&shop, id_a), on_a);
    assert_eq!(names(&shop, id_b), [("waits.gcode".to_owned(), false)]);
    client.send(Some(id_b), &Message::Stop);
    client.wait_state(
        id_b,
        State::Done {
            result: JobResult::Stopped,
        },
    );
    // A stopped job is one to continue, too: B's own.
    let on_b = [
        ("b.gcode".to_owned(), true),
        ("waits.gcode".to_owned(), false),
    ];
    assert_eq!(names(&shop, id_b), on_b);
    let check = |client: &mut AllMachines| {
        let (log_a, log_b) = (log(client, id_a), log(client, id_b));
        assert!(
            log_a.contains("a.gcode") && !log_a.contains("b.gcode"),
            "{log_a}"
        );
        assert!(
            log_b.contains("b.gcode") && !log_b.contains("a.gcode"),
            "{log_b}"
        );
    };
    check(&mut client);
    drop(client);

    let shop = shop.restarted();
    let (mut client, a_again, b_again) = idle(&shop);
    assert_eq!((a_again, b_again), (id_a, id_b), "the ids stay");
    assert_eq!(names(&shop, id_a), on_a);
    assert_eq!(names(&shop, id_b), on_b);
    check(&mut client);
    assert!(shop.file(id_a, "jobs.log").contains("a.gcode"));
    assert!(shop.file(id_b, "jobs.log").contains("b.gcode"));
    assert!(!shop.dir.path().join("jobs.log").exists());
    assert!(!shop.dir.path().join("jobs").exists());
}

#[test]
fn one_pairing_drives_all_and_member_cannot_edit() {
    let (a, b) = (sim(), sim());
    let shop = Shop::two(&a, &b);
    let (_owner, id_a, id_b) = idle(&shop);
    // The tablet paired once, while the connector had one machine.
    let mut tablet = shop.open(&shop.member);
    assert_eq!(tablet.ids(), [id_a, id_b]);
    for id in [id_a, id_b] {
        tablet.submit(id, "m.gcode", "G21\n");
        tablet.wait_state(id, State::Ready);
    }
    let before = shop.config();
    let rename = ConfigEdit::Rename {
        id: id_a,
        from: "Laser".into(),
        to: "Mine".into(),
    };
    let add = ConfigEdit::Add {
        machine: machine("Mill", grbl(&b)),
    };
    for edit in [rename, add, ConfigEdit::Remove { id: id_b }] {
        let answer = tablet.ask_connector(&Message::EditConfig { edits: vec![edit] });
        assert_eq!(code_of(&answer), ErrorCode::OwnerRequired);
    }
    assert_eq!(shop.config(), before);
}

/// One thing a machine keeps: how it is written and how it is read back.
type Record = (&'static str, Message, Message);

fn records() -> Vec<Record> {
    vec![
        (
            "machine config",
            Message::SetMachineConfig {
                config: json!({"format": 1, "laser": {"dialect": "laser-grbl", "header": ["M8"], "footer": ["M9"], "air": "none"}}),
                base: None,
            },
            Message::GetMachineConfig,
        ),
        (
            "tool table",
            Message::SetToolTable {
                table: json!({"format": 1, "tools": [{"number": 7, "name": "Drill 2 mm"}]}),
                base: None,
            },
            Message::GetToolTable,
        ),
        (
            "settings",
            Message::WriteSettings {
                rows: vec![SettingWrite {
                    key: "100".parse().unwrap(),
                    value: WriteValue::new("123.5").unwrap(),
                    base: None,
                }],
                reason: None,
                file_base: None,
            },
            Message::ReadSettings,
        ),
        (
            "value locks",
            Message::LockSettings {
                keys: vec!["101".parse().unwrap()],
                all: false,
            },
            Message::GetSettingsLocks,
        ),
        (
            "points",
            Message::SetPoint {
                key: PointKey::G55,
                how: PointSet::Values {
                    x: Some(Millimetres(12.0)),
                    y: None,
                    z: None,
                },
            },
            Message::ReadPoints,
        ),
        (
            "maintenance tasks",
            Message::AddServiceTask {
                name: "Clean lens".into(),
                interval: IntervalCall::Tenths(10),
                units: false,
            },
            Message::GetServiceTasks { units: false },
        ),
    ]
}

#[test]
fn records_do_not_cross() {
    let (a, b) = (sim(), sim());
    let shop = Shop::two(&a, &b);
    let (_, id_a, id_b) = idle(&shop);
    // Value locks are set with `curvyoctl` only.
    let mut client = AllMachines::open_as(ClientKind::Ctl, &shop.address(), &shop.owner);
    let sent_to_b = |b: &TcpSim| {
        let lines = b.sim.lock().unwrap().lines.clone();
        let mut own: Vec<_> = lines.into_iter().filter(|l| !l.starts_with('$')).collect();
        own.dedup();
        own
    };
    for (what, write, read) in records() {
        let before = (client.ask(id_a, &read), client.ask(id_b, &read));
        let wrote = client.ask(id_a, &write);
        assert!(!matches!(wrote, Message::Error { .. }), "{what}: {wrote:?}");
        assert_ne!(client.ask(id_a, &read), before.0, "{what} of A changed");
        assert_eq!(client.ask(id_b, &read), before.1, "{what} of B did not");
    }
    assert!(
        !sent_to_b(&b)
            .iter()
            .any(|l| l.starts_with("G10") || l.contains("=123.5")),
        "no write went to B"
    );
}

/// What the machine's add-on was last set to.
fn air(answer: &Message) -> Option<u8> {
    match answer {
        Message::Addons { addons, .. } => addons[0].value,
        other => panic!("{other:?}"),
    }
}

#[test]
fn outputs_and_the_jog_device_belong_to_one_machine() {
    let (a, b) = (sim(), sim());
    let with_air = |name, sim| ConnectorMachine {
        addons: vec![AddonConfig {
            id: "air".into(),
            kind: "air-pump".into(),
            flow: true,
            hook: "record".into(),
            args: Vec::new(),
        }],
        ..machine(name, grbl(sim))
    };
    let mut laser = with_air("Laser", &a);
    laser.inputs = vec![InputConfig {
        id: "dial".into(),
        hook: "dial".into(),
        args: Vec::new(),
    }];
    let shop = Shop::new(vec![laser, with_air("Plotter", &b)]);
    let (_, id_a, id_b) = idle(&shop);
    let mut ctl = AllMachines::open_as(ClientKind::Ctl, &shop.address(), &shop.owner);

    let output = json!({"format": 2, "outputs": [
        {"output": 1, "kind": "analog", "target": {"hook": {"id": "air", "safe": 0}}}
    ]});
    for id in [id_a, id_b] {
        let config = output.clone();
        ctl.ask(id, &Message::SetMachineConfig { config, base: None });
    }
    let of_b = air(&ctl.ask(id_b, &Message::GetAddons));
    ctl.ask(id_a, &Message::GetAddons);
    let set = Message::SetOutput {
        output: 1,
        value: 50,
    };
    ctl.send(Some(id_a), &set);
    ctl.next(|from, m| {
        from == Some(id_a) && matches!(m, Message::Addons { .. }) && air(m) == Some(50)
    });
    assert_ne!(of_b, Some(50));
    assert_eq!(air(&ctl.ask(id_b, &Message::GetAddons)), of_b);

    let armed = |answer: Message| matches!(answer, Message::JogArm { armed: true, .. });
    assert!(armed(ctl.ask(id_a, &Message::ArmJog)));
    assert!(!armed(ctl.ask(id_b, &Message::GetJogArm)));
    // The device's program is told of the machine it jogs only, and cannot name the other.
    let mut dial = AllMachines::open_as(ClientKind::Hook, &shop.address(), &shop.hook_token());
    assert_eq!(dial.ids(), [id_a]);
    let jog = Message::Jog {
        axis: JogAxis::X,
        direction: JogDirection::Plus,
        step: JogStep::One,
        hold: false,
    };
    let refused = dial.refused(Some(id_b), &jog);
    assert_eq!(code_of(&refused), ErrorCode::UnknownMachine);
    dial.send(None, &jog);
    until("the jog reached A", || {
        a.sim
            .lock()
            .unwrap()
            .lines
            .iter()
            .any(|l| l.starts_with("$J="))
    });
    assert!(
        !b.sim
            .lock()
            .unwrap()
            .lines
            .iter()
            .any(|l| l.starts_with("$J="))
    );
}

/// The edit that turns Require Home of machine `i` on and gives it 90 s to home.
fn require_home(config: &ConnectorConfig, i: usize) -> Message {
    let machine = &config.machines[i];
    let from = MachineFields::of(machine);
    Message::EditConfig {
        edits: vec![ConfigEdit::Set {
            id: machine.id.unwrap(),
            to: MachineFields {
                require_home: true,
                controller: match from.controller.clone() {
                    ControllerConfig::GrblTcp {
                        host,
                        port,
                        spindle,
                        ..
                    } => ControllerConfig::GrblTcp {
                        host,
                        port,
                        spindle,
                        homing_timeout_s: 90,
                    },
                    other => other,
                },
            },
            from,
        }],
    }
}

#[test]
fn edit_of_b_keeps_a_running() {
    let (a, b) = (sim(), sim());
    let shop = Shop::two(&a, &b);
    let (mut client, id_a, id_b) = idle(&shop);
    client.run(id_a, "a.gcode", &long_job());
    let config = shop.config();

    let refused = client.ask_connector(&require_home(&config, 0));
    assert_eq!(code_of(&refused), ErrorCode::WrongState);
    assert!(text_of(&refused).starts_with("Laser: "), "{refused:?}");
    assert_eq!(shop.config(), config);

    let taken = client.ask_connector(&require_home(&config, 1));
    assert!(matches!(taken, Message::ConfigApplied { .. }), "{taken:?}");
    let now = shop.config();
    assert_eq!(now.machines[0], config.machines[0], "A is as it was");
    assert_ne!(now.machines[1], config.machines[1]);
    // B's controller is another one now: only its link starts again.
    let mut b_new = MachineFields::of(&shop.config().machines[1]);
    let from = b_new.clone();
    b_new.controller = ControllerConfig::Fake {
        lines_per_second: 20,
        alarm_at_line: None,
        spindle: false,
    };
    let old = ConnectorFields::of(&config);
    let edits = vec![
        ConfigEdit::Set {
            id: id_b,
            from,
            to: b_new,
        },
        ConfigEdit::Rename {
            id: id_a,
            from: "Laser".into(),
            to: "Big laser".into(),
        },
        ConfigEdit::Connector {
            to: ConnectorFields {
                name: "Shop".into(),
                ..old.clone()
            },
            from: old,
        },
    ];
    let taken = client.ask_connector(&Message::EditConfig { edits });
    assert!(matches!(taken, Message::ConfigApplied { .. }), "{taken:?}");
    client.wait_state(id_b, State::Idle);
    client.gets_on(id_a);
    let homes: Vec<_> = shop
        .config()
        .machines
        .iter()
        .map(|m| m.require_home)
        .collect();
    assert_eq!(homes, [false, true]);
}

#[test]
fn no_start_between_check_and_connector_action() {
    let (a, b) = (sim(), sim());
    let shop = Shop::two(&a, &b);
    let exits = shop.server.take_exits().unwrap();
    let (mut client, id_a, id_b) = idle(&shop);
    client.run(id_a, "a.gcode", &long_job());
    let refused = client.ask_connector(&Message::Shutdown {
        stop_running: false,
    });
    assert_eq!(code_of(&refused), ErrorCode::WrongState);
    assert!(text_of(&refused).contains(" on Laser;"), "{refused:?}");
    // The refusal opened the machines again.
    let on_b = client.submit(id_b, "b.gcode", &long_job());
    client.wait_state(id_b, State::Ready);

    let mut other = shop.open(&shop.owner);
    other.wait_state(id_b, State::Ready);
    let answer = client.ask_connector(&Message::Shutdown { stop_running: true });
    assert_eq!(answer, Message::ShuttingDown);
    // The program did not end yet; B takes no start any more, A's job is the exit's to stop.
    let late = other.ask(id_b, &Message::Start { job_id: on_b });
    assert_eq!(code_of(&late), ErrorCode::WrongState);
    assert_eq!(state_of(&other.status(id_b, |_| true)), State::Ready);
    exits.recv_timeout(common::WAIT).unwrap();
    assert_eq!(shop.server.stop_for_exit().as_deref(), Some("a.gcode"));
    shop.server.await_exit_stop();
    let end = other.status(id_a, |s| state_of(s) != State::Running);
    assert!(line_of(&end) > 0, "{end:?}");
}

#[test]
fn four_machines_and_two_apps_are_all_answered() {
    let fake = |name| {
        machine(
            name,
            ControllerConfig::Fake {
                lines_per_second: 20,
                alarm_at_line: None,
                spindle: false,
            },
        )
    };
    let shop = Shop::new(vec![fake("One"), fake("Two"), fake("Three"), fake("Four")]);
    // A connection for the commands and one for the watch of each of four profiles, twice.
    let mut clients: Vec<_> = (0..16)
        .map(|i| shop.open(if i < 8 { &shop.owner } else { &shop.member }))
        .collect();
    for client in &mut clients {
        for id in client.ids() {
            client.wait_state(id, State::Idle);
        }
    }
}

/// A frame loop (`specs/0140`) belongs to machine A: its keep-alives and its end reach no other
/// machine, a Stop of B does not touch it, and the close of its connection is the frame stop of A
/// alone, while the job another client runs on B goes on.
#[test]
fn a_frame_loop_on_a_leaves_b_untouched() {
    let (a, b) = (sim(), sim());
    let shop = Shop::two(&a, &b);
    let (mut other, id_a, id_b) = idle(&shop);
    other.run(id_b, "b.gcode", &long_job());
    let mut client = shop.open(&shop.owner);
    let loop_id = client.frame_loop(id_a, FRAME);
    let keep = Message::FrameKeep { job_id: loop_id };

    // The loop's id at B is nobody's: refused there, and nothing changes on either machine.
    let end = Message::FrameLoopEnd { job_id: loop_id };
    for message in [&keep, &end] {
        client.send(Some(id_a), &keep);
        client.send(Some(id_b), message);
        let (from, refusal) = client.next(|_, m| matches!(m, Message::Error { .. }));
        assert_eq!(
            (from, code_of(&refusal)),
            (Some(id_b), ErrorCode::WrongState)
        );
    }
    client.send(Some(id_a), &keep);
    assert_eq!(state_of(&client.status(id_a, |_| true)), State::Framing);
    client.gets_on(id_b);

    // B's Stop, then a new job there: A frames on.
    client.send(Some(id_a), &keep);
    client.send(Some(id_b), &Message::Stop);
    client.status(id_b, |s| matches!(state_of(s), State::Done { .. }));
    client.send(Some(id_a), &keep);
    assert_eq!(state_of(&client.status(id_a, |_| true)), State::Framing);
    other.run(id_b, "b2.gcode", &long_job());

    drop(client);
    other.status(id_a, |s| state_of(s) != State::Framing);
    other.gets_on(id_b);
}

/// A fake controller that stands for a mill takes a mill's jobs and refuses a laser's, as every
/// other controller does by its kind (UX review 6).
#[test]
fn a_fake_mill_takes_spindle_jobs() {
    let fake = json!({"kind": "fake", "spindle": true});
    let shop = Shop::new(vec![machine(
        "Try out",
        serde_json::from_value(fake).unwrap(),
    )]);
    let mut client = shop.open(&shop.owner);
    let id = client.listed[0].id;
    // The app greys Send by what the machine's entry says it drives.
    let told = client.listed[0].controller.as_ref().and_then(|c| c.mode);
    assert_eq!(told, Some(JobMode::Spindle));
    client.submit_as(id, JobMode::Laser, "G21\n");
    client.next(|_, m| matches!(m, Message::JobRejected { .. }));
    let job = client.submit_as(id, JobMode::Spindle, "G21\n");
    client.next(|_, m| matches!(m, Message::JobAccepted { job_id, .. } if *job_id == job));
}
