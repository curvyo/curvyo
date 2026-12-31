//! `specs/0177` criterion 11 with a controller double that panics; all times are passed in.

use curvyo_connector_core::{Dialect, JobKind, JobMode};
use std::time::{Duration, Instant};

use curvyo_connector_core::{ControllerCommand, ControllerInfo, Event, Job, Message, Peer, State};

use super::super::{ControllerChoice, FakeSettings, Hub, HubSettings, SerialSettings};
use crate::controller::{Advance, Controller};
use crate::grbl::controller::SAFETY;
use crate::spki::SpkiHash;

/// Panics in `advance`, or in `command` when told so.
pub(in crate::hub) struct Panics {
    pub(in crate::hub) on_command: bool,
}

impl Controller for Panics {
    fn info(&self) -> Option<ControllerInfo> {
        None
    }

    fn command(&mut self, _: &ControllerCommand, _: Option<&Job>, _: Duration) -> Vec<Event> {
        assert!(!self.on_command, "the command panics");
        Vec::new()
    }

    fn advance(&mut self, _: &[u8], _: Duration) -> Advance {
        assert!(self.on_command, "the advance panics");
        Advance::default()
    }
}

fn hub(controller: ControllerChoice, start: Instant) -> (Hub, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let (hub, _notices) = Hub::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            controller,
            require_local_start: false,
            connector_name: "Test".into(),
            spki: SpkiHash::of_spki_der(b"test"),
        },
        start,
    );
    (hub, dir)
}

pub(in crate::hub) fn fake() -> ControllerChoice {
    ControllerChoice::Fake(FakeSettings {
        lines_per_second: 1,
        alarm_at_line: None,
        spindle: false,
    })
}

pub(in crate::hub) fn detail(hub: &Hub) -> Option<String> {
    match hub.status() {
        Message::Status { detail, .. } => detail,
        other => panic!("not a status: {other:?}"),
    }
}

pub(in crate::hub) fn at(start: Instant, ms: u64) -> Instant {
    start + Duration::from_millis(ms)
}

#[test]
fn c11_a_panic_shows_controller_failed_and_the_waits_double() {
    let start = Instant::now();
    let (hub, _dir) = hub(fake(), start);
    hub.set_test_controller(Box::new(Panics { on_command: false }));

    hub.tick(start);
    assert_eq!(hub.state(), State::NoController);
    assert_eq!(detail(&hub).as_deref(), Some("Controller failed"));
    hub.tick(at(start, 999));
    assert_eq!(hub.state(), State::NoController);
    hub.tick(at(start, 1000));
    assert_eq!(hub.state(), State::Idle, "tried again after 1 s");

    hub.set_test_controller(Box::new(Panics { on_command: false }));
    hub.tick(at(start, 1100));
    hub.tick(at(start, 3099));
    assert_eq!(hub.state(), State::NoController);
    hub.tick(at(start, 3100));
    assert_eq!(hub.state(), State::Idle, "then after 2 s");
}

#[test]
fn c11_a_panic_in_a_command_ends_the_job_and_nothing_resumes() {
    let start = Instant::now();
    let (hub, _dir) = hub(fake(), start);
    hub.set_test_controller(Box::new(Panics { on_command: true }));
    let peer = Peer::host();
    let job_id = uuid::Uuid::from_u128(1);
    let text = "G1 X1 F1000\n";
    let submit = Message::SubmitJob {
        job_id,
        name: "a.gcode".into(),
        kind: JobKind::Job,
        dialect: Dialect::Gcode,
        mode: Some(JobMode::Laser),
        bytes: text.len() as u64,
        step_um: None,
        tools: Vec::new(),
        looped: false,
        replaces: None,
        sha256: {
            use sha2::Digest as _;
            crate::hex::encode(&sha2::Sha256::digest(text.as_bytes()))
        },
    };
    hub.handle_message(submit, &peer, start);
    let chunk = Message::JobChunk {
        job_id,
        index: 0,
        text: text.into(),
    };
    hub.handle_message(chunk, &peer, start);
    assert_eq!(hub.state(), State::Ready);
    hub.handle_message(Message::Start { job_id }, &peer, start);
    assert_eq!(hub.state(), State::NoController);
    hub.tick(at(start, 1000));
    assert_ne!(hub.state(), State::Running, "no job resumes by itself");
}

#[test]
fn c11_the_stop_goes_out_before_the_port_closes_and_the_port_waits() {
    let start = Instant::now();
    let serial = SerialSettings {
        port: "/dev/null-test".into(),
        baud: 115_200,
        spindle: false,
        cutter: None,
        timing: crate::grbl::Timing::default(),
    };
    let (hub, _dir) = hub(ControllerChoice::Serial(serial.clone()), start);
    hub.attach_serial(&serial, start);
    hub.set_test_controller(Box::new(Panics { on_command: false }));

    let exchange = hub.exchange(&[], start);
    assert!(exchange.close);
    assert_eq!(exchange.write, SAFETY);
    assert!(!hub.may_open(at(start, 999)));
    assert!(hub.may_open(at(start, 1000)));
    assert_eq!(
        hub.exchange(&[], at(start, 1000)),
        super::super::Exchange::default()
    );
}
