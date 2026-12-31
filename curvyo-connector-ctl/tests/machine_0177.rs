//! `specs/0177` criteria 32, 33, 45, 56 and 57: `curvyoctl` against a connector with two
//! machines. Jobs run slowly enough to outlast every test; nothing is timed.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::Instant;

use common::{Computer, Connector, WAIT, app_pairs, code_of, computer, connector, wait_idle};
use curvyo_connector_core::{Message, State};
use curvyo_connector_io::client::{CONNECT_TIMEOUT, Connection, DEFAULT_PORT, open_listed};
use curvyo_connector_io::token::Token;

const HEAD: &str = "format = 12\nname = \"workshop-laser\"\nowner = \"Marc\"\n";

/// The `[[machines]]` entry of a fake machine.
fn entry(name: &str) -> String {
    format!(
        "\n[[machines]]\nname = \"{name}\"\n\n[machines.controller]\nkind = \"fake\"\nlines_per_second = 20\n"
    )
}

/// A connector with the machines `Laser` and `Router`, set up from `marc`.
fn rig() -> (Connector, Computer) {
    let connector = connector();
    let mut marc = computer("marc-laptop");
    let file = format!("{HEAD}{}{}", entry("Laser"), entry("Router"));
    std::fs::write(&marc.config, file).unwrap();
    marc.setup(&connector);
    (connector, marc)
}

/// An app of an owner.
fn app(connector: &Connector, marc: &mut Computer) -> Token {
    let code = code_of(&marc.ok(&["pair", "--name", "Desk", "--owner"]));
    app_pairs(connector, &code)
}

/// Runs a long job on the machine called `name`.
fn run_job(connector: &Connector, token: &Token, name: &str, job: &str) -> Connection {
    let mut app = open_listed(
        &connector.address(),
        DEFAULT_PORT,
        connector.server.spki(),
        token,
        CONNECT_TIMEOUT,
    )
    .unwrap();
    let id = app.machines.iter().find(|m| m.name == name).unwrap().id;
    app.pick(id, Instant::now() + WAIT).unwrap();
    wait_idle(&mut app);
    let text = "G1 X1\n".repeat(2000);
    let sent = app.send_job(job, &text, Instant::now() + WAIT).unwrap();
    let start = Message::Start {
        job_id: sent.job_id,
    };
    app.command(&start, State::Ready).unwrap();
    app
}

/// The id `get-config` prints for the machine called `name`.
fn id_of(marc: &mut Computer, name: &str) -> String {
    let config: toml::Table = toml::from_str(&marc.ok(&["get-config"])).unwrap();
    let machines = config["machines"].as_array().unwrap();
    let found = machines.iter().find(|m| m["name"].as_str() == Some(name));
    found.unwrap()["id"].as_str().unwrap().to_owned()
}

/// Criteria 4, 32, 33: every command about a machine takes `--machine`, before or after it, and
/// none guesses one.
#[test]
fn c32_every_machine_command_takes_machine_and_none_guesses() {
    let (_connector, mut marc) = rig();
    let commands: [&[&str]; 12] = [
        &["status"],
        &["confirm-start"],
        &["stop"],
        &["unlock"],
        &["jobs"],
        &["points", "list"],
        &["goto", "--x", "1"],
        &["hook", "remove", "dial"],
        &["jog", "status"],
        &["settings", "get"],
        &["tools", "print"],
        &["fixed", "on"],
    ];
    for command in commands {
        let after = [command, &["--machine", "Mill"]].concat();
        let before = [&["--machine", "Mill"], command].concat();
        for line in [after, before] {
            let ran = marc.run(&line);
            assert_eq!(ran.code, 2, "{line:?}: {ran:?}");
            assert_eq!(
                ran.err, "curvyoctl: no machine is called Mill; the machines: Laser, Router\n",
                "{line:?}"
            );
        }
        if command == ["status"] {
            continue;
        }
        let ran = marc.run(command);
        assert_eq!(ran.code, 2, "{command:?}: {ran:?}");
        assert_eq!(
            ran.err, "curvyoctl: Name a machine with --machine: Laser, Router\n",
            "{command:?}"
        );
    }
}

/// Criterion 32: the commands about the connector and the offline ones refuse `--machine`; the
/// former work on a connector with several machines without it.
#[test]
fn c32_connector_and_offline_commands_refuse_machine() {
    let (connector, mut marc) = rig();
    for command in [
        "identify",
        "ports",
        "apply-config",
        "get-config",
        "audit",
        "pair",
        "clients",
        "revoke",
        "reset",
        "rotate",
        "log",
        "enrol",
        "cloud",
        "login",
        "logout",
        "whoami",
        "analyse",
        "version",
    ] {
        let ran = marc.run(&[command, "--machine", "Laser"]);
        assert_eq!(ran.code, 2, "{command}: {ran:?}");
        let want = format!("curvyoctl: {command} takes no --machine\n");
        assert!(ran.err.starts_with(&want), "{command}: {}", ran.err);
    }
    for command in [
        "identify",
        "ports",
        "get-config",
        "audit",
        "clients",
        "cloud",
        "whoami",
    ] {
        marc.ok(&[command]);
    }
    let code = code_of(&marc.ok(&["pair", "--name", "Phone"]));
    app_pairs(&connector, &code);
    marc.ok(&["revoke", "Phone"]);
    // A second computer logs in with an owner's code and sees both machines.
    let code = code_of(&marc.ok(&["pair", "--name", "Desk", "--owner"]));
    let mut second = computer("desk-laptop");
    second.ok(&["login", &connector.address(), "--code", &code]);
    let status = second.ok(&["status"]);
    assert!(status.contains("Machine: Laser\n"), "{status}");
    assert!(status.contains("Machine: Router\n"), "{status}");
    marc.ok(&["rotate", "--confirm", "workshop-laser"]);
    marc.ok(&["get-config"]);
}

/// Criteria 22 and 33: `status` prints every machine; with `--machine`, by name or id, one.
#[test]
fn c33_status_prints_all_machines_or_the_named_one() {
    let (connector, mut marc) = rig();
    let token = app(&connector, &mut marc);
    let _laser = run_job(&connector, &token, "Laser", "a.gcode");
    let all = marc.ok(&["status"]);
    let [laser, router] = ["Laser", "Router"].map(|n| id_of(&mut marc, n));
    let head = format!(
        "Connector: workshop-laser, belongs to Marc\n\nMachine: Laser\nId:      {laser}\nKind:    Laser (fake)\nState:   Running, line "
    );
    assert!(all.starts_with(&head), "{all}");
    assert!(all.contains("Job:     a.gcode, 2,000 lines\n"), "{all}");
    let tail = format!("\nMachine: Router\nId:      {router}\nKind:    Laser (fake)\nState:   ");
    assert!(all.contains(&tail), "{all}");
    for wanted in ["router", router.as_str()] {
        let one = marc.ok(&["status", "--machine", wanted]);
        assert!(one.contains("Machine:    Router\n"), "{one}");
        assert!(!one.contains("Laser\nId"), "{one}");
        assert!(!one.contains("a.gcode"), "{one}");
    }
}

/// Criteria 8, 32 and 43: `stop` stops the named machine only and nothing without a name; `jobs`
/// reads that machine's log; a reset names every job it stops.
#[test]
fn c32_stop_jobs_and_reset_speak_of_the_named_machine() {
    let (connector, mut marc) = rig();
    let token = app(&connector, &mut marc);
    let _laser = run_job(&connector, &token, "Laser", "a.gcode");
    let _router = run_job(&connector, &token, "Router", "b.gcode");
    assert_eq!(marc.run(&["stop"]).code, 2);
    for name in ["Laser", "Router"] {
        let status = marc.ok(&["status", "--machine", name]);
        assert!(status.contains("State:      Running"), "{status}");
    }
    let stopped = marc.ok(&["stop", "--machine", "Router"]);
    assert!(stopped.starts_with("Stopped b.gcode at line "), "{stopped}");
    let laser = marc.ok(&["status", "--machine", "Laser"]);
    assert!(laser.contains("State:      Running"), "{laser}");
    let jobs = marc.ok(&["jobs", "--machine", "Router"]);
    assert!(
        jobs.contains("b.gcode") && !jobs.contains("a.gcode"),
        "{jobs}"
    );
    let reset = marc.ok(&["reset", "--confirm", "workshop-laser"]);
    assert!(
        reset.starts_with("Stopped a.gcode on Laser at line "),
        "{reset}"
    );
    assert!(!reset.contains("b.gcode"), "{reset}");
}

/// Criterion 57: `tools apply` on one machine leaves the other's table as it was.
#[test]
fn c57_tools_apply_touches_one_machine() {
    let (_connector, mut marc) = rig();
    let table = |number: u8| {
        format!(
            "{{\"format\":1,\"tools\":[{{\"number\":{number},\"name\":\"T\",\"tool_id\":\"T\"}}]}}"
        )
    };
    for (name, number) in [("Laser", 5), ("Router", 7)] {
        let file = marc.home.path().join(format!("{name}.json"));
        std::fs::write(&file, table(number)).unwrap();
        let file = file.display().to_string();
        marc.ok(&["tools", "apply", &file, "--machine", name]);
    }
    for (name, number) in [("Laser", "\"number\": 5"), ("Router", "\"number\": 7")] {
        let printed = marc.ok(&["tools", "print", "--machine", name]);
        assert!(printed.contains(number), "{name}: {printed}");
    }
}

/// Criteria 32 and 54: `fixed` marks the named machine only.
#[test]
fn c32_fixed_marks_the_named_machine_only() {
    let (_connector, mut marc) = rig();
    assert_eq!(
        marc.ok(&["fixed", "on", "--machine", "Router"]),
        "Router on workshop-laser is fixed to this machine.\n"
    );
    let status = marc.ok(&["status"]);
    let (laser, router) = status.split_once("Machine: Router").unwrap();
    assert!(!laser.contains("Fixed:"), "{status}");
    assert!(router.contains("Fixed:   yes"), "{status}");
}

/// Criteria 56 and 45: `get-config` and `apply-config` carry the whole list; a dropped machine is
/// removed, a new one added, an unknown id refused, and the logs stay intact.
#[test]
fn c56_the_file_carries_the_list_and_removing_is_no_tampering() {
    let (connector, mut marc) = rig();
    let token = app(&connector, &mut marc);
    let _laser = run_job(&connector, &token, "Laser", "a.gcode");
    let written = marc.ok(&["get-config"]);
    assert_eq!(written.matches("[[machines]]").count(), 2, "{written}");
    let file = marc.config.display().to_string();
    let apply = |marc: &mut Computer, text: &str| {
        std::fs::write(&marc.config, text).unwrap();
        marc.run(&["apply-config", "-f", &file])
    };

    let unknown = written.replace(
        &id_of(&mut marc, "Router"),
        "99999999-9999-4999-8999-999999999999",
    );
    let ran = apply(&mut marc, &unknown);
    assert_eq!(ran.err, "curvyoctl: workshop-laser: Unknown machine\n");

    let laser_only = written.split("\n[[machines]]").take(2).collect::<Vec<_>>();
    let router_only = format!(
        "{}\n[[machines]]{}",
        laser_only[0],
        written.rsplit("\n[[machines]]").next().unwrap()
    );
    let ran = apply(&mut marc, &router_only);
    assert_eq!(ran.code, 1, "{ran:?}");
    assert!(ran.err.contains("Laser: "), "{ran:?}");

    let ran = apply(&mut marc, &format!("{written}{}", entry("Plotter")));
    assert_eq!(ran.code, 0, "{ran:?}");
    let three = marc.ok(&["get-config"]);
    assert_eq!(three.matches("[[machines]]").count(), 3, "{three}");
    let ran = apply(&mut marc, &written);
    assert_eq!(ran.code, 0, "{ran:?}");
    assert_eq!(marc.ok(&["get-config"]), written);
    let state = connector.dir.path().display().to_string();
    let verified = marc.ok(&["log", "verify", "--state-dir", &state]);
    assert_eq!(verified.matches("jobs.log").count(), 2, "{verified}");
    assert!(!verified.contains("broken"), "{verified}");
}
