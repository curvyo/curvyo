//! `specs/0159` slice 9 at the hub's read/write seam (criteria 95, 97, 98, 100): the plotter
//! goldens through `hpgl-serial` against a fake HPGL device that sends XOFF at 256 bytes, through
//! `gpgl-usb` against a scripted GP-GL device that is not ready for three polls, a job of the
//! wrong dialect refused, and a cutter lost mid-job. The hub is driven by hand with made-up
//! instants, as the serial and USB threads would drive it.
#![allow(clippy::unwrap_used, clippy::format_collect)]

use std::time::{Duration, Instant};

use curvyo_connector_core::{
    Dialect, FlowControl, JobKind, JobMode, JobResult, Message, Peer, RejectReason, State,
};
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::hub::{ControllerChoice, Hub, HubSettings, SerialSettings, UsbSettings};
use curvyo_connector_io::spki::SpkiHash;
use sha2::{Digest, Sha256};
use uuid::Uuid;

const DT: Duration = Duration::from_millis(10);
const XOFF: u8 = 0x13;
const XON: u8 = 0x11;

fn golden(name: &str) -> String {
    let path = format!(
        "{}/../curvyo-cutter-core/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn goldens(extension: &str) -> Vec<String> {
    let dir = format!(
        "{}/../curvyo-cutter-core/tests/fixtures",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("cutter_") && n.ends_with(extension))
        .collect();
    names.sort();
    assert!(!names.is_empty(), "no {extension} goldens");
    names
}

fn hub(choice: ControllerChoice) -> (Hub, Instant, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let started = Instant::now();
    let (hub, _notices) = Hub::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            controller: choice,
            require_local_start: false,
            connector_name: "Test".into(),
            spki: SpkiHash::of_spki_der(b"test"),
        },
        started,
    );
    (hub, started, dir)
}

/// Sends `text` as a job of `dialect` and `mode`; the answers.
fn submit(
    hub: &Hub,
    text: &str,
    dialect: Dialect,
    mode: Option<JobMode>,
    now: Instant,
) -> Vec<Message> {
    let id = Uuid::from_u128(1);
    let sha256 = Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let mut answers = hub.handle_message(
        Message::SubmitJob {
            job_id: id,
            name: "cut".into(),
            kind: JobKind::Job,
            dialect,
            mode,
            bytes: text.len() as u64,
            sha256,
            step_um: None,
            tools: Vec::new(),
            looped: false,
            replaces: None,
        },
        &Peer::host(),
        now,
    );
    if answers
        .iter()
        .any(|m| matches!(m, Message::JobRejected { .. }))
    {
        return answers;
    }
    answers.extend(hub.handle_message(
        Message::JobChunk {
            job_id: id,
            index: 0,
            text: text.into(),
        },
        &Peer::host(),
        now,
    ));
    answers.extend(hub.handle_message(Message::Start { job_id: id }, &Peer::host(), now));
    answers
}

fn hpgl_serial() -> SerialSettings {
    SerialSettings {
        port: "/dev/ttyCutter".into(),
        baud: 9_600,
        spindle: false,
        timing: Timing::default(),
        cutter: Some(FlowControl::XonXoff),
    }
}

/// An HPGL cutter: records every byte, sends XOFF once `xoff_at` bytes arrived and XON after
/// `hold` turns of its own.
struct HpglDevice {
    received: Vec<u8>,
    xoff_at: usize,
    held_since: Option<u32>,
    hold: u32,
    after_xoff: usize,
}

impl HpglDevice {
    fn turn(&mut self, written: &[u8], turn: u32) -> Vec<u8> {
        if self.held_since.is_some() {
            self.after_xoff += written.len();
        }
        self.received.extend_from_slice(written);
        match self.held_since {
            None if self.received.len() >= self.xoff_at && self.after_xoff == 0 => {
                self.held_since = Some(turn);
                vec![XOFF]
            }
            Some(since) if turn - since == self.hold => {
                self.held_since = None;
                vec![XON]
            }
            _ => Vec::new(),
        }
    }
}

#[test]
fn p100_every_hpgl_golden_arrives_byte_identical_with_xoff_at_256_bytes() {
    for name in goldens(".plt") {
        let text = golden(&name);
        let serial = hpgl_serial();
        let (hub, started, _dir) = hub(ControllerChoice::Serial(serial.clone()));
        hub.attach_serial(&serial, started);
        let mut device = HpglDevice {
            received: Vec::new(),
            xoff_at: 256,
            held_since: None,
            hold: 20,
            after_xoff: 0,
        };
        let mut at = Duration::ZERO;
        let mut read = hub.exchange(&[], started).write;
        assert_eq!(read, Vec::<u8>::new());
        let answers = submit(&hub, &text, Dialect::Hpgl, None, started);
        assert!(
            !answers
                .iter()
                .any(|m| matches!(m, Message::JobRejected { .. })),
            "{name}: {answers:?}"
        );
        for turn in 0..10_000 {
            at += DT;
            let exchange = hub.exchange(&read, started + at);
            read = device.turn(&exchange.write, turn);
            if hub.state()
                == (State::Done {
                    result: JobResult::Completed,
                })
            {
                break;
            }
        }
        assert_eq!(
            hub.state(),
            State::Done {
                result: JobResult::Completed
            },
            "{name}"
        );
        assert_eq!(device.received, text.as_bytes(), "{name}");
        if text.len() > 256 {
            // No new chunk after XOFF: at most the 64-byte chunk already in flight.
            assert!(device.after_xoff <= 64, "{name}: {}", device.after_xoff);
        }
    }
}

/// A GP-GL cutter: answers each ESC ENQ from its script (then ready), records the rest.
struct GpglDevice {
    script: Vec<&'static [u8]>,
    received: Vec<u8>,
    polls: usize,
}

impl GpglDevice {
    fn turn(&mut self, written: &[u8]) -> Vec<u8> {
        let mut reply = Vec::new();
        let mut rest = written;
        while let Some(at) = rest.windows(2).position(|w| w == b"\x1b\x05") {
            self.received.extend_from_slice(&rest[..at]);
            self.polls += 1;
            let status = if self.script.is_empty() {
                b"0" as &[u8]
            } else {
                self.script.remove(0)
            };
            reply.extend_from_slice(status);
            reply.push(0x03);
            rest = &rest[at + 2..];
        }
        self.received.extend_from_slice(rest);
        reply
    }
}

#[test]
fn p100_every_gpgl_golden_arrives_byte_identical_after_three_not_ready_polls() {
    for name in goldens(".gpgl") {
        let text = golden(&name);
        let usb = UsbSettings {
            device: None,
            timing: Timing::default(),
        };
        let (hub, started, _dir) = hub(ControllerChoice::Usb(usb.clone()));
        hub.attach_usb(&usb, "0b4d:1137");
        let mut device = GpglDevice {
            script: vec![b"2", b"2", b"2"],
            received: Vec::new(),
            polls: 0,
        };
        let mut read = hub.exchange(&[], started).write;
        let answers = submit(&hub, &text, Dialect::Gpgl, None, started);
        assert!(
            !answers
                .iter()
                .any(|m| matches!(m, Message::JobRejected { .. })),
            "{name}: {answers:?}"
        );
        let mut at = Duration::ZERO;
        for _ in 0..10_000 {
            at += DT;
            let exchange = hub.exchange(&read, started + at);
            read = device.turn(&exchange.write);
            if matches!(hub.state(), State::Done { .. }) {
                break;
            }
        }
        assert_eq!(
            hub.state(),
            State::Done {
                result: JobResult::Completed
            },
            "{name}"
        );
        assert_eq!(device.received, text.as_bytes(), "{name}");
        assert!(device.polls > 3, "{name}");
    }
}

#[test]
fn p95_an_hpgl_job_to_a_grbl_connector_is_refused_before_any_byte() {
    let (hub, started, _dir) = hub(ControllerChoice::Fake(
        curvyo_connector_io::hub::FakeSettings {
            lines_per_second: 20,
            alarm_at_line: None,
            spindle: false,
        },
    ));
    let list_before = hub.job_list();
    let answers = submit(
        &hub,
        &golden("cutter_hpgl_square.plt"),
        Dialect::Hpgl,
        None,
        started,
    );
    assert!(
        answers.iter().any(|m| matches!(
            m,
            Message::JobRejected {
                reason: RejectReason::DialectMismatch,
                ..
            }
        )),
        "{answers:?}"
    );
    assert_eq!(hub.job_list(), list_before);
    // A G-code job of the wrong mode is refused the same way.
    let answers = submit(
        &hub,
        "G0 X1\n",
        Dialect::Gcode,
        Some(JobMode::Spindle),
        started,
    );
    assert!(
        answers.iter().any(|m| matches!(
            m,
            Message::JobRejected {
                reason: RejectReason::ModeMismatch,
                ..
            }
        )),
        "{answers:?}"
    );
}

#[test]
fn p100_a_cutter_lost_mid_job_fails_it_with_cutter_disconnected() {
    let serial = hpgl_serial();
    let (hub, started, _dir) = hub(ControllerChoice::Serial(serial.clone()));
    hub.attach_serial(&serial, started);
    let _ = hub.exchange(&[], started);
    let text = golden("cutter_hpgl_cut_draw.plt");
    let _ = submit(&hub, &text, Dialect::Hpgl, None, started);
    let _ = hub.exchange(&[], started + DT);
    assert_eq!(hub.state(), State::Running);
    hub.lose(
        &serial.port,
        "Lost the cutter: gone".to_owned(),
        started + DT * 2,
    );
    let status = format!("{:?} {:?}", hub.status(), hub.job_list());
    assert!(status.contains("Cutter disconnected"), "{status}");
}
