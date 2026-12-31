//! `specs/bkdk-canonical-machine-interface` slice 2 at the hub with the GRBL simulator and a
//! recording hook: the safe value after the hook's `end` in each of its cases (S2-C10), the
//! hook outputs' last values before a restart (S2-C11) and `SetOutput` by hand (S2-C12). The hub
//! is driven by hand; the hook runner is a real thread, so the turns wait for its answers by
//! condition.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::format_collect)]

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::grbl_sim::{GrblSim, SimConfig};
use curvyo_connector_core::addon::AddonConfig;
use curvyo_connector_core::{
    ConnectorConfig, ConnectorMachine, ControllerConfig, ErrorCode, JobKind, Message, Peer, Role,
    State,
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

/// Output 1 is the air pump's hook with safe value 70, output 2 a relay with 100, output 3 a pin.
const MACHINE_CONFIG: &str = r#"{"format":2,"outputs":[
  {"output":1,"kind":"analog","target":{"hook":{"id":"air","safe":70}}},
  {"output":2,"kind":"digital","target":{"hook":{"id":"relay","safe":100}}},
  {"output":3,"kind":"digital","target":{"pin":{"number":3}}}]}"#;

const JOB: &str = "G21\nG90\nM4 S0\nG4 P0\n(curvyo addon air 40)\nG1 X10 F600 S500\nG4 P0\n\
                   (curvyo addon relay 100)\nG1 X20\nG4 P0\n(curvyo addon air 80)\nG1 X30\nM5\n";

struct Rig {
    hub: Hub,
    sim: GrblSim,
    started: Instant,
    at: Duration,
    dir: tempfile::TempDir,
    hooks: tempfile::TempDir,
}

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn member() -> Peer {
    Peer::new("Phone", Role::Member)
}

fn rig(hook: &str) -> Rig {
    rig_with(
        hook,
        SimConfig {
            steps_per_motion: 5,
            ..SimConfig::default()
        },
    )
}

fn rig_with(hook: &str, sim: SimConfig) -> Rig {
    rig_config(hook, sim, MACHINE_CONFIG)
}

fn rig_config(hook: &str, sim: SimConfig, machine_config: &str) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        curvyo_connector_io::machine_dir::path_of(dir.path(), "machine-config.json"),
        machine_config,
    )
    .unwrap();
    let hooks = tempfile::tempdir().unwrap();
    for name in ["record", "fail", "slow"] {
        let to = hooks.path().join(name);
        let from = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/hooks")
            // `slow` is the fixture that ends with its folder: nothing is left behind by a test
            // that ends during the call.
            .join(if name == "slow" {
                "slow_ends_with_folder"
            } else {
                name
            });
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
        dir,
        hooks,
    };
    rig.until(|r| r.hub.state() == State::Idle);
    rig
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

    fn start(&mut self) {
        self.start_text(JOB);
    }

    fn start_text(&mut self, text: &str) {
        self.start_as(text, curvyo_connector_core::Dialect::Gcode);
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

    fn admin(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("admin.log")).unwrap_or_default()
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

/// What the connector's own start does: `end stopped` to every add-on, then `start` and `set` of
/// the safe values (a `set` never follows an `end` without a `start`, ADR 57jb decision 5).
const AT_START: [&str; 6] = [
    "air end stopped",
    "relay end stopped",
    "air start",
    "air set 70",
    "relay start",
    "relay set 100",
];

/// The calls `end`, `start` and `set` of the safe value make after a job ended as `how`.
fn job_end(how: &str) -> [String; 6] {
    [
        format!("air end {how}"),
        format!("relay end {how}"),
        "air start".to_owned(),
        "air set 70".to_owned(),
        "relay start".to_owned(),
        "relay set 100".to_owned(),
    ]
}

/// Waits until the calls end with `expected`.
fn until_ends_with(r: &mut Rig, expected: &[String]) {
    for _ in 0..3_000 {
        if r.events().ends_with(expected) {
            return;
        }
        r.turn();
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("calls {:?} do not end with {expected:?}", r.events());
}

/// S2-C10, case 1 (the connector's start): `end stopped` for every add-on, then `set <safe>` where
/// the safe value is above 0 (the rig's relay and air both are).
#[test]
fn s2_c10_start_ends_then_sets_the_safe_values() {
    let r = rig("record");
    assert_eq!(r.events(), AT_START);
}

/// S2-C10, case 1 (a config stored first while the connector runs): the safe values are set at
/// that store, no job end or restart is needed.
#[test]
fn s2_c10_a_config_stored_while_running_sets_the_safe_values() {
    let mut r = rig_config(
        "record",
        SimConfig {
            steps_per_motion: 5,
            ..SimConfig::default()
        },
        r#"{"format":2,"outputs":[]}"#,
    );
    let before = r.events().len();
    let config: serde_json::Value = serde_json::from_str(MACHINE_CONFIG).unwrap();
    let Message::MachineConfig { base, .. } = r.hub.machine_config() else {
        panic!("no MachineConfig");
    };
    let answer = r
        .hub
        .set_machine_config(&config, base.as_deref(), &owner(), 1);
    assert!(
        answer.iter().all(|m| !matches!(m, Message::Error { .. })),
        "{answer:?}"
    );
    until_ends_with(
        &mut r,
        &["air start", "air set 70", "relay start", "relay set 100"].map(str::to_owned),
    );
    assert_eq!(r.after(before).len(), 4, "{:?}", r.events());
}

/// S2-C10, case 2: a job that is done.
#[test]
fn s2_c10_a_done_job_ends_then_sets_the_safe_values() {
    let mut r = rig("record");
    let first = r.events().len();
    r.start();
    r.until(done);
    until_ends_with(&mut r, &job_end("done"));
    // both add-ons were started by their safe value and have had no `end` since: the job's gate
    // sends no second `start` (gy9m pairs `start` and `end`), the first call is its own `end`
    let calls = r.events()[first..].to_vec();
    let end = calls.iter().position(|c| c.ends_with("end done")).unwrap();
    assert!(
        calls[..end].iter().all(|c| !c.ends_with(" start")),
        "{calls:?}"
    );
    assert_eq!(r.value("air"), Some(70));
}

/// S2-C10, case 3: a stopped job.
#[test]
fn s2_c10_a_stopped_job_ends_then_sets_the_safe_values() {
    let mut r = rig("record");
    let first = r.events().len();
    r.start();
    r.until(|r| r.events().len() >= first + 3);
    r.send(Message::Stop, &owner());
    r.until(done);
    until_ends_with(&mut r, &job_end("stopped"));
}

/// S2-C10, case 4: a job the controller failed.
#[test]
fn s2_c10_a_failed_job_ends_then_sets_the_safe_values() {
    let mut r = rig_with(
        "record",
        SimConfig {
            steps_per_motion: 5,
            error_on_line: Some((6, 20)),
            ..SimConfig::default()
        },
    );
    r.start();
    r.until(done);
    until_ends_with(&mut r, &job_end("failed"));
}

/// S2-C10, case 5: an alarm that aborts the job.
#[test]
fn s2_c10_an_alarm_ends_then_sets_the_safe_values() {
    let mut r = rig("record");
    let first = r.events().len();
    r.start();
    r.until(|r| r.events().len() >= first + 3);
    r.sim.alarm = true;
    r.until(|r| r.hub.state() == State::Alarm);
    until_ends_with(&mut r, &job_end("failed"));
}

/// S2-C10, case 6: the controller's link is lost during a job.
#[test]
fn s2_c10_a_lost_link_ends_then_sets_the_safe_values() {
    let mut r = rig("record");
    let first = r.events().len();
    r.start();
    r.until(|r| r.events().len() >= first + 3);
    r.sim.silent = true;
    r.until(|r| r.hub.state() == State::NoController);
    until_ends_with(&mut r, &job_end("failed"));
}

/// S2-C10: a hook that fails after the job never blocks its end; the job result stays.
#[test]
fn s2_c10_a_failing_safe_value_is_a_log_line_not_a_blocked_end() {
    let mut r = rig("fail");
    r.start();
    r.until(|r| r.hub.state() == State::Paused);
    r.send(Message::Resume { skip_addons: true }, &owner());
    r.until(done);
    r.until(|r| r.admin().matches("\thook-failed\t").count() >= 4);
    assert!(matches!(
        r.hub.state(),
        State::Done {
            result: curvyo_connector_core::JobResult::Completed
        }
    ));
}

/// S2-C12: the owner switches a hook output by hand; `start` runs once, then `set`; `Addons`
/// carries the value; a pin, a member, a running job and a failing hook are refused or reported.
#[test]
fn s2_c12_the_owner_switches_a_hook_output_by_hand() {
    let mut r = rig("record");
    let (_, updates) = r.hub.subscribe_addons();
    let first = r.events().len();
    assert_eq!(r.value("air"), None, "unknown after the connector's start");
    let answer = r.send(
        Message::SetOutput {
            output: 1,
            value: 50,
        },
        &owner(),
    );
    assert!(answer.is_empty(), "{answer:?}");
    r.until(|r| r.events().len() > first);
    // the connector's start parked the add-on at its safe value: no `start` of the hand switch
    assert_eq!(r.after(first), ["air set 50"]);
    r.until(|r| r.value("air") == Some(50));
    assert!(
        updates
            .try_iter()
            .any(|m| matches!(m, Message::Addons { .. }))
    );
    r.send(
        Message::SetOutput {
            output: 1,
            value: 20,
        },
        &owner(),
    );
    r.until(|r| r.value("air") == Some(20));
    assert_eq!(r.after(first), ["air set 50", "air set 20"]);
    let code = |m: Vec<Message>| match &m[..] {
        [Message::Error { code, .. }] => *code,
        other => panic!("{other:?}"),
    };
    let pin = r.send(
        Message::SetOutput {
            output: 3,
            value: 100,
        },
        &owner(),
    );
    assert_eq!(code(pin), ErrorCode::NotForController);
    let unknown = r.send(
        Message::SetOutput {
            output: 9,
            value: 100,
        },
        &owner(),
    );
    assert_eq!(code(unknown), ErrorCode::InvalidConfig);
    let half = r.send(
        Message::SetOutput {
            output: 2,
            value: 50,
        },
        &owner(),
    );
    assert_eq!(code(half), ErrorCode::InvalidConfig);
    let member = r.send(
        Message::SetOutput {
            output: 1,
            value: 50,
        },
        &member(),
    );
    assert_eq!(code(member), ErrorCode::OwnerRequired);
    r.start();
    r.until(|r| r.hub.state() == State::Running);
    let busy = r.send(
        Message::SetOutput {
            output: 1,
            value: 10,
        },
        &owner(),
    );
    assert_eq!(code(busy), ErrorCode::Busy);
    r.until(done);
}

/// S2-C12: a hand-switched add-on gets `end` and its safe value when the controller alarms.
#[test]
fn s2_c12_an_alarm_ends_a_hand_switched_output_and_sets_its_safe_value() {
    let mut r = rig("record");
    let first = r.events().len();
    r.send(
        Message::SetOutput {
            output: 1,
            value: 50,
        },
        &owner(),
    );
    r.until(|r| r.value("air") == Some(50));
    r.sim.alarm = true;
    r.until(|r| r.hub.state() == State::Alarm);
    r.until(|r| r.value("air") == Some(70));
    assert_eq!(
        r.after(first),
        ["air set 50", "air end failed", "air start", "air set 70"]
    );
}

/// S2-C12: a hook that fails answers its cause in `Addons` and leaves the value as it was.
#[test]
fn s2_c12_a_failing_hook_leaves_the_value() {
    let mut r = rig("fail");
    r.send(
        Message::SetOutput {
            output: 1,
            value: 50,
        },
        &owner(),
    );
    r.until(|r| {
        let (Message::Addons { addons, .. }, _) = r.hub.subscribe_addons() else {
            return false;
        };
        addons
            .iter()
            .any(|a| a.id == "air" && a.cause.as_deref() == Some("exit 3"))
    });
    assert_eq!(r.value("air"), None);
}

/// S2-C11: a restart from a line sets each hook output's last value before it first, the relay's
/// as well as the air pump's.
#[test]
fn s2_c11_a_restart_sets_every_hook_outputs_last_value_first() {
    use std::fmt::Write as _;
    let mut text = String::from(
        "G21\nG90\nM4 S0\nG4 P0\n(curvyo addon air 40)\nG1 X1 Y5 F600 S500\nG4 P0\n\
         (curvyo addon relay 100)\n",
    );
    for x in 2..60 {
        writeln!(text, "G1 X{x} Y5").unwrap();
    }
    text.push_str("M5\n");
    let sim = SimConfig {
        steps_per_motion: 5,
        mpos_reports: true,
        ..SimConfig::default()
    };
    let mut r = rig_with("record", sim);
    r.hub.home(&owner(), r.now());
    r.until(|r| r.hub.state() == State::Idle);
    r.start_text(&text);
    r.until(|r| r.sim.lines.iter().any(|l| l.starts_with("G1X40")));
    r.send(Message::Stop, &owner());
    r.until(done);
    r.until(|r| r.events().ends_with(&job_end("stopped")));
    let line = match r.hub.job_list() {
        Message::JobList { waiting, .. } => waiting[0].restart_line.expect("a restart line"),
        other => panic!("{other:?}"),
    };
    assert!(line > 8, "the markers lie before the restart line: {line}");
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
    r.until(|r| r.events().len() >= before + 4);
    let events = r.after(before);
    assert_eq!(
        events[..4],
        ["air start", "relay start", "air set 40", "relay set 100"],
        "{events:?}"
    );
}

/// The laser machine of S2-C16: the air pump is output 1 on the hook `air`, the relay output 2 on
/// the hook `relay` with `safe = 0`.
const LASER_CONFIG: &str = r#"{"format":2,
  "laser":{"dialect":"laser-grbl","air":{"output":{"output":1,"default_flow_pct":50}}},
  "outputs":[
  {"output":1,"kind":"analog","target":{"hook":{"id":"air","safe":0}}},
  {"output":2,"kind":"digital","target":{"hook":{"id":"relay","safe":0}}}]}"#;

fn laser_rig() -> Rig {
    let sim = SimConfig {
        steps_per_motion: 5,
        laser_mode: true,
        ..SimConfig::default()
    };
    rig_config("record", sim, LASER_CONFIG)
}

/// The lines the virtual GRBL received from the job on: no marker, no pin word, no output word of
/// any kind, and a `G4 P0` for every hook call (S2-C16).
fn assert_no_output_words(r: &Rig, dwells: usize) {
    let lines = &r.sim.lines;
    assert_eq!(
        lines
            .iter()
            .filter(|l| l.replace(' ', "") == "G4P0")
            .count(),
        dwells,
        "{lines:?}"
    );
    for word in ["curvyo", "M62", "M63", "M64", "M65", "M67", "M68"] {
        assert!(!lines.iter().any(|l| l.contains(word)), "{word}: {lines:?}");
    }
}

/// S2-C16, the Curvyo laser job: `start`, then `set <flow>` before each operation and the stop
/// after it, then `end done` and the safe value; the virtual GRBL sees `G4 P0` and no marker.
#[test]
fn s2_c16_a_laser_job_with_air_calls_the_air_hook_between_the_moves() {
    use curvyo_connector_core::Dialect;
    let mut r = laser_rig();
    let first = r.events().len();
    let job = "(curvyo canonical 1 laser)\nG21\nG90\nM4 S0\nM68 E1 Q50\nG0 X0 Y0\n\
               G1 X5 Y0 S500 F6000\nM68 E1 Q0\nG0 X0 Y1\nM68 E1 Q80\nG1 X5 Y1 S500\n\
               M68 E1 Q0\nM5\nM2\n";
    r.start_as(job, Dialect::Rs274ngc);
    r.until(done);
    r.until(|r| {
        r.events()
            .ends_with(&["air end done".to_owned(), "relay end done".to_owned()])
    });
    let calls = r.after(first);
    assert_eq!(
        calls[..6],
        [
            "air start",
            "relay start",
            "air set 50",
            "air set 0",
            "air set 80",
            "air set 0"
        ],
        "{calls:?}"
    );
    assert_eq!(
        calls[calls.len() - 2..],
        ["air end done", "relay end done"],
        "{calls:?}"
    );
    // every change of the file is a call, also the last one before the end (S2-C3)
    assert_no_output_words(&r, 4);
}

/// S2-C16, the hand-written file: `M64 P2` before an operation and `M65 P2` after it set the relay
/// to 100 and 0 at those places; the virtual GRBL sees only `G4 P0`.
#[test]
fn s2_c16_m64_and_m65_switch_the_relay_between_the_moves() {
    use curvyo_connector_core::Dialect;
    let mut r = laser_rig();
    let first = r.events().len();
    let job = "(curvyo canonical 1 laser)\nG21\nG90\nM4 S0\nG0 X0 Y0\nM64 P2\n\
               G1 X5 Y0 S500 F6000\nM65 P2\nG0 X0 Y1\nM64 P2\nG1 X5 Y1 S500\nM65 P2\nM5\nM2\n";
    r.start_as(job, Dialect::Rs274ngc);
    r.until(done);
    r.until(|r| {
        r.events()
            .ends_with(&["air end done".to_owned(), "relay end done".to_owned()])
    });
    let calls = r.after(first);
    assert_eq!(
        calls[..5],
        [
            "air start",
            "relay start",
            "relay set 100",
            "relay set 0",
            "relay set 100"
        ],
        "{calls:?}"
    );
    // the last `M65 P2` stands after the laser is off: a fourth call
    assert_no_output_words(&r, 4);
}

/// S2-C16: the relay's hand switch with no job, and a job stopped in the middle leaves it at its
/// safe value (0).
#[test]
fn s2_c16_the_relay_by_hand_and_a_stopped_job_leave_it_at_its_safe_value() {
    use curvyo_connector_core::Dialect;
    use std::fmt::Write as _;
    let mut r = laser_rig();
    let first = r.events().len();
    r.send(
        Message::SetOutput {
            output: 2,
            value: 100,
        },
        &owner(),
    );
    r.until(|r| r.value("relay") == Some(100));
    r.send(
        Message::SetOutput {
            output: 2,
            value: 0,
        },
        &owner(),
    );
    r.until(|r| r.value("relay") == Some(0));
    assert_eq!(
        r.after(first),
        ["relay start", "relay set 100", "relay set 0"]
    );
    let mut job = String::from("(curvyo canonical 1 laser)\nG21\nG90\nM4 S0\nG0 X0 Y0\nM64 P2\n");
    for x in 1..60 {
        writeln!(job, "G1 X{x} Y0 S500 F600").unwrap();
    }
    job.push_str("M65 P2\nM5\nM2\n");
    r.start_as(&job, Dialect::Rs274ngc);
    r.until(|r| r.sim.lines.iter().any(|l| l.starts_with("G1X20")));
    r.send(Message::Stop, &owner());
    r.until(done);
    r.until(|r| r.events().last().is_some_and(|e| e == "relay end stopped"));
    r.until(|r| r.value("relay") == Some(0));
    assert!(
        r.events().iter().rev().any(|e| e == "relay set 100"),
        "the job switched the relay on"
    );
}

/// Stores `text` as the machine config of the running rig, as the owner.
fn store_config(r: &mut Rig, text: &str) {
    let config: serde_json::Value = serde_json::from_str(text).unwrap();
    let Message::MachineConfig { base, .. } = r.hub.machine_config() else {
        panic!("no MachineConfig");
    };
    let answer = r
        .hub
        .set_machine_config(&config, base.as_deref(), &owner(), 1);
    assert!(
        answer.iter().all(|m| !matches!(m, Message::Error { .. })),
        "{answer:?}"
    );
}

/// S2-C12: a config stored while the connector runs also reaches the add-ons it parked at their
/// safe value: a changed level is set again, a removed hook row ends the add-on.
#[test]
fn s2_c12_a_config_stored_while_running_reaches_the_parked_add_ons() {
    let mut r = rig("record");
    assert_eq!(r.events(), AT_START);
    store_config(
        &mut r,
        r#"{"format":2,"outputs":[
          {"output":1,"kind":"analog","target":{"hook":{"id":"air","safe":30}}}]}"#,
    );
    until_ends_with(
        &mut r,
        &["air set 30", "relay end stopped"].map(str::to_owned),
    );
    // the hub has taken both answers: the relay is off and unparked, the air is at 30
    r.until(|r| r.value("relay") == Some(0) && r.value("air") == Some(30));
    assert_eq!(r.after(AT_START.len()), ["air set 30", "relay end stopped"]);
    // a level that did not change makes no call
    store_config(
        &mut r,
        r#"{"format":2,"outputs":[
          {"output":1,"kind":"analog","target":{"hook":{"id":"air","safe":30}}}]}"#,
    );
    for _ in 0..30 {
        r.turn();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(r.after(AT_START.len()).len(), 2, "{:?}", r.events());
}

/// ADR 57jb decision 4: a switch add-on gets 0 or 100 in every `set`, also when an analog entry
/// drives it, by a marker in a job or by hand.
#[test]
fn s2_c12_a_switch_add_on_gets_only_zero_or_one_hundred() {
    let mut r = rig_config(
        "record",
        SimConfig {
            steps_per_motion: 5,
            ..SimConfig::default()
        },
        r#"{"format":2,"outputs":[
          {"output":2,"kind":"analog","target":{"hook":{"id":"relay","safe":50}}}]}"#,
    );
    assert_eq!(
        r.events(),
        [
            "air end stopped",
            "relay end stopped",
            "relay start",
            "relay set 100"
        ]
    );
    r.start_text(
        "G21\nG90\nM4 S0\nG4 P0\n(curvyo addon relay 50)\nG1 X10 F600 S500\nG4 P0\n\
         (curvyo addon relay 0)\nG1 X20\nM5\n",
    );
    r.until(done);
    let calls: Vec<String> = r
        .events()
        .into_iter()
        .filter(|c| c.contains("set"))
        .collect();
    assert!(calls.contains(&"relay set 100".to_owned()), "{calls:?}");
    assert!(calls.contains(&"relay set 0".to_owned()), "{calls:?}");
    assert!(!calls.iter().any(|c| c == "relay set 50"), "{calls:?}");
    // the job's end sets the safe value 50 again; env, record and wire agree on its 100
    until_ends_with(
        &mut r,
        &[
            "relay end done".to_owned(),
            "relay start".to_owned(),
            "relay set 100".to_owned(),
        ],
    );
    r.until(|r| r.value("relay") == Some(100));
    assert_eq!(r.value("relay"), Some(100));
}
