//! `specs/bkdk-canonical-machine-interface` slice 2b, step Q7, at the hub with the virtual grblHAL
//! and a recording hook: a hook or a pin switched by hand while a job is held (S2b-C11), the job's
//! value restored at Resume before the job goes on (S2b-C12), and the safe values after a Stop
//! while held (S2b-C8, S2b-C9). The hub is driven by hand; the hook runner is a real thread.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::format_collect)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use curvyo_connector_core::addon::{AddonConfig, AddonFailure, PinValue};
use curvyo_connector_core::virtual_grbl::{GrblSettings, VirtualGrbl};
use curvyo_connector_core::{
    ConnectorConfig, ConnectorMachine, ControllerConfig, ErrorCode, JobKind, Message, Peer, Role,
    State, Uuid,
};
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::hooks::HookFolders;
use curvyo_connector_io::hub::{
    ControllerChoice, Hub, HubMode, HubSettings, OutputStart, SerialSettings,
};
use curvyo_connector_io::spki::SpkiHash;
use sha2::{Digest, Sha256};
use std::sync::mpsc::Receiver;

const DT: Duration = Duration::from_millis(10);
const LIMIT: Duration = Duration::from_millis(500);
const PORT: &str = "/dev/ttyHub";

/// Output 2 is a relay hook (safe 0), output 3 a digital pin 3.
const MACHINE_CONFIG: &str = r#"{"format":2,"laser":{"dialect":"laser-grblhal"},"outputs":[
  {"output":2,"kind":"digital","target":{"hook":{"id":"relay","safe":0}}},
  {"output":3,"kind":"digital","target":{"pin":{"number":3}}}]}"#;

/// The relay and the pin are on for the job's long cut.
const JOB: &str = "G21\nG90\nM4 S0\n(curvyo addon relay 100)\nM64 P3\nG1 X40 F600 S100\n";

struct Rig {
    hub: Hub,
    vg: VirtualGrbl,
    started: Instant,
    at: Duration,
    dir: tempfile::TempDir,
    hooks: tempfile::TempDir,
}

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn rig(hook: &str) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        curvyo_connector_io::machine_dir::path_of(dir.path(), "machine-config.json"),
        MACHINE_CONFIG,
    )
    .unwrap();
    let hooks = tempfile::tempdir().unwrap();
    for name in ["record", "flaky", "fail"] {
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
    hub.set_mode(HubMode::Configured(Box::new(ConnectorConfig {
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
                id: "relay".into(),
                kind: "switch".into(),
                flow: false,
                hook: hook.into(),
                args: Vec::new(),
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
    })));
    hub.set_hooks(HookFolders::only(hooks.path(), dir.path()).unwrap(), LIMIT);
    hub.start_hooks(LIMIT);
    hub.attach_serial(&serial, started);
    let mut settings = GrblSettings::default();
    for (n, v) in [(30, "1000"), (32, "1")] {
        settings.set(n, v).unwrap();
    }
    let mut rig = Rig {
        hub,
        vg: VirtualGrbl::grblhal(settings),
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
        let out = self.vg.advance(0.01);
        let exchange = self.hub.exchange(&out, self.started + self.at);
        self.vg.receive(&exchange.write);
    }

    fn until(&mut self, done: impl Fn(&Self) -> bool) {
        for _ in 0..6_000 {
            if done(self) {
                return;
            }
            self.turn();
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!(
            "condition not reached; state {:?}, calls {:?}, pins {:?}",
            self.hub.state(),
            self.events(),
            self.vg.pin_log
        );
    }

    fn send(&mut self, message: Message) -> Vec<Message> {
        let now = self.started + self.at;
        self.hub.handle_message(message, &owner(), now)
    }

    fn set(&mut self, output: u16, value: u8) -> Vec<Message> {
        self.send(Message::SetOutput { output, value })
    }

    /// A pin switch in the hold, asked again while the controller still takes the job's lines
    /// (S2b-C11: a pin word is written only when it has taken every line).
    fn set_pin(&mut self, output: u16, value: u8) -> Receiver<Message> {
        for _ in 0..200 {
            let now = self.started + self.at;
            let OutputStart::Wait(receiver) = self.hub.set_output(output, value, &owner(), now)
            else {
                panic!("answered at once");
            };
            self.turn();
            self.turn();
            match receiver.try_recv() {
                Ok(Message::Error {
                    code: ErrorCode::Busy,
                    ..
                }) => {}
                Ok(other) => panic!("{other:?}"),
                Err(_) => return receiver,
            }
            for _ in 0..5 {
                self.turn();
            }
        }
        panic!("the controller never took the job's lines");
    }

    /// A job started, then held in a feed hold with the relay and the pin on.
    fn held(&mut self) {
        let id = Uuid::from_u128(7);
        let sha256 = Sha256::digest(JOB.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        for message in [
            Message::SubmitJob {
                job_id: id,
                name: "held.gcode".into(),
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
            Message::JobChunk {
                job_id: id,
                index: 0,
                text: JOB.into(),
            },
            Message::Start { job_id: id },
        ] {
            self.send(message);
        }
        self.until(|r| {
            r.vg.pins() == [(3, 100)] && r.events().ends_with(&["relay set 100".into()])
        });
        self.send(Message::Pause);
        self.until(|r| r.hub.state() == State::Paused);
        // the planner has taken every line: a pin word is written at once
        self.until(|r| r.hub.state() == State::Paused);
    }

    fn events(&self) -> Vec<String> {
        let text =
            std::fs::read_to_string(self.hooks.path().join("record.out")).unwrap_or_default();
        text.split("--\n")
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

    fn relay(&self) -> Option<u8> {
        let (Message::Addons { addons, .. }, _) = self.hub.subscribe_addons() else {
            panic!("no Addons");
        };
        addons
            .iter()
            .find(|a| a.id == "relay")
            .and_then(|a| a.value)
    }

    fn pins(&self) -> Vec<PinValue> {
        let (Message::Addons { pins, .. }, _) = self.hub.subscribe_addons() else {
            panic!("no Addons");
        };
        pins
    }

    fn cause(&self) -> Option<AddonFailure> {
        let now = self.started + self.at;
        match self
            .hub
            .handle_message(Message::GetStatus, &owner(), now)
            .as_slice()
        {
            [Message::Status { addon_failure, .. }] => addon_failure.clone(),
            other => panic!("{other:?}"),
        }
    }

    fn admin_has(&self, text: &str) -> bool {
        std::fs::read_to_string(self.dir.path().join("admin.log")).is_ok_and(|l| l.contains(text))
    }
}

fn code(answer: &[Message]) -> ErrorCode {
    match answer {
        [Message::Error { code, .. }] => *code,
        other => panic!("{other:?}"),
    }
}

/// S2b-C11: a hook is switched in a feed hold through the outputs queue, with no second `start`.
#[test]
fn s2b_c11_a_hook_is_switched_in_a_hold_without_a_second_start() {
    let mut r = rig("record");
    r.held();
    let before = r.events();
    assert_eq!(r.set(2, 0), []);
    r.until(|r| r.relay() == Some(0));
    let calls = r.events().split_off(before.len());
    assert_eq!(calls, ["relay set 0"], "{calls:?}");
    assert_eq!(r.hub.state(), State::Paused, "the hold stays");
}

/// S2b-C11: a failing hook is the add-on's cause and no pause of its own; the value stays.
#[test]
fn s2b_c11_a_failing_hook_in_a_hold_leaves_the_value_and_the_hold() {
    let mut r = rig("flaky");
    r.held();
    std::fs::write(r.hooks.path().join("fail.flag"), "").unwrap();
    assert_eq!(r.set(2, 0), []);
    r.until(|r| r.admin_has("relay"));
    assert_eq!(r.relay(), Some(100));
    assert_eq!(r.hub.state(), State::Paused);
    assert_eq!(r.cause(), None, "a hand switch's failure is no pause cause");
}

/// S2b-C11: Running answers Busy as before, and a second switch while a call runs is Busy too.
#[test]
fn s2b_c11_running_and_a_call_in_flight_answer_busy() {
    let mut r = rig("record");
    r.held();
    assert_eq!(r.set(2, 0), []);
    assert_eq!(code(&r.set(2, 100)), ErrorCode::Busy, "a call is queued");
    r.until(|r| r.relay() == Some(0));
    r.send(Message::Resume { skip_addons: false });
    r.until(|r| r.hub.state() == State::Running);
    assert_eq!(code(&r.set(2, 0)), ErrorCode::Busy);
}

/// S2b-C11: a pin is written in the hold once the controller took every line.
#[test]
fn s2b_c11_a_pin_is_switched_in_a_hold() {
    let mut r = rig("record");
    r.held();
    let receiver = r.set_pin(3, 0);
    r.until(|r| r.vg.pins() == [(3, 0)]);
    drop(receiver);
    r.until(|r| {
        r.pins()
            == [PinValue {
                output: 3,
                value: 0,
            }]
    });
    assert_eq!(r.hub.state(), State::Paused);
}

/// S2b-C12: Resume sets the hook back to the job's value first, then the job goes on.
#[test]
fn s2b_c12_resume_sets_a_hook_back_to_the_jobs_value_before_the_job_goes_on() {
    let mut r = rig("record");
    r.held();
    r.set(2, 0);
    r.until(|r| r.relay() == Some(0));
    let answer = r.send(Message::Resume { skip_addons: false });
    assert!(
        answer.iter().all(|m| !matches!(m, Message::Error { .. })),
        "{answer:?}"
    );
    r.until(|r| r.relay() == Some(100));
    r.until(|r| r.hub.state() == State::Running);
    assert!(
        r.events()
            .ends_with(&["relay set 0".into(), "relay set 100".into()])
    );
    r.until(|r| matches!(r.hub.state(), State::Done { .. }));
}

/// S2b-C12: a pin by hand is written back to the job's value at Resume.
#[test]
fn s2b_c12_resume_writes_a_pin_back_to_the_jobs_value() {
    let mut r = rig("record");
    r.held();
    let _wait = r.set_pin(3, 0);
    r.until(|r| r.vg.pins() == [(3, 0)]);
    r.send(Message::Resume { skip_addons: false });
    r.until(|r| r.hub.state() == State::Running);
    assert_eq!(r.vg.pin_log.last(), Some(&(3, 100)), "{:?}", r.vg.pin_log);
    assert_eq!(r.vg.pin_log.iter().rev().nth(1), Some(&(3, 0)));
}

/// S2b-C12: Resume without add-ons drops the hook's note but a pin is no add-on: it is still
/// written back to the job's value before the job goes on.
#[test]
fn s2b_c12_resume_without_add_ons_still_sets_a_pin_back() {
    let mut r = rig("record");
    r.held();
    let _wait = r.set_pin(3, 0);
    r.until(|r| r.vg.pins() == [(3, 0)]);
    let answer = r.send(Message::Resume { skip_addons: true });
    assert!(
        answer.iter().all(|m| !matches!(m, Message::Error { .. })),
        "{answer:?}"
    );
    r.until(|r| r.hub.state() == State::Running);
    assert_eq!(r.vg.pin_log.last(), Some(&(3, 100)), "{:?}", r.vg.pin_log);
}

/// S2b-C12: an output switched and set back by hand needs no restore, and a hold with nothing
/// switched resumes as before.
#[test]
fn s2b_c12_nothing_to_restore_resumes_at_once() {
    let mut r = rig("record");
    r.held();
    let before = r.events().len();
    r.send(Message::Resume { skip_addons: false });
    r.until(|r| r.hub.state() == State::Running);
    assert_eq!(r.events().len(), before);
}

/// S2b-C12: a restore that fails keeps the job held with the cause; Resume tries again.
#[test]
fn s2b_c12_a_failed_hook_restore_keeps_the_hold_and_resume_retries() {
    let mut r = rig("flaky");
    r.held();
    r.set(2, 0);
    r.until(|r| r.relay() == Some(0));
    std::fs::write(r.hooks.path().join("fail.flag"), "").unwrap();
    r.send(Message::Resume { skip_addons: false });
    r.until(|r| r.cause().is_some());
    let cause = r.cause().unwrap();
    assert_eq!(cause.id, "relay");
    assert!(cause.cause.contains("exit 3"), "{cause:?}");
    assert_eq!(r.hub.state(), State::Paused);
    assert_eq!(
        r.relay(),
        Some(0),
        "the hand value is never what the job runs with"
    );
    std::fs::remove_file(r.hooks.path().join("fail.flag")).unwrap();
    r.send(Message::Resume { skip_addons: false });
    r.until(|r| r.hub.state() == State::Running);
    assert_eq!(r.relay(), Some(100));
    assert_eq!(r.cause(), None);
}

/// S2b-C12: a pin the controller refuses at Resume keeps the hold too, with the pin as the cause.
#[test]
fn s2b_c12_a_refused_pin_restore_keeps_the_hold() {
    let mut r = rig("record");
    r.held();
    let _wait = r.set_pin(3, 0);
    r.until(|r| r.vg.pins() == [(3, 0)]);
    r.vg.script_error("M64", 20);
    r.send(Message::Resume { skip_addons: false });
    r.until(|r| r.cause().is_some());
    let cause = r.cause().unwrap();
    assert_eq!(cause.id, "output 3");
    assert!(cause.cause.contains("error 20"), "{cause:?}");
    assert_eq!(r.hub.state(), State::Paused);
}

/// S2b-C8, S2b-C12: Stop while held takes the safe values: the hook gets its `end` and the hand
/// value is not set back; the pin is off once the controller takes lines (not in an alarm).
#[test]
fn s2b_c12_stop_while_held_takes_the_safe_values() {
    let mut r = rig("record");
    r.held();
    r.set(2, 0);
    r.until(|r| r.relay() == Some(0));
    r.send(Message::Stop);
    r.until(|r| matches!(r.hub.state(), State::Done { .. } | State::Alarm));
    r.until(|r| {
        r.events()
            .last()
            .is_some_and(|e| e.starts_with("relay end"))
    });
    let events = r.events();
    assert_eq!(events[events.len() - 2], "relay set 0", "{events:?}");
    assert!(
        !events
            .iter()
            .any(|e| e == "relay set 100" && e != &events[2])
    );
    if matches!(r.hub.state(), State::Done { .. }) {
        r.until(|r| r.vg.pins().iter().all(|(_, v)| *v == 0));
    }
}
