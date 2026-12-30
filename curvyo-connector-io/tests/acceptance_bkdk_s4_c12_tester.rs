//! Tester round 2: `specs/bkdk-canonical-machine-interface` S4-C11 and S4-C12 at the hub over the
//! virtual Smoothie (a double of the documented protocol, not firmware): a canonical laser job
//! streams the `laser-smoothie` text whole, runs to Done, the board's burns are the job's burns in
//! order, an `error` at a chosen line ends it Failed with that line, Stop of a burning job writes
//! `M5` first, and Continue job on a laser job is `NotForController` "Not for laser jobs yet".
//! The hub is driven by hand with made-up instants, nothing sleeps.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use curvyo_connector_core::virtual_smoothie::VirtualSmoothie;
use curvyo_connector_core::{
    Dialect, ErrorCode, JobKind, JobMode, JobResult, Message, Peer, Role, State,
};
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::hub::{
    ControllerChoice, Hub, HubSettings, SmoothieLink, SmoothieSettings, TcpSettings,
};
use curvyo_connector_io::spki::SpkiHash;
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// A canonical laser job: one cut and a straight burn line, dynamic power, no air.
const JOB: &str = "(curvyo canonical 1 laser)\nG21\nG90\nM4 S0\nG0 X0 Y0\nG1 X1 Y0 S500 F6000\nG1 X2 Y0 S250\nG0 X2 Y1\nG1 X3 Y1 S1000\nM5\nG0 X0 Y0\nM2\n";
/// What the `laser-smoothie` table makes of it (S is a fraction, no M4, no M5 word).
const WANT: [&str; 9] = [
    "G21",
    "G90",
    "G17",
    "G0 X0.000 Y0.000",
    "G1 X1.000 Y0.000 F6000 S0.500",
    "G1 X2.000 Y0.000 S0.250",
    "G0 X2.000 Y1.000",
    "G1 X3.000 Y1.000 S1.000",
    "G0 X0.000 Y0.000",
];

fn sha(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

struct Rig {
    hub: Hub,
    board: VirtualSmoothie,
    link: String,
    t0: Instant,
    now: Duration,
    speed: f64,
    me: Peer,
    read: Vec<u8>,
    _dir: tempfile::TempDir,
}

fn rig(speed: f64) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let s = SmoothieSettings {
        link: SmoothieLink::Tcp(TcpSettings {
            host: "127.0.0.1".into(),
            port: 5029,
            spindle: false,
            timing: Timing::default(),
        }),
        config_file: "/sd/config".into(),
    };
    let link = s.link_name();
    let (hub, _n) = Hub::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            controller: ControllerChoice::Smoothie(s),
            require_local_start: false,
            connector_name: "Tester laser".into(),
            spki: SpkiHash::of_spki_der(b"test"),
        },
        t0,
    );
    hub.attach_linked(&link, t0);
    let mut r = Rig {
        hub,
        board: VirtualSmoothie::new(
            "alpha_steps_per_mm 80\nbeta_steps_per_mm 80\nplanner_queue_size 32\n",
        ),
        link,
        t0,
        now: Duration::ZERO,
        speed,
        me: Peer::new("Laptop", Role::Owner),
        read: Vec::new(),
        _dir: dir,
    };
    for _ in 0..8 {
        r.turn();
    }
    r
}

impl Rig {
    fn at(&self) -> Instant {
        self.t0 + self.now
    }

    fn turn(&mut self) {
        self.now += Duration::from_millis(50);
        let at = self.at();
        let read = std::mem::take(&mut self.read);
        let write = self.hub.exchange(&read, at).write;
        self.board.receive(&write);
        self.read = self.board.advance(self.speed);
    }

    fn until(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
        for _ in 0..8_000 {
            if done(self) {
                return;
            }
            self.turn();
        }
        panic!("{what}: not reached, state {:?}", self.hub.state());
    }

    fn msg(&self, m: Message) -> Vec<Message> {
        self.hub.handle_message(m, &self.me, self.at())
    }

    fn submit(&self, text: &str, dialect: Dialect, mode: Option<JobMode>) -> Vec<Message> {
        let mut a = self.msg(Message::SubmitJob {
            job_id: Uuid::from_u128(0x88),
            name: "laser.ngc".into(),
            kind: JobKind::Job,
            dialect,
            mode,
            bytes: text.len() as u64,
            sha256: sha(text),
            step_um: None,
            tools: Vec::new(),
            looped: false,
            replaces: None,
        });
        a.extend(self.msg(Message::JobChunk {
            job_id: Uuid::from_u128(0x88),
            index: 0,
            text: text.to_owned(),
        }));
        a
    }

    fn start(&self) {
        self.msg(Message::Start {
            job_id: Uuid::from_u128(0x88),
        });
    }

    fn finished(&self) -> bool {
        matches!(self.hub.state(), State::Done { .. })
    }
}

fn want() -> Vec<String> {
    WANT.iter().map(|l| (*l).to_owned()).collect()
}

fn job_lines(r: &Rig) -> Vec<String> {
    r.board
        .lines
        .iter()
        .filter(|l| {
            !l.is_empty()
                && !l.starts_with('$')
                && !l.starts_with("M115")
                && !l.starts_with("M114")
                && !l.starts_with("version")
                && !l.starts_with("get ")
        })
        .cloned()
        .collect()
}

#[test]
fn s4_c11_c12_a_laser_job_streams_the_smoothie_text_whole_and_burns_in_order() {
    let mut r = rig(0.5);
    let a = r.submit(JOB, Dialect::Rs274ngc, None);
    assert!(
        !a.iter()
            .any(|m| matches!(m, Message::Error { .. } | Message::JobRejected { .. })),
        "{a:?}"
    );
    r.start();
    r.until("done", Rig::finished);
    assert_eq!(
        r.hub.state(),
        State::Done {
            result: JobResult::Completed
        }
    );
    let got = job_lines(&r);
    let tail: Vec<String> = got[got.len() - want().len()..].to_vec();
    assert_eq!(tail, want(), "whole job as the board got it: {got:?}");
    assert_eq!(
        r.board.burn_log(),
        vec![
            "burn to X1.000 Y0.000 at S0.500",
            "burn to X2.000 Y0.000 at S0.250",
            "burn to X3.000 Y1.000 at S1.000",
        ]
    );
}

#[test]
fn s4_c12_an_error_at_a_chosen_line_ends_the_job_failed_with_that_line() {
    let mut r = rig(0.5);
    r.submit(JOB, Dialect::Rs274ngc, None);
    let before = r.board.lines.len();
    r.board.script_error_at_line(before + 6);
    r.start();
    r.until("failed", Rig::finished);
    let Message::Status { state, detail, .. } = r.hub.status() else {
        panic!()
    };
    assert_eq!(
        state,
        State::Done {
            result: JobResult::Failed
        }
    );
    let detail = detail.unwrap_or_default();
    assert!(detail.contains("line 6"), "{detail}");
    assert_ne!(
        state,
        State::Done {
            result: JobResult::Completed
        }
    );
}

#[test]
fn s4_c12_stop_of_a_burning_job_writes_m5_before_anything_else_and_continue_is_refused() {
    let mut r = rig(0.02);
    r.submit(JOB, Dialect::Rs274ngc, None);
    r.start();
    r.until("running", |r| r.hub.state() == State::Running);
    r.until("two lines in", |r| r.board.lines.len() >= 5);
    r.msg(Message::Pause);
    r.until("paused", |r| r.hub.state() == State::Paused);
    let before = r.board.lines.len();
    r.msg(Message::Stop);
    r.until("stopped", |r| {
        r.hub.state()
            == (State::Done {
                result: JobResult::Stopped,
            })
    });
    let after: Vec<&String> = r.board.lines[before..]
        .iter()
        .filter(|l| !l.is_empty())
        .collect();
    assert_eq!(
        after.first().map(|s| s.as_str()),
        Some("M5"),
        "after Stop: {after:?}"
    );
    // Continue job on a laser job (Proposal in the spec): NotForController.
    let a = r.msg(Message::ContinueJob {
        job_id: Uuid::from_u128(0x88),
        line: 5,
        workpiece: None,
        references: Vec::new(),
        tool: None,
    });
    assert_eq!(
        a,
        vec![Message::Error {
            code: ErrorCode::NotForController,
            message: "Not for laser jobs yet".to_owned()
        }]
    );
    let _ = r.link.len();
}
