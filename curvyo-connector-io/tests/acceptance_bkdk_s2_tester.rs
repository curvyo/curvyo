//! Tester round 3 for `specs/bkdk-canonical-machine-interface` slice 2 at the hub: S2-C10 (the
//! safe value after `end`, mixed safe values), S2-C11 (restart with the relay and the air pump),
//! S2-C12 (hand switch, refusals while a job is paused or held, pushes) and S2-C16 (the virtual
//! GRBL sees the whole job). Each test compares the whole list of hook calls or of bytes sent.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::format_collect)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

mod common;

use common::grbl_sim::{GrblSim, SimConfig};
use curvyo_connector_core::addon::AddonConfig;
use curvyo_connector_core::{
    ConnectorConfig, ConnectorMachine, ControllerConfig, Dialect, ErrorCode, JobKind, Message,
    Peer, Role, State,
};
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::hooks::HookFolders;
use curvyo_connector_io::hub::{ControllerChoice, Hub, HubMode, HubSettings, SerialSettings};
use curvyo_connector_io::spki::SpkiHash;
use sha2::{Digest, Sha256};
use uuid::Uuid;

const DT: Duration = Duration::from_millis(10);
const LIMIT: Duration = Duration::from_millis(300);
const PORT: &str = "/dev/ttyHub";

/// Air pump (output 1, safe 30), relay (output 2, safe 0), a pin (output 3).
const MIXED: &str = r#"{"format":2,"laser":{"dialect":"laser-grbl","air":{"output":{"output":1,"default_flow_pct":50}}},"outputs":[
  {"output":1,"kind":"analog","target":{"hook":{"id":"air","safe":30}}},
  {"output":2,"kind":"digital","target":{"hook":{"id":"relay","safe":0}}},
  {"output":3,"kind":"digital","target":{"pin":{"number":3}}}]}"#;

/// The same with both safe values 0: nothing follows an `end`.
const ZERO: &str = r#"{"format":2,"laser":{"dialect":"laser-grbl","air":{"output":{"output":1,"default_flow_pct":50}}},"outputs":[
  {"output":1,"kind":"analog","target":{"hook":{"id":"air","safe":0}}},
  {"output":2,"kind":"digital","target":{"hook":{"id":"relay","safe":0}}}]}"#;

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn member() -> Peer {
    Peer::new("Phone", Role::Member)
}

fn laser() -> SimConfig {
    SimConfig {
        steps_per_motion: 5,
        laser_mode: true,
        ..SimConfig::default()
    }
}

fn rig(hook: &str, sim: SimConfig, machine_config: &str) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        curvyo_connector_io::machine_dir::path_of(dir.path(), "machine-config.json"),
        machine_config,
    )
    .unwrap();
    let hooks = tempfile::tempdir().unwrap();
    for name in ["record", "fail"] {
        let to = hooks.path().join(name);
        let from = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/hooks")
            .join(name);
        std::fs::copy(from, &to).unwrap();
        std::fs::set_permissions(&to, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let serial = SerialSettings {
        port: PORT.into(),
        baud: 115_200,
        spindle: false,
        timing: Timing::default(),
        cutter: None,
    };
    let started = Instant::now();
    let (hub, _notices) = Hub::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            controller: ControllerChoice::Serial(serial.clone()),
            require_local_start: false,
            connector_name: "Test".into(),
            spki: SpkiHash::of_spki_der(b"test"),
        },
        started,
    );
    let config = ConnectorConfig {
        machines: vec![ConnectorMachine {
            id: None,
            name: "Workshop".into(),
            require_home: false,
            fixed: false,
            controller: ControllerConfig::GrblSerial {
                port: PORT.into(),
                baud: 115_200,
                spindle: false,
                homing_timeout_s: 120,
            },
            addons: vec![
                AddonConfig {
                    id: "air".into(),
                    kind: "air-pump".into(),
                    flow: true,
                    hook: hook.into(),
                    args: vec![0, 0, 40_000],
                },
                AddonConfig {
                    id: "relay".into(),
                    kind: "switch".into(),
                    flow: false,
                    hook: hook.into(),
                    args: Vec::new(),
                },
            ],
            locks: std::collections::BTreeMap::new(),
            inputs: Vec::new(),
        }],
        format: 4,
        name: "Workshop".into(),
        owner: None,
        listen: None,
        log_level: curvyo_connector_core::LogLevel::Info,
        advertise: true,
    };
    hub.set_mode(HubMode::Configured(Box::new(config)));
    hub.set_hooks(HookFolders::only(hooks.path(), dir.path()).unwrap(), LIMIT);
    hub.start_hooks(LIMIT);
    hub.attach_serial(&serial, started);
    let mut rig = Rig {
        hub,
        sim: GrblSim::new(sim),
        started,
        at: Duration::ZERO,
        _dir: dir,
        hooks,
    };
    rig.until(|r| r.hub.state() == State::Idle);
    rig
}

struct Rig {
    hub: Hub,
    sim: GrblSim,
    started: Instant,
    at: Duration,
    _dir: tempfile::TempDir,
    hooks: tempfile::TempDir,
}

impl Rig {
    fn turn(&mut self) {
        self.at += DT;
        let exchange = self.hub.exchange(&self.sim.step(), self.started + self.at);
        self.sim.receive(&exchange.write);
    }

    /// Turns until `done`, giving the hook thread real time between turns.
    fn until(&mut self, done: impl Fn(&Self) -> bool) {
        for _ in 0..3_000 {
            if done(self) {
                return;
            }
            self.turn();
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("condition not reached; state {:?}", self.hub.state());
    }

    fn now(&self) -> Instant {
        self.started + self.at
    }

    fn send(&mut self, message: Message, peer: &Peer) -> Vec<Message> {
        let now = self.now();
        self.hub.handle_message(message, peer, now)
    }

    fn start_as(&mut self, text: &str, dialect: curvyo_connector_core::Dialect) {
        let id = Uuid::from_u128(7);
        let sha256 = Sha256::digest(text.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        self.send(
            Message::SubmitJob {
                job_id: id,
                name: "outputs.gcode".into(),
                kind: JobKind::Job,
                dialect,
                mode: Some(curvyo_connector_core::JobMode::Laser),
                bytes: text.len() as u64,
                sha256,
                step_um: None,
                tools: Vec::new(),
                looped: false,
                replaces: None,
            },
            &owner(),
        );
        self.send(
            Message::JobChunk {
                job_id: id,
                index: 0,
                text: text.into(),
            },
            &owner(),
        );
        self.send(Message::Start { job_id: id }, &owner());
    }

    fn recorded(&self) -> String {
        std::fs::read_to_string(self.hooks.path().join("record.out")).unwrap_or_default()
    }

    fn events(&self) -> Vec<String> {
        self.recorded()
            .split("--\n")
            .filter(|call| !call.is_empty())
            .map(|call| {
                let get = |key: &str| {
                    call.lines()
                        .find_map(|l| l.strip_prefix(key))
                        .unwrap_or("")
                        .to_owned()
                };
                format!(
                    "{} {} {}",
                    get("CURVYO_ADDON="),
                    get("CURVYO_EVENT="),
                    get("CURVYO_VALUE=")
                )
                .trim()
                .to_owned()
            })
            .collect()
    }

    /// The calls after the first `n` ones.
    fn after(&self, n: usize) -> Vec<String> {
        self.events().split_off(n.min(self.events().len()))
    }

    fn value(&self, id: &str) -> Option<u8> {
        let (Message::Addons { addons, .. }, _) = self.hub.subscribe_addons() else {
            panic!("no Addons");
        };
        addons.iter().find(|a| a.id == id).and_then(|a| a.value)
    }
}

fn done(r: &Rig) -> bool {
    matches!(r.hub.state(), State::Done { .. })
}

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

/// A laser job with the air pump (output 1) switched per operation and the relay (output 2) on
/// around the first one.
const JOB: &str = "(curvyo canonical 1 laser)\nG21\nG90\nM4 S0\nM68 E1 Q50\nG0 X0 Y0\nM64 P2\n\
                   G1 X5 Y0 S500 F6000\nM65 P2\nM68 E1 Q0\nG0 X0 Y1\nM68 E1 Q80\nG1 X5 Y1 S500\n\
                   M68 E1 Q0\nM5\nM2\n";

fn run_job(r: &mut Rig) {
    r.start_as(JOB, Dialect::Rs274ngc);
    r.until(done);
}

/// What the connector's own start does with MIXED: `end stopped` for both, `start` and `set 30`
/// for the air pump (safe 30), nothing for the relay (safe 0).
const START_MIXED: [&str; 4] = [
    "air end stopped",
    "relay end stopped",
    "air start",
    "air set 30",
];

fn end_mixed(how: &str) -> Vec<String> {
    vec![
        format!("air end {how}"),
        format!("relay end {how}"),
        "air start".into(),
        "air set 30".into(),
    ]
}

fn wait_events(r: &mut Rig, n: usize) {
    for _ in 0..3_000 {
        if r.events().len() >= n {
            return;
        }
        r.turn();
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("only {:?}", r.events());
}

fn tail_is(r: &mut Rig, expected: &[String]) {
    for _ in 0..3_000 {
        if r.events().ends_with(expected) {
            return;
        }
        r.turn();
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("{:?} does not end with {expected:?}", r.events());
}

#[test]
fn s2_c10_the_connectors_start_sets_only_a_safe_value_above_zero() {
    let r = rig("record", laser(), MIXED);
    assert_eq!(r.events(), START_MIXED);
    let z = rig("record", laser(), ZERO);
    assert_eq!(z.events(), ["air end stopped", "relay end stopped"]);
}

#[test]
fn s2_c10_a_done_job_runs_every_change_then_end_then_the_safe_value() {
    let mut r = rig("record", laser(), MIXED);
    run_job(&mut r);
    let mut expected = strings(&START_MIXED);
    expected.extend(strings(&[
        "relay start",
        "air set 50",
        "relay set 100",
        "relay set 0",
        "air set 0",
        "air set 80",
        "air set 0",
    ]));
    expected.extend(end_mixed("done"));
    tail_is(&mut r, &end_mixed("done"));
    assert_eq!(r.events(), expected);
}

#[test]
fn s2_c10_a_job_with_zero_safe_values_ends_with_only_the_end_calls() {
    let mut r = rig("record", laser(), ZERO);
    run_job(&mut r);
    tail_is(&mut r, &strings(&["air end done", "relay end done"]));
    assert_eq!(
        r.events(),
        strings(&[
            "air end stopped",
            "relay end stopped",
            "air start",
            "relay start",
            "air set 50",
            "relay set 100",
            "relay set 0",
            "air set 0",
            "air set 80",
            "air set 0",
            "air end done",
            "relay end done",
        ])
    );
}

#[test]
fn s2_c10_a_stopped_job_a_failed_job_an_alarm_and_a_lost_link_each_end_then_set() {
    // stopped
    let mut r = rig("record", laser(), MIXED);
    r.start_as(JOB, Dialect::Rs274ngc);
    wait_events(&mut r, 6);
    r.send(Message::Stop, &owner());
    r.until(done);
    tail_is(&mut r, &end_mixed("stopped"));
    // failed by the controller
    let sim = SimConfig {
        error_on_line: Some((6, 20)),
        ..laser()
    };
    let mut r = rig("record", sim, MIXED);
    r.start_as(JOB, Dialect::Rs274ngc);
    r.until(done);
    tail_is(&mut r, &end_mixed("failed"));
    // alarm
    let mut r = rig("record", laser(), MIXED);
    r.start_as(JOB, Dialect::Rs274ngc);
    wait_events(&mut r, 6);
    r.sim.alarm = true;
    r.until(|r| r.hub.state() == State::Alarm);
    tail_is(&mut r, &end_mixed("failed"));
    // lost link
    let mut r = rig("record", laser(), MIXED);
    r.start_as(JOB, Dialect::Rs274ngc);
    wait_events(&mut r, 6);
    r.sim.silent = true;
    r.until(|r| r.hub.state() == State::NoController);
    tail_is(&mut r, &end_mixed("failed"));
}

#[test]
fn s2_c12_a_hand_switch_runs_start_once_then_set_and_pushes_the_value() {
    let mut r = rig("record", laser(), ZERO);
    let (_, updates) = r.hub.subscribe_addons();
    for (value, expect) in [(100u8, Some(100u8)), (0, Some(0))] {
        let answer = r.send(Message::SetOutput { output: 2, value }, &owner());
        assert!(answer.is_empty(), "{answer:?}");
        r.until(|r| r.value("relay") == expect);
    }
    assert_eq!(
        r.events(),
        strings(&[
            "air end stopped",
            "relay end stopped",
            "relay start",
            "relay set 100",
            "relay set 0"
        ])
    );
    let pushed: Vec<_> = updates
        .try_iter()
        .filter_map(|m| match m {
            Message::Addons { addons, .. } => {
                addons.iter().find(|a| a.id == "relay").map(|a| a.value)
            }
            _ => None,
        })
        .collect();
    assert!(
        pushed.contains(&Some(100)) && pushed.contains(&Some(0)),
        "{pushed:?}"
    );
    // a hand switch ends at its safe value with the job's end: air by hand, then a job
    r.send(
        Message::SetOutput {
            output: 1,
            value: 60,
        },
        &owner(),
    );
    r.until(|r| r.value("air") == Some(60));
    assert_eq!(r.events().last().unwrap(), "air set 60");
}

#[test]
fn s2_c12_refusals_name_their_code_and_nothing_runs() {
    let mut r = rig("record", laser(), MIXED);
    let before = r.events();
    let code = |m: Vec<Message>| match &m[..] {
        [Message::Error { code, .. }] => *code,
        other => panic!("{other:?}"),
    };
    let set = |output, value| Message::SetOutput { output, value };
    assert_eq!(
        code(r.send(set(1, 10), &member())),
        ErrorCode::OwnerRequired
    );
    assert_eq!(
        code(r.send(set(3, 100), &owner())),
        ErrorCode::NotForController
    );
    assert_eq!(
        code(r.send(set(9, 100), &owner())),
        ErrorCode::InvalidConfig
    );
    assert_eq!(code(r.send(set(2, 50), &owner())), ErrorCode::InvalidConfig);
    assert_eq!(
        code(r.send(set(1, 101), &owner())),
        ErrorCode::InvalidConfig
    );
    // a running job
    r.start_as(JOB, Dialect::Rs274ngc);
    r.until(|r| r.hub.state() == State::Running);
    assert_eq!(code(r.send(set(1, 10), &owner())), ErrorCode::Busy);
    // a paused job takes the switch since S2b-C11 (tests/hub_held_bkdk_s2b.rs)
    r.send(Message::Stop, &owner());
    r.until(done);
    assert!(
        !r.events().iter().any(|e| e == "air set 10"),
        "{:?} (before the job {before:?})",
        r.events()
    );
}

#[test]
fn s2_c12_a_failing_hook_answers_its_cause_and_leaves_the_value() {
    let mut r = rig("fail", laser(), ZERO);
    r.send(
        Message::SetOutput {
            output: 2,
            value: 100,
        },
        &owner(),
    );
    r.until(|r| {
        let (Message::Addons { addons, .. }, _) = r.hub.subscribe_addons() else {
            return false;
        };
        addons
            .iter()
            .any(|a| a.id == "relay" && a.cause.as_deref() == Some("exit 3"))
    });
    assert_eq!(r.value("relay"), None);
}

#[test]
fn s2_c11_a_restart_sets_the_last_value_of_every_hook_output_first() {
    use std::fmt::Write as _;
    let mut text = String::from(
        "(curvyo canonical 1 laser)\nG21\nG90\nM4 S0\nM68 E1 Q40\nG0 X0 Y0\nM64 P2\nG1 X1 Y5 S500 F600\n",
    );
    for x in 2..80 {
        writeln!(text, "G1 X{x} Y5").unwrap();
    }
    text.push_str("M5\nM2\n");
    let sim = SimConfig {
        mpos_reports: true,
        ..laser()
    };
    let mut r = rig("record", sim, MIXED);
    r.hub.home(&owner(), r.now());
    r.until(|r| r.hub.state() == State::Idle);
    r.start_as(&text, Dialect::Rs274ngc);
    r.until(|r| r.sim.lines.iter().any(|l| l.starts_with("G1X40")));
    r.send(Message::Stop, &owner());
    r.until(done);
    tail_is(&mut r, &end_mixed("stopped"));
    let line = match r.hub.job_list() {
        Message::JobList { waiting, .. } => waiting[0].restart_line.expect("a restart line"),
        other => panic!("{other:?}"),
    };
    let before = r.events().len();
    let answer = r.send(
        Message::RestartFromLine {
            job_id: Uuid::from_u128(7),
            line,
        },
        &owner(),
    );
    assert!(
        answer.iter().all(|m| !matches!(m, Message::Error { .. })),
        "{answer:?}"
    );
    wait_events(&mut r, before + 4);
    let calls = r.after(before);
    // both values are set before the first resumed move; air (output 1) and relay (output 2)
    let head: std::collections::BTreeSet<_> = calls[..4].iter().cloned().collect();
    assert_eq!(
        head,
        strings(&["air start", "relay start", "air set 40", "relay set 100"])
            .into_iter()
            .collect()
    );
    let pos = |s: &str| calls.iter().position(|c| c == s).unwrap();
    assert!(pos("air start") < pos("air set 40") && pos("relay start") < pos("relay set 100"));
}

#[test]
fn s2_c16_the_virtual_grbl_sees_only_dwells_for_the_whole_job() {
    let mut r = rig("record", laser(), ZERO);
    run_job(&mut r);
    tail_is(&mut r, &strings(&["air end done", "relay end done"]));
    let lines: Vec<String> = r.sim.lines.clone();
    for word in ["curvyo", "M62", "M63", "M64", "M65", "M67", "M68"] {
        assert!(!lines.iter().any(|l| l.contains(word)), "{word}: {lines:?}");
    }
    let dwell = |l: &String| l.replace(' ', "") == "G4P0";
    assert_eq!(lines.iter().filter(|l| dwell(l)).count(), 6, "{lines:?}");
    assert_eq!(
        lines,
        strings(&[
            "$I",
            "$$",
            "G21",
            "G90",
            "G17",
            "M5",
            "M4S0",
            "G4P0",
            "G0X0.000Y0.000",
            "G4P0",
            "G1X5.000Y0.000F6000S500",
            "G4P0",
            "G4P0",
            "G0X0.000Y1.000",
            "G4P0",
            "G1X5.000Y1.000",
            "M5",
            "G4P0",
        ])
    );
}

/// S2-C11: a restart point after a pin word (`M64 P3`, output 3 is a pin) is refused with the word
/// named, and no hook is called for it. The laser-grbl simulator reports no grblHAL banner, so the
/// job goes in as plain G-code (the reader's refusal does not depend on the dialect).
#[test]
fn s2_c11_a_restart_point_after_a_pin_word_is_refused_naming_the_word() {
    use std::fmt::Write as _;
    let mut text = String::from("G21\nG90\nM4 S0\nG0 X0 Y0\nM64 P3\nG1 X1 Y5 S500 F600\n");
    for x in 2..80 {
        writeln!(text, "G1 X{x} Y5").unwrap();
    }
    text.push_str("M5\nM2\n");
    let sim = SimConfig {
        mpos_reports: true,
        ..laser()
    };
    let mut r = rig("record", sim, MIXED);
    r.hub.home(&owner(), r.now());
    r.until(|r| r.hub.state() == State::Idle);
    r.start_as(&text, Dialect::Gcode);
    r.until(|r| r.sim.lines.iter().any(|l| l.starts_with("G1X40")));
    r.send(Message::Stop, &owner());
    r.until(done);
    tail_is(&mut r, &end_mixed("stopped"));
    let line = match r.hub.job_list() {
        Message::JobList { waiting, .. } => waiting[0].restart_line.expect("a restart line"),
        other => panic!("{other:?}"),
    };
    let before = r.events();
    let answer = r.send(
        Message::RestartFromLine {
            job_id: Uuid::from_u128(7),
            line,
        },
        &owner(),
    );
    let errors: Vec<(ErrorCode, String)> = answer
        .iter()
        .filter_map(|m| match m {
            Message::Error { code, message } => Some((*code, message.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(
        errors,
        vec![(
            ErrorCode::WrongState,
            format!("Cannot rebuild the state before line {line}: M64")
        )]
    );
    assert_ne!(r.hub.state(), State::Running);
    assert_eq!(r.events(), before, "a refused restart calls no hook");
}

/// S2b-C9, Continue job from inside an operation that switched a hook: the hook's value is set first.
#[test]
fn s2b_c9_continue_job_inside_an_operation_sets_the_hook_value_first() {
    use std::fmt::Write as _;
    let mut text = String::from(
        "(curvyo canonical 1 laser)\nG21\nG90\nM4 S0\nG0 X0 Y0\nM64 P2\nG1 X1 Y5 S500 F600\n",
    );
    for x in 2..80 {
        writeln!(text, "G1 X{x} Y5").unwrap();
    }
    text.push_str("M5\nM2\n");
    let sim = SimConfig {
        mpos_reports: true,
        ..laser()
    };
    let mut r = rig("record", sim, MIXED);
    r.hub.home(&owner(), r.now());
    r.until(|r| r.hub.state() == State::Idle);
    r.start_as(&text, Dialect::Rs274ngc);
    r.until(|r| r.sim.lines.iter().any(|l| l.starts_with("G1X40")));
    r.send(Message::Stop, &owner());
    r.until(done);
    tail_is(&mut r, &end_mixed("stopped"));
    let line = match r.hub.job_list() {
        Message::JobList { waiting, .. } => waiting[0].restart_line.expect("a restart line"),
        other => panic!("{other:?}"),
    };
    let before = r.events().len();
    let answer = r.send(
        Message::RestartFromLine {
            job_id: Uuid::from_u128(7),
            line,
        },
        &owner(),
    );
    assert!(
        answer.iter().all(|m| !matches!(m, Message::Error { .. })),
        "{answer:?}"
    );
    wait_events(&mut r, before + 3);
    let calls = r.after(before);
    // both values are set before the first resumed move; air (output 1) and relay (output 2)
    assert!(
        calls.iter().position(|c| c == "relay start")
            < calls.iter().position(|c| c == "relay set 100"),
        "{calls:?}"
    );
    assert!(calls.iter().any(|c| c == "relay set 100"), "{calls:?}");
}

/// S2b-C9 (the same words an operation's pin output writes), S2-C11: a restart point after a pin word (`M64 P3`, output 3 is a pin) is refused with the word
/// named, and no hook is called for it. The laser-grbl simulator reports no grblHAL banner, so the
/// job goes in as plain G-code (the reader's refusal does not depend on the dialect).
#[test]
fn s2b_c9_continue_job_after_a_pin_word_is_refused_naming_it() {
    use std::fmt::Write as _;
    let mut text = String::from("G21\nG90\nM4 S0\nG0 X0 Y0\nM64 P3\nG1 X1 Y5 S500 F600\n");
    for x in 2..80 {
        writeln!(text, "G1 X{x} Y5").unwrap();
    }
    text.push_str("M5\nM2\n");
    let sim = SimConfig {
        mpos_reports: true,
        ..laser()
    };
    let mut r = rig("record", sim, MIXED);
    r.hub.home(&owner(), r.now());
    r.until(|r| r.hub.state() == State::Idle);
    r.start_as(&text, Dialect::Gcode);
    r.until(|r| r.sim.lines.iter().any(|l| l.starts_with("G1X40")));
    r.send(Message::Stop, &owner());
    r.until(done);
    tail_is(&mut r, &end_mixed("stopped"));
    let line = match r.hub.job_list() {
        Message::JobList { waiting, .. } => waiting[0].restart_line.expect("a restart line"),
        other => panic!("{other:?}"),
    };
    let before = r.events();
    let answer = r.send(
        Message::RestartFromLine {
            job_id: Uuid::from_u128(7),
            line,
        },
        &owner(),
    );
    let errors: Vec<(ErrorCode, String)> = answer
        .iter()
        .filter_map(|m| match m {
            Message::Error { code, message } => Some((*code, message.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(
        errors,
        vec![(
            ErrorCode::WrongState,
            format!("Cannot rebuild the state before line {line}: M64")
        )]
    );
    assert_ne!(r.hub.state(), State::Running);
    assert_eq!(r.events(), before, "a refused restart calls no hook");
}
