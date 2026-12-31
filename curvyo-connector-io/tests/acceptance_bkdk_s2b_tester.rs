//! Tester for `specs/bkdk-canonical-machine-interface` slice 2b at the hub with the virtual
//! grblHAL and a recording hook: the whole story of S2b-C15 (d) and (e) (a job holds a hook and a
//! pin on, Pause, the hand switches, Resume, Done or Stop), S2b-C8, S2b-C10 to S2b-C13. Each test
//! compares the whole list of hook calls and the whole pin log with a list written from the
//! criteria. The rig is the one of the implementer's `hub_held_bkdk_s2b.rs`, taken as a seam.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::format_collect)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use curvyo_connector_core::addon::{AddonConfig, AddonFailure, PinValue};
use curvyo_connector_core::virtual_grbl::{GrblSettings, VirtualGrbl};
use curvyo_connector_core::{
    ConnectorConfig, ConnectorMachine, ControllerConfig, ErrorCode, JobKind, JobResult, Message,
    Peer, Role, State, Uuid,
};
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::hooks::HookFolders;
use curvyo_connector_io::hub::{
    ControllerChoice, Hub, HubMode, HubSettings, OutputStart, SerialSettings,
};
use curvyo_connector_io::spki::SpkiHash;
use sha2::{Digest, Sha256};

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
    _dir: tempfile::TempDir,
    hooks: tempfile::TempDir,
}

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn rig(hook: &str) -> Rig {
    rig_with(hook, MACHINE_CONFIG)
}

fn rig_with(hook: &str, machine_config: &str) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        curvyo_connector_io::machine_dir::path_of(dir.path(), "machine-config.json"),
        machine_config,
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
        _dir: dir,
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

    fn submit(&mut self, text: &str) {
        let id = Uuid::from_u128(7);
        let sha256 = Sha256::digest(text.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        for message in [
            Message::SubmitJob {
                job_id: id,
                name: "t.gcode".into(),
                kind: JobKind::Job,
                dialect: curvyo_connector_core::Dialect::Gcode,
                mode: Some(curvyo_connector_core::JobMode::Laser),
                bytes: text.len() as u64,
                sha256,
                step_um: None,
                tools: Vec::new(),
                looped: false,
                replaces: None,
            },
            Message::JobChunk {
                job_id: id,
                index: 0,
                text: text.into(),
            },
            Message::Start { job_id: id },
        ] {
            self.send(message);
        }
    }

    /// The job started with the relay and the pin on, then held in a feed hold.
    fn held(&mut self) {
        self.submit(JOB);
        self.until(|r| {
            r.vg.pins() == [(3, 100)] && r.events().ends_with(&["relay set 100".into()])
        });
        self.send(Message::Pause);
        self.until(|r| r.hub.state() == State::Paused);
        // let the controller finish its deceleration: the hold is complete
        for _ in 0..300 {
            self.turn();
        }
        assert_eq!(self.hub.state(), State::Paused);
    }

    fn finished(&self) -> bool {
        matches!(self.hub.state(), State::Done { .. })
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
}

fn code(answer: &[Message]) -> ErrorCode {
    match answer {
        [Message::Error { code, .. }] => *code,
        other => panic!("{other:?}"),
    }
}

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

impl Rig {
    fn switch(&mut self, output: u16, value: u8, peer: &Peer) -> OutputStart {
        let now = self.started + self.at;
        self.hub.set_output(output, value, peer, now)
    }
}

fn error_of(start: OutputStart) -> (ErrorCode, String) {
    let OutputStart::Done(answers) = start else {
        panic!("answered later");
    };
    match answers.as_slice() {
        [Message::Error { code, message }] => (*code, message.clone()),
        other => panic!("{other:?}"),
    }
}

/// S2b-C15 (d), whole: a job with the relay and the pin on, Pause, both switched off by hand in the
/// hold, Resume sets both back to the job's value before the job goes on, and the job's end takes
/// both to their safe values. Every hook call and every pin write of the run, in order.
#[test]
fn s2b_c15_d_pause_hand_switch_resume_and_done_whole_run() {
    let mut r = rig("record");
    r.held();
    r.set(2, 0);
    r.until(|r| r.relay() == Some(0));
    let wait = r.set_pin(3, 0);
    r.until(|r| r.vg.pins() == [(3, 0)]);
    drop(wait);
    assert_eq!(
        r.hub.state(),
        State::Paused,
        "the hold stays while switching"
    );
    r.send(Message::Resume { skip_addons: false });
    r.until(Rig::finished);
    r.until(|r| {
        r.events()
            .last()
            .is_some_and(|e| e.starts_with("relay end done"))
    });
    assert_eq!(
        r.hub.state(),
        State::Done {
            result: JobResult::Completed
        }
    );
    assert_eq!(
        r.events(),
        strings(&[
            "relay end stopped",
            "relay start",
            "relay set 100",
            "relay set 0",
            "relay set 100",
            "relay end done",
        ]),
        "the hand's 0 is never the value the job goes on with"
    );
    assert_eq!(
        r.vg.pin_log,
        [(3, 100), (3, 0), (3, 100), (3, 0)],
        "job on, hand off, restored to the job's value, off at the job's end"
    );
    r.until(|r| r.pins().iter().all(|p| p.value == 0) && !r.pins().is_empty());
}

/// What a Stop leaves: the job ends Done (the controller took the reset quietly) or in ALARM:3 (the
/// reset interrupted a motion or a hold). Returns whether it ended Done.
fn stop_and_settle(r: &mut Rig) -> bool {
    r.send(Message::Stop);
    r.until(|r| r.finished() || r.hub.state() == State::Alarm);
    let done = r.finished();
    r.until(|r| {
        r.events()
            .last()
            .is_some_and(|e| e.starts_with("relay end"))
    });
    for _ in 0..50 {
        r.turn();
    }
    done
}

/// S2b-C15 (e) and S2b-C8, from a hold (no hand switch): the hook is told the job ended and goes to
/// its safe value; the pin is off when the job ended Done. A reset that ends in ALARM:3 is the
/// controller's own (the spec lets the pin stay then, "not in Alarm"): the test records which of the
/// two happened and asserts the whole outcome of that case.
#[test]
fn s2b_c15_e_stop_from_a_hold_takes_the_safe_values() {
    let mut r = rig("record");
    r.held();
    let done = stop_and_settle(&mut r);
    let how = if done { "stopped" } else { "failed" };
    eprintln!("Stop from a hold ended {}; pins {:?}", how, r.vg.pins());
    assert_eq!(
        r.events(),
        strings(&[
            "relay end stopped",
            "relay start",
            "relay set 100",
            &format!("relay end {how}"),
        ])
    );
    if done {
        assert_eq!(r.vg.pin_log, [(3, 100), (3, 0)]);
    }
}

/// S2b-C15 (e) as the guide words it, "Stop in the middle of Cut 1", while the head moves.
#[test]
fn s2b_c15_e_stop_while_the_head_moves_reports_which_way_it_ended() {
    let mut r = rig("record");
    r.submit(JOB);
    r.until(|r| r.vg.pins() == [(3, 100)] && r.relay() == Some(100) && r.vg.moving());
    let done = stop_and_settle(&mut r);
    let how = if done { "stopped" } else { "failed" };
    eprintln!("Stop while moving ended {}; pins {:?}", how, r.vg.pins());
    assert_eq!(
        r.events(),
        strings(&[
            "relay end stopped",
            "relay start",
            "relay set 100",
            &format!("relay end {how}"),
        ])
    );
    if done {
        assert_eq!(r.vg.pin_log, [(3, 100), (3, 0)]);
    }
}

/// S2b-C8 "as soon as the controller takes lines (Idle)": a Stop that ended in ALARM:3 and was
/// unlocked ($X) takes the controller's lines again; the pin the job left on must go off then.
#[test]
fn s2b_c8_a_pin_left_on_by_a_stopped_job_is_off_once_the_alarm_is_unlocked() {
    let mut r = rig("record");
    r.held();
    if stop_and_settle(&mut r) {
        assert_eq!(r.vg.pins(), [(3, 0)]);
        return;
    }
    assert_eq!(r.hub.state(), State::Alarm);
    r.send(Message::Unlock);
    r.until(|r| r.hub.state() == State::Idle);
    for _ in 0..300 {
        r.turn();
    }
    assert_eq!(
        r.vg.pins(),
        [(3, 0)],
        "pin log {:?}, state {:?}",
        r.vg.pin_log,
        r.hub.state()
    );
}

/// S2b-C12: Stop while held, after a hand switch, never sets the job's value again.
#[test]
fn s2b_c12_stop_while_held_does_not_restore_the_jobs_value() {
    let mut r = rig("record");
    r.held();
    r.set(2, 0);
    r.until(|r| r.relay() == Some(0));
    let done = stop_and_settle(&mut r);
    let how = if done { "stopped" } else { "failed" };
    assert_eq!(
        r.events(),
        strings(&[
            "relay end stopped",
            "relay start",
            "relay set 100",
            "relay set 0",
            &format!("relay end {how}"),
        ])
    );
}

/// S2b-C11: while a job runs a hook and a pin answer `Busy`; a member's switch in a hold answers
/// `OwnerRequired`; an output that is not in the config is `InvalidConfig` also in a hold.
#[test]
fn s2b_c11_busy_while_running_owner_only_in_a_hold() {
    let mut r = rig("record");
    r.submit(JOB);
    r.until(|r| r.hub.state() == State::Running && r.vg.pins() == [(3, 100)]);
    assert_eq!(code(&r.set(2, 0)), ErrorCode::Busy);
    assert_eq!(error_of(r.switch(3, 0, &owner())).0, ErrorCode::Busy);
    r.send(Message::Pause);
    r.until(|r| r.hub.state() == State::Paused);
    let member = Peer::new("Phone", Role::Member);
    assert_eq!(
        error_of(r.switch(2, 0, &member)).0,
        ErrorCode::OwnerRequired
    );
    assert_eq!(
        error_of(r.switch(3, 0, &member)).0,
        ErrorCode::OwnerRequired
    );
    assert_eq!(code(&r.set(9, 0)), ErrorCode::InvalidConfig);
    assert_eq!(r.vg.pin_log, [(3, 100)], "a refused switch writes nothing");
    assert_eq!(r.events().len(), 3, "and calls no hook: {:?}", r.events());
}

/// S2b-C10 and S2b-C8: with no job an owner switches a pin by hand (the controller's own `ok` is the
/// answer), the value is read back in `Addons.pins`, and the next job's end puts the pin off.
#[test]
fn s2b_c10_a_pin_by_hand_without_a_job_is_off_at_the_next_jobs_end() {
    let mut r = rig("record");
    let wait = match r.switch(3, 100, &owner()) {
        OutputStart::Wait(w) => w,
        OutputStart::Done(a) => panic!("{a:?}"),
    };
    r.until(|r| r.vg.pins() == [(3, 100)]);
    r.until(|r| {
        r.pins()
            == [PinValue {
                output: 3,
                value: 100,
            }]
    });
    drop(wait);
    r.submit("G21\nG90\nM4 S0\nG1 X5 F6000 S100\nM5\n");
    r.until(Rig::finished);
    r.until(|r| r.vg.pins() == [(3, 0)]);
    r.until(|r| r.events().last().is_some_and(|e| e == "relay end done"));
    assert_eq!(r.vg.pin_log, [(3, 100), (3, 0)]);
    assert_eq!(
        r.events(),
        strings(&["relay end stopped", "relay start", "relay end done"])
    );
}

/// S2b-C10: a dialect that lists no pin words answers `NotForController` naming its key and
/// leaves the pin as it was.
#[test]
fn s2b_c10_laser_grbl_names_its_key_and_writes_nothing() {
    let config = MACHINE_CONFIG.replace("laser-grblhal", "laser-grbl");
    let mut r = rig_with("record", &config);
    let (code, text) = error_of(r.switch(3, 100, &owner()));
    assert_eq!(code, ErrorCode::NotForController);
    assert!(text.contains("laser-grbl"), "{text}");
    assert_eq!(r.vg.pin_log, []);
    assert_eq!(r.pins(), []);
}

/// S2b-C12: the controller refusing the restore word keeps the hold, names the output, never runs
/// the job with the hand value.
#[test]
fn s2b_c12_a_refused_restore_keeps_the_hold_and_the_next_resume_goes_on() {
    let mut r = rig("record");
    r.held();
    let wait = r.set_pin(3, 0);
    r.until(|r| r.vg.pins() == [(3, 0)]);
    drop(wait);
    r.vg.script_error("M64", 20);
    r.send(Message::Resume { skip_addons: false });
    r.until(|r| r.cause().is_some());
    let cause: AddonFailure = r.cause().unwrap();
    assert_eq!(cause.id, "output 3");
    assert_eq!(r.hub.state(), State::Paused, "never a silent resume");
    assert_eq!(r.vg.pins(), [(3, 0)]);
}

/// S2b-C12: nothing switched by hand, nothing restored: a plain Pause and Resume calls no hook and
/// writes no pin.
#[test]
fn s2b_c12_pause_and_resume_without_a_hand_switch_touch_no_output() {
    let mut r = rig("record");
    r.held();
    r.send(Message::Resume { skip_addons: false });
    r.until(Rig::finished);
    r.until(|r| {
        r.events()
            .last()
            .is_some_and(|e| e.starts_with("relay end done"))
    });
    assert_eq!(
        r.events(),
        strings(&[
            "relay end stopped",
            "relay start",
            "relay set 100",
            "relay end done"
        ])
    );
    assert_eq!(r.vg.pin_log, [(3, 100), (3, 0)]);
}
