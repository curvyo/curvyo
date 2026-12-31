//! `specs/bkdk-canonical-machine-interface` slice 2b, step Q6, at the hub: a pin output switched
//! by hand against the virtual grblHAL (S2b-C10), `Addons.pins` (S2b-C13) and a job's pins
//! switched off at its end (S2b-C8). The hub is driven by hand with the virtual machine in one
//! process.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::format_collect)]

use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use curvyo_connector_core::addon::PinValue;
use curvyo_connector_core::virtual_grbl::{GrblSettings, VirtualGrbl};
use curvyo_connector_core::{
    ConnectorConfig, ConnectorMachine, ControllerConfig, ErrorCode, JobKind, Message, Peer, Role,
    State, Uuid,
};
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::hub::{
    ControllerChoice, Hub, HubMode, HubSettings, OutputStart, SerialSettings,
};
use curvyo_connector_io::spki::SpkiHash;
use sha2::{Digest, Sha256};

const DT: Duration = Duration::from_millis(10);
const PORT: &str = "/dev/ttyHub";

/// Output 3 is a digital pin 3, output 4 an analog pin 1, output 2 a relay hook.
fn config(dialect: &str) -> String {
    format!(
        r#"{{"format":2,"laser":{{"dialect":"{dialect}"}},"outputs":[
  {{"output":3,"kind":"digital","target":{{"pin":{{"number":3}}}}}},
  {{"output":4,"kind":"analog","target":{{"pin":{{"number":1}}}}}},
  {{"output":2,"kind":"digital","target":{{"hook":{{"id":"relay","safe":0}}}}}}]}}"#
    )
}

struct Rig {
    hub: Hub,
    vg: VirtualGrbl,
    started: Instant,
    at: Duration,
    _dir: tempfile::TempDir,
}

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn rig(dialect: &str) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        curvyo_connector_io::machine_dir::path_of(dir.path(), "machine-config.json"),
        config(dialect),
    )
    .unwrap();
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
            addons: Vec::new(),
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
        for _ in 0..5_000 {
            if done(self) {
                return;
            }
            self.turn();
        }
        panic!("condition not reached; state {:?}", self.hub.state());
    }

    fn now(&self) -> Instant {
        self.started + self.at
    }

    fn pins(&self) -> Vec<PinValue> {
        let (Message::Addons { pins, .. }, _) = self.hub.subscribe_addons() else {
            panic!("no Addons");
        };
        pins
    }

    fn switch(&mut self, output: u16, value: u8, peer: &Peer) -> OutputStart {
        let now = self.now();
        self.hub.set_output(output, value, peer, now)
    }

    fn run_job(&mut self, text: &str) {
        let id = Uuid::from_u128(7);
        let sha256 = Sha256::digest(text.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let now = self.now();
        for message in [
            Message::SubmitJob {
                job_id: id,
                name: "pins.gcode".into(),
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
            self.hub.handle_message(message, &owner(), now);
        }
    }
}

fn expect_error(start: OutputStart) -> (ErrorCode, String) {
    let OutputStart::Done(answers) = start else {
        panic!("answered later");
    };
    let [Message::Error { code, message }] = answers.as_slice() else {
        panic!("{answers:?}");
    };
    (*code, message.clone())
}

fn waiting(start: OutputStart) -> Receiver<Message> {
    match start {
        OutputStart::Wait(receiver) => receiver,
        OutputStart::Done(answers) => panic!("{answers:?}"),
    }
}

#[test]
fn s2b_c10_the_owner_switches_a_pin_and_addons_pins_shows_its_value() {
    let mut rig = rig("laser-grblhal");
    assert_eq!(rig.pins(), [], "nothing is known at the start");
    let receiver = waiting(rig.switch(3, 100, &owner()));
    rig.until(|r| r.vg.pins() == [(3, 100)]);
    rig.until(|r| !r.pins().is_empty());
    assert_eq!(
        rig.pins(),
        [PinValue {
            output: 3,
            value: 100
        }]
    );
    assert!(
        matches!(
            receiver.try_recv(),
            Err(std::sync::mpsc::TryRecvError::Disconnected)
        ),
        "an ok is no message: the push is the answer"
    );
    let receiver = waiting(rig.switch(4, 40, &owner()));
    rig.until(|r| r.pins().len() == 2);
    assert_eq!(
        rig.pins(),
        [
            PinValue {
                output: 3,
                value: 100
            },
            PinValue {
                output: 4,
                value: 40
            }
        ]
    );
    drop(receiver);
}

#[test]
fn s2b_c10_a_members_switch_is_owner_required() {
    let mut rig = rig("laser-grblhal");
    let member = Peer::new("Phone", Role::Member);
    let (code, _) = expect_error(rig.switch(3, 100, &member));
    assert_eq!(code, ErrorCode::OwnerRequired);
    assert_eq!(rig.vg.pin_log, []);
}

#[test]
fn s2b_c10_a_dialect_without_pin_words_gives_not_for_controller_by_key() {
    let mut rig = rig("laser-grbl");
    let (code, text) = expect_error(rig.switch(3, 100, &owner()));
    assert_eq!(code, ErrorCode::NotForController);
    assert!(
        text.contains("laser-grbl") && text.contains("M64"),
        "{text}"
    );
}

#[test]
fn s2b_c10_the_controllers_error_is_the_cause_and_the_value_stays() {
    let mut rig = rig("laser-grblhal");
    rig.vg.script_error("M64", 20);
    let receiver = waiting(rig.switch(3, 100, &owner()));
    rig.until(|_| {
        receiver.try_recv().is_ok_and(|m| {
            let Message::Error { code, message } = m else {
                return false;
            };
            assert_eq!(code, ErrorCode::NotForController);
            assert!(message.contains("error 20"), "{message}");
            true
        })
    });
    assert_eq!(rig.pins(), []);
    assert_eq!(rig.vg.pins(), []);
}

#[test]
fn s2b_c10_a_running_job_keeps_the_switch_out() {
    let mut rig = rig("laser-grblhal");
    rig.run_job("G21\nG90\nM4 S0\nG1 X500 F60 S100\nM5\n");
    rig.until(|r| r.hub.state() == State::Running);
    let (code, text) = expect_error(rig.switch(3, 100, &owner()));
    assert_eq!(code, ErrorCode::Busy);
    assert_eq!(text, "A job is running");
}

#[test]
fn s2b_c8_the_pin_a_job_left_on_is_off_at_done_and_addons_pins_shows_it() {
    let mut rig = rig("laser-grblhal");
    rig.run_job("G21\nG90\nM4 S0\nM64 P3\nG1 X5 F600 S100\nM5\n");
    rig.until(|r| matches!(r.hub.state(), State::Done { .. }));
    assert_eq!(
        rig.hub.state(),
        State::Done {
            result: curvyo_connector_core::JobResult::Completed
        }
    );
    assert_eq!(rig.vg.pin_log.last(), Some(&(3, 0)));
    rig.until(|r| {
        r.pins()
            == [PinValue {
                output: 3,
                value: 0,
            }]
    });
}
