//! `specs/qg91-machine-heads` slice 4 at the hub with the GRBL simulator (ADR gy9m R4 to R7,
//! R10): `start` before the first line, each `set` only after the `ok` of its `G4 P0` and the
//! marker never sent, `end` after the job (criterion 49); a failed or timed-out call pauses, a
//! Resume retries, a member may not skip, an owner's Resume without the add-on goes on and is
//! logged (51 to 53); a failed `end` is a notice (54); at start every add-on gets `end stopped`
//! and `admin.log` names each hook with its SHA-256 (54, 55). The hub is driven by hand; the hook
//! runner is a real thread, so the turns wait for its answers by condition.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::format_collect)]

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::grbl_sim::{GrblSim, SimConfig};
use curvyo_connector_core::addon::AddonConfig;
use curvyo_connector_core::{
    ConnectorConfig, ConnectorMachine, ControllerConfig, ErrorCode, JobKind, Message, Peer, Role,
    State,
};
use curvyo_connector_io::connector::Connector;
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::hooks::HookFolders;
use curvyo_connector_io::hub::{
    ControllerChoice, Hub, HubMode, HubSettings, Origin, SerialSettings,
};
use curvyo_connector_io::spki::SpkiHash;
use sha2::{Digest, Sha256};
use uuid::Uuid;

const DT: Duration = Duration::from_millis(10);
const LIMIT: Duration = Duration::from_millis(300);
const PORT: &str = "/dev/ttyHub";

const JOB: &str = "G21\nG90\nM4 S0\nG4 P0\n(curvyo addon air 40)\nG1 X10 F600 S500\nG4 P0\n\
                   (curvyo addon air 80)\nG1 X20\nM5\n";

struct Rig {
    connector: Connector,
    hub: Arc<Hub>,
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
    let dir = tempfile::tempdir().unwrap();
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
    let (connector, _notices) = Connector::new(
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
            addons: vec![AddonConfig {
                id: "air".into(),
                kind: "air-pump".into(),
                flow: true,
                hook: hook.into(),
                args: vec![0, 0, 40_000],
            }],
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
    let hub = connector.first();
    connector.set_mode(HubMode::Configured(Box::new(config)));
    hub.set_hooks(HookFolders::only(hooks.path(), dir.path()).unwrap(), LIMIT);
    hub.start_hooks(LIMIT);
    hub.attach_serial(&serial, started);
    let mut rig = Rig {
        connector,
        hub,
        sim: GrblSim::new(SimConfig {
            steps_per_motion: 5,
            ..SimConfig::default()
        }),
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
        let id = Uuid::from_u128(7);
        let sha256 = Sha256::digest(JOB.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        self.send(
            Message::SubmitJob {
                job_id: id,
                name: "pump.gcode".into(),
                kind: JobKind::Job,
                dialect: curvyo_connector_core::Dialect::Gcode,
                mode: Some(curvyo_connector_core::JobMode::Laser),
                bytes: JOB.len() as u64,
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
                text: JOB.into(),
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
                format!("{} {}", get("CURVYO_EVENT="), get("CURVYO_VALUE="))
                    .trim()
                    .to_owned()
            })
            .collect()
    }

    fn admin(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("admin.log")).unwrap_or_default()
    }

    fn cause(&self) -> Option<String> {
        match self.hub.status() {
            Message::Status { addon_failure, .. } => addon_failure.map(|f| f.cause),
            _ => None,
        }
    }
}

fn done(r: &Rig) -> bool {
    matches!(r.hub.state(), State::Done { .. })
}

/// Criteria 49, 54, 55: `end stopped` at start and the audit line; `start` before the first
/// line, each `set` after its `G4 P0` was answered with nothing sent after it, the marker never
/// sent, `end done` after the job.
#[test]
fn c49_c55_start_set_on_the_dwells_ok_and_end_in_order() {
    let mut r = rig("record");
    assert_eq!(
        r.events(),
        ["end stopped"],
        "a pump left on by a crash is turned off"
    );
    let admin = r.admin();
    assert!(admin.contains("\thook\t"), "{admin}");
    assert!(
        admin.contains("record ") && admin.contains("sha256="),
        "{admin}"
    );
    r.start();
    r.until(|r| r.events().len() == 2);
    assert_eq!(r.events()[1], "start");
    r.until(|r| r.events().len() == 3);
    assert_eq!(r.events()[2], "set 40");
    assert_eq!(
        r.sim.lines.last().map(String::as_str),
        Some("G4P0"),
        "nothing after the dwell"
    );
    r.until(done);
    r.until(|r| r.events().len() == 5);
    assert_eq!(
        r.events(),
        ["end stopped", "start", "set 40", "set 80", "end done"]
    );
    assert!(
        r.sim.lines.iter().all(|l| !l.contains("curvyo")),
        "{:?}",
        r.sim.lines
    );
}

/// Criteria 51 to 53: a failing `start` pauses before the first line with the cause; Resume
/// retries and stays paused when it fails again; a member's Resume without the add-on is refused;
/// an owner's goes on, is logged, and the job completes.
#[test]
fn c51_c52_c53_a_failed_call_pauses_resume_retries_an_owner_may_skip() {
    let mut r = rig("fail");
    r.start();
    r.until(|r| r.hub.state() == State::Paused);
    assert_eq!(r.cause().as_deref(), Some("exit 3"));
    assert!(
        r.sim.lines.iter().all(|l| !l.starts_with("G1")),
        "nothing has moved"
    );
    let retry = r.send(Message::Resume { skip_addons: false }, &owner());
    assert!(matches!(retry[..], [Message::Status { .. }]), "{retry:?}");
    r.until(|r| r.cause().is_some() && r.hub.state() == State::Paused);
    let refused = r.send(Message::Resume { skip_addons: true }, &member());
    assert!(
        matches!(
            refused[..],
            [Message::Error {
                code: ErrorCode::OwnerRequired,
                ..
            }]
        ),
        "{refused:?}"
    );
    r.send(Message::Resume { skip_addons: true }, &owner());
    r.until(done);
    assert!(r.admin().contains("\taddon-skipped\t"), "{}", r.admin());
    assert!(r.admin().contains("\thook-failed\t"), "{}", r.admin());
}

/// Criteria 49, 51: a hook still running at the limit is killed; meanwhile the hub answers
/// `GetStatus` (it never waits under its lock); the job pauses with "timed out".
#[test]
fn c49_c51_a_slow_hook_times_out_and_never_blocks_the_hub() {
    let mut r = rig("slow");
    r.start();
    for _ in 0..3 {
        r.turn();
    }
    let answer = r.send(Message::GetStatus, &owner());
    assert!(matches!(answer[..], [Message::Status { .. }]));
    r.until(|r| r.hub.state() == State::Paused);
    assert_eq!(r.cause().as_deref(), Some("timed out"));
    r.send(Message::Stop, &owner());
    r.until(done);
}

/// Criterion 54: with the add-on skipped, `end` still runs; when it fails the job result stays
/// and `Addons` carries the failure.
#[test]
fn c54_a_failed_end_keeps_the_result_and_is_announced() {
    let mut r = rig("fail");
    let (_, updates) = r.hub.subscribe_addons();
    r.start();
    r.until(|r| r.hub.state() == State::Paused);
    r.send(Message::Resume { skip_addons: true }, &owner());
    r.until(done);
    assert!(matches!(
        r.hub.state(),
        State::Done {
            result: curvyo_connector_core::JobResult::Completed
        }
    ));
    r.until(|_| {
        updates.try_iter().any(|m| {
            matches!(
                m,
                Message::Addons {
                    end_failed: Some(_),
                    ..
                }
            )
        })
    });
}

/// Criteria 45, 57: the `[[addons]]` spelling of `connector.toml` round-trips through the core
/// type; `ApplyConfig` refuses a hook that is not installed naming the field and takes one that
/// is.
#[test]
fn c45_c57_the_toml_spelling_and_apply_config_checks_the_hook() {
    use curvyo_connector_io::config_file;
    let text = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/config/connector_addons.toml"),
    )
    .unwrap();
    let parsed = config_file::parse(&text).unwrap();
    assert_eq!(parsed.machines[0].addons[0].hook, "pwm-sysfs");
    assert_eq!(
        config_file::parse(&config_file::to_text(&parsed)).unwrap(),
        parsed
    );

    let r = rig("record");
    let mut config = r.connector.config().unwrap();
    config.machines[0].addons[0].hook = "pwm-sysfs".into();
    let peer = "127.0.0.1".parse().unwrap();
    let refused = r
        .connector
        .apply_config(
            config.clone(),
            "Laptop",
            Some(&owner()),
            peer,
            Origin::default(),
            r.now(),
        )
        .unwrap_err();
    assert_eq!(refused.code, ErrorCode::InvalidConfig);
    assert!(
        refused.text.starts_with("addons[0].hook: pwm-sysfs"),
        "{}",
        refused.text
    );
    config.machines[0].addons[0].hook = "fail".into();
    let hook_lines = |r: &Rig| r.admin().matches("\thook\t").count();
    let before = hook_lines(&r);
    r.connector
        .apply_config(
            config.clone(),
            "Laptop",
            Some(&owner()),
            peer,
            Origin::default(),
            r.now(),
        )
        .unwrap();
    assert_eq!(
        r.connector.config().unwrap().machines[0].addons[0].hook,
        "fail"
    );
    // R7: the changed add-on's hook is audited by whom with its SHA-256; an unchanged one is not.
    assert_eq!(hook_lines(&r), before + 1, "{}", r.admin());
    let admin = r.admin();
    let line = admin.lines().rfind(|l| l.contains("\thook\t")).unwrap();
    assert!(
        line.contains("Laptop") && line.contains("fail ") && line.contains("sha256="),
        "{line}"
    );
    r.connector
        .apply_config(
            config,
            "Laptop",
            Some(&owner()),
            peer,
            Origin::default(),
            r.now(),
        )
        .unwrap();
    assert_eq!(hook_lines(&r), before + 1, "{}", r.admin());
}
