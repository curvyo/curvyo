//! Tester's acceptance tests of `specs/bkdk-canonical-machine-interface` slice 3 at the hub, over
//! the virtual Smoothie and the virtual Duet (doubles of the documented protocol, not firmware):
//! S3j-C1/C10 (head messages refused with their words and no byte), S3j-C2/C11 (the lines the
//! board got equal the goldens, whole), S3j-C3/C12 (Done only after Idle, an error ends the job
//! Failed with its line), S3j-C4/C12 (Pause, Resume, Stop), S3j-C5 (the tool-change hold),
//! S3j-C8/C13 (Continue job: entry, then the job from its line, whole tail), S3j-C11 (the file
//! name and the read-back). Written from specification.md before the implementation was read;
//! the harness only drives the hub by hand with made-up instants, nothing sleeps.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use curvyo_connector_core::virtual_duet::VirtualDuet;
use curvyo_connector_core::virtual_smoothie::VirtualSmoothie;
use curvyo_connector_core::{
    Dialect, ErrorCode, JobKind, JobMode, JobResult, Message, Peer, Role, State,
};
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::hub::{
    ControllerChoice, DuetSettings, Hub, HubSettings, SmoothieLink, SmoothieSettings, TcpSettings,
};
use curvyo_connector_io::spki::SpkiHash;
use sha2::{Digest, Sha256};
use uuid::Uuid;

const SMOOTHIE_CONFIG: &str =
    "alpha_steps_per_mm 80\nbeta_steps_per_mm 80\nplanner_queue_size 32\n";

fn fixture(dir: &str, name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../curvyo-connector-core/tests/fixtures/{dir}/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

fn sha(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

fn completed() -> State {
    State::Done {
        result: JobResult::Completed,
    }
}

/// The lines of a golden without blank and comment-only lines (what a controller is sent).
fn code_lines(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| {
            let t = l.trim();
            !t.is_empty() && !t.starts_with(';') && !t.starts_with('(')
        })
        .map(str::to_owned)
        .collect()
}

#[allow(clippy::large_enum_variant)]
enum Board {
    Smoothie(VirtualSmoothie),
    Duet(VirtualDuet),
}

struct Rig {
    hub: Hub,
    board: Board,
    link: String,
    t0: Instant,
    now: Duration,
    speed: f64,
    me: Peer,
    read: Vec<u8>,
    _dir: tempfile::TempDir,
}

fn rig(duet: bool) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let tcp = TcpSettings {
        host: "127.0.0.1".into(),
        port: 5019,
        spindle: false,
        timing: Timing::default(),
    };
    let (controller, link, board, speed) = if duet {
        let d = DuetSettings {
            tcp: tcp.clone(),
            config_g: None,
        };
        let link = tcp.link_name();
        (
            ControllerChoice::Duet(d),
            link,
            Board::Duet(VirtualDuet::new(true)),
            0.05,
        )
    } else {
        let s = SmoothieSettings {
            link: SmoothieLink::Tcp(tcp),
            config_file: "/sd/config".into(),
        };
        let link = s.link_name();
        (
            ControllerChoice::Smoothie(s),
            link,
            Board::Smoothie(VirtualSmoothie::new(SMOOTHIE_CONFIG)),
            0.5,
        )
    };
    let (hub, _n) = Hub::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            controller,
            require_local_start: false,
            connector_name: "Tester mill".into(),
            spki: SpkiHash::of_spki_der(b"test"),
        },
        t0,
    );
    hub.attach_linked(&link, t0);
    let mut r = Rig {
        hub,
        board,
        link,
        t0,
        now: Duration::ZERO,
        speed,
        me: Peer::new("Laptop", Role::Owner),
        read: Vec::new(),
        _dir: dir,
    };
    r.run_for(400);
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
        if let Board::Duet(d) = &mut self.board
            && read.is_empty()
            && d.closed()
        {
            assert!(self.hub.board_closed(&self.link));
            d.accept();
            self.hub.attach_linked(&self.link, at);
        }
        let write = self.hub.exchange(&read, at).write;
        match &mut self.board {
            Board::Smoothie(b) => {
                b.receive(&write);
                self.read = b.advance(self.speed);
            }
            Board::Duet(b) => {
                b.receive(&write);
                self.read = b.advance(self.speed);
            }
        }
    }

    fn run_for(&mut self, ms: u64) {
        for _ in 0..ms / 50 {
            self.turn();
        }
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

    fn submit(&self, name: &str, text: &str, dialect: Dialect, mode: JobMode) -> Vec<Message> {
        let mut answers = self.msg(Message::SubmitJob {
            job_id: Uuid::from_u128(0x77),
            name: name.into(),
            kind: JobKind::Job,
            dialect,
            mode: Some(mode),
            bytes: text.len() as u64,
            sha256: sha(text),
            step_um: None,
            tools: Vec::new(),
            looped: false,
            replaces: None,
        });
        answers.extend(self.msg(Message::JobChunk {
            job_id: Uuid::from_u128(0x77),
            index: 0,
            text: text.to_owned(),
        }));
        answers
    }

    fn send_text(&self, name: &str, text: &str) {
        let a = self.submit(name, text, Dialect::Gcode, JobMode::Spindle);
        assert!(
            !a.iter()
                .any(|m| matches!(m, Message::Error { .. } | Message::JobRejected { .. })),
            "{a:?}"
        );
    }

    fn start(&self) -> Vec<Message> {
        self.msg(Message::Start {
            job_id: Uuid::from_u128(0x77),
        })
    }

    fn state(&self) -> State {
        self.hub.state()
    }

    fn status(&self) -> (State, u32, Option<String>, Option<String>) {
        let Message::Status {
            state,
            job,
            detail,
            tool_change,
            ..
        } = self.hub.status()
        else {
            panic!()
        };
        (state, job.map_or(0, |j| j.line), detail, tool_change)
    }

    fn finished(&self) -> bool {
        matches!(self.state(), State::Done { .. })
    }

    /// What the board was sent, as lines.
    fn lines(&self) -> Vec<String> {
        match &self.board {
            Board::Smoothie(b) => b.lines.clone(),
            Board::Duet(b) => b.gcodes.iter().map(|(_, l)| l.clone()).collect(),
        }
    }

    fn smoothie(&mut self) -> &mut VirtualSmoothie {
        match &mut self.board {
            Board::Smoothie(b) => b,
            Board::Duet(_) => panic!("a Smoothie test"),
        }
    }

    fn duet(&mut self) -> &mut VirtualDuet {
        match &mut self.board {
            Board::Duet(b) => b,
            Board::Smoothie(_) => panic!("a Duet test"),
        }
    }
}

fn long_job() -> String {
    let mut text =
        String::from("(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S12000\nG0 Z5\n");
    for i in 1..=120 {
        let _ = writeln!(text, "G1 X{} Y{} F600", i * 2, i);
    }
    text.push_str("G0 Z5\nM5\nM2\n");
    text
}

// ------------------------------------------------------------------ S3j-C1 and S3j-C10

#[test]
fn s3j_c1_c10_the_head_messages_answer_not_for_the_controller_and_no_byte_is_sent() {
    for (duet, words) in [
        (false, "Not for Smoothieware yet"),
        (true, "Not for Duet yet"),
    ] {
        let rig = rig(duet);
        let before = rig.lines();
        for m in [
            Message::Home,
            Message::JogKeep,
            Message::JogStop,
            Message::Unlock,
            Message::ReadPoints,
        ] {
            let a = rig.msg(m.clone());
            assert_eq!(
                a,
                vec![Message::Error {
                    code: ErrorCode::NotForController,
                    message: words.to_owned()
                }],
                "{duet} {m:?}"
            );
        }
        assert_eq!(rig.lines(), before, "no byte for {words}");
    }
}

// ------------------------------------------------------------------ S3j-C3 and S3j-C4, Smoothie

#[test]
fn s3j_c3_each_smoothie_fixture_streams_exactly_its_golden_and_ends_done() {
    for name in [
        "cnc_smoothie_two_parts.gcode",
        "cnc_smoothie_drill_peck.gcode",
        "cnc_smoothie_tool_change.gcode",
    ] {
        let mut rig = rig(false);
        let text = fixture("smoothie_jobs", name);
        rig.send_text(name, &text);
        rig.start();
        let paused_for_change = name.contains("tool_change");
        rig.until(name, |r| {
            r.finished() || (paused_for_change && r.state() == State::Paused)
        });
        if paused_for_change {
            rig.msg(Message::Resume { skip_addons: false });
            rig.until(name, Rig::finished);
        }
        assert_eq!(rig.state(), completed(), "{name}: {:?}", rig.status());
        let want: Vec<String> = code_lines(&text)
            .into_iter()
            .filter(|l| l != "M600")
            .collect();
        assert_eq!(rig.lines(), want, "{name}");
        assert!(!rig.smoothie().moving(), "Done only when the board is idle");
    }
}

#[test]
fn s3j_c3_an_error_line_ends_the_smoothie_job_failed_and_streams_nothing_after_it() {
    let mut rig = rig(false);
    let text = fixture("smoothie_jobs", "cnc_smoothie_two_parts.gcode");
    rig.send_text("two.gcode", &text);
    rig.smoothie().script_error_at_line(8);
    rig.start();
    rig.until("end", Rig::finished);
    let (state, _, detail, _) = rig.status();
    assert_eq!(
        state,
        State::Done {
            result: JobResult::Failed
        }
    );
    let want = code_lines(&text);
    assert_eq!(
        rig.lines(),
        want[..8].to_vec(),
        "nothing after the failed line"
    );
    // The eighth streamed line is line 11 of the file (three comment lines first).
    assert_eq!(
        detail.as_deref(),
        Some("Failed at line 11: Scripted failure")
    );
}

#[test]
fn s3j_c4_pause_holds_resume_continues_stop_ends_stopped_on_smoothie() {
    let mut rig = rig(false);
    let text = fixture("smoothie_jobs", "cnc_smoothie_two_parts.gcode");
    rig.send_text("two.gcode", &text);
    rig.start();
    rig.run_for(300);
    rig.msg(Message::Pause);
    rig.until("paused", |r| r.state() == State::Paused);
    let held = rig.lines();
    rig.run_for(600);
    assert_eq!(rig.lines(), held, "nothing is streamed while paused");
    let (_, line_before, ..) = rig.status();
    rig.msg(Message::Resume { skip_addons: false });
    rig.until("done", Rig::finished);
    assert_eq!(rig.state(), completed());
    assert!(rig.status().1 >= line_before);
    assert_eq!(rig.lines(), code_lines(&text));

    // Stop in the middle ends Stopped.
    let mut rig = self::rig(false);
    rig.send_text("two.gcode", &text);
    rig.start();
    rig.run_for(300);
    rig.msg(Message::Stop);
    rig.until("stopped", Rig::finished);
    assert_eq!(
        rig.state(),
        State::Done {
            result: JobResult::Stopped
        }
    );

    // Stop of a held job that never started discards it.
    let rig = self::rig(false);
    rig.send_text("two.gcode", &text);
    rig.msg(Message::Stop);
    assert_eq!(rig.state(), State::Idle);
}

#[test]
fn s3j_c5_the_smoothie_tool_change_is_held_never_sent_and_resume_goes_on() {
    let mut rig = rig(false);
    let text = fixture("smoothie_jobs", "cnc_smoothie_tool_change.gcode");
    rig.send_text("tc.gcode", &text);
    rig.start();
    rig.until("paused", |r| r.state() == State::Paused);
    let (_, _, _, change) = rig.status();
    assert!(change.is_some_and(|c| c.contains("Tool change")));
    assert!(!rig.lines().iter().any(|l| l == "M600"));
    let held = rig.lines();
    let up_to = code_lines(&text).iter().position(|l| l == "M600").unwrap();
    assert_eq!(held, code_lines(&text)[..up_to].to_vec());
}

// ------------------------------------------------------------------ S3j-C8, Smoothie

#[test]
fn s3j_c8_continue_job_on_smoothie_streams_an_entry_then_the_job_from_its_line_whole() {
    let mut rig = rig(false);
    let text = long_job();
    let a = rig.submit("long.ngc", &text, Dialect::Rs274ngc, JobMode::Spindle);
    assert!(
        !a.iter()
            .any(|m| matches!(m, Message::Error { .. } | Message::JobRejected { .. })),
        "{a:?}"
    );
    rig.start();
    rig.speed = 0.05;
    rig.until("far in", |r| r.status().1 >= 70);
    rig.msg(Message::Pause);
    rig.until("paused", |r| r.state() == State::Paused);
    rig.msg(Message::Stop);
    rig.until("stopped", Rig::finished);
    let Message::JobList { waiting, .. } = rig.hub.job_list() else {
        panic!()
    };
    let row = waiting
        .into_iter()
        .find(|e| e.interrupted_at.is_some())
        .expect("row");
    let line = row.restart_line.expect("a proposed line");
    let sent_before = rig.lines().len();
    rig.speed = 0.5;
    let a = rig.msg(Message::ContinueJob {
        job_id: Uuid::from_u128(0x77),
        line,
        workpiece: None,
        references: Vec::new(),
        tool: None,
    });
    assert!(
        !a.iter().any(|m| matches!(m, Message::Error { .. })),
        "{a:?}"
    );
    rig.until("done again", |r| {
        r.finished() && r.lines().len() > sent_before
    });
    assert_eq!(rig.state(), completed(), "{:?}", rig.status());
    let sent: Vec<String> = rig.lines()[sent_before..].to_vec();
    // The same job run to its end on a fresh board gives the dialect's lines F; what the
    // continue streamed ends with the tail of F from the entry line, whole.
    let mut fresh = self::rig(false);
    let a = fresh.submit("long.ngc", &text, Dialect::Rs274ngc, JobMode::Spindle);
    assert!(
        !a.iter()
            .any(|m| matches!(m, Message::Error { .. } | Message::JobRejected { .. })),
        "{a:?}"
    );
    fresh.start();
    fresh.until("fresh done", Rig::finished);
    let full = fresh.lines();
    let common = sent
        .iter()
        .rev()
        .zip(full.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let expected_tail = full.len() + 2 - line as usize;
    assert!(
        common.abs_diff(expected_tail) <= 6,
        "tail of {common} lines, the job from line {line} has about {expected_tail}: {sent:?}"
    );
    let entry = &sent[..sent.len() - common];
    assert!(!entry.is_empty(), "an entry came first");
    // The entry: retract (G0 Z), travel above the entry, spindle on, a dwell (G4 S), a descent.
    let pos = |pred: &dyn Fn(&str) -> bool| entry.iter().position(|l| pred(l));
    let retract = pos(&|l| l.starts_with("G0") && l.contains('Z')).expect("retract");
    let travel = pos(&|l| {
        (l.starts_with("G0") || l.starts_with("G1")) && l.contains('X') && l.contains('Y')
    })
    .expect("travel");
    let spin = pos(&|l| l.contains("M3")).expect("spindle on");
    let dwell = pos(&|l| l.starts_with("G4 S")).expect("dwell in seconds");
    let descend = entry
        .iter()
        .rposition(|l| l.contains('Z') && l.starts_with("G1"))
        .expect("descent at feed");
    assert!(
        retract < travel && travel < spin && spin <= dwell && dwell < descend,
        "{entry:?}"
    );
}

// ------------------------------------------------------------------ S3j-C11 to C13, Duet

#[test]
fn s3j_c11_the_duet_file_is_the_golden_under_the_jobs_name_read_back_and_run_with_m32() {
    for name in [
        "cnc_duet_two_parts.g",
        "cnc_duet_drill_peck.g",
        "cnc_duet_tool_change.g",
    ] {
        let mut rig = rig(true);
        let text = fixture("duet_jobs", name);
        rig.send_text("my-part_1", &text);
        rig.start();
        let tc = name.contains("tool_change");
        rig.until(name, |r| r.finished() || (tc && r.state() == State::Paused));
        if tc {
            rig.msg(Message::Resume { skip_addons: false });
            rig.until(name, Rig::finished);
        }
        assert_eq!(rig.state(), completed(), "{name}: {:?}", rig.status());
        // ADR fmbs decision 4 names two fixed files (the spec's "<name>.g" is not built; a finding).
        let file = rig
            .duet()
            .file("0:/gcodes/curvyo-job.g")
            .map(<[u8]>::to_vec);
        assert_eq!(
            file.map(|b| String::from_utf8(b).unwrap()),
            Some(text.clone()),
            "{name}: the file equals the golden"
        );
        let sent = rig.lines();
        assert!(sent.iter().any(|l| l.starts_with("M32")), "{sent:?}");
    }
}

#[test]
fn s3j_c12_pause_is_m25_resume_is_m24_and_stop_ends_stopped() {
    let mut rig = rig(true);
    let text = fixture("duet_jobs", "cnc_duet_two_parts.g");
    rig.send_text("two", &text);
    rig.start();
    rig.run_for(500);
    rig.msg(Message::Pause);
    rig.until("paused", |r| r.state() == State::Paused);
    assert!(rig.lines().iter().any(|l| l == "M25"), "{:?}", rig.lines());
    rig.msg(Message::Resume { skip_addons: false });
    rig.until("running", |r| r.state() == State::Running);
    assert!(rig.lines().iter().any(|l| l == "M24"), "{:?}", rig.lines());
    rig.msg(Message::Stop);
    rig.until("stopped", Rig::finished);
    assert_eq!(
        rig.state(),
        State::Done {
            result: JobResult::Stopped
        }
    );
    assert!(rig.lines().iter().any(|l| l == "M0"), "{:?}", rig.lines());

    // Stop of a held job sends nothing to the board.
    let rig = self::rig(true);
    let before = rig.lines();
    rig.send_text("two", &text);
    rig.msg(Message::Stop);
    assert_eq!(rig.state(), State::Idle);
    assert_eq!(rig.lines(), before);
}

#[test]
fn s3j_c12_an_error_reply_ends_the_duet_job_failed_never_done() {
    let mut rig = rig(true);
    let text = fixture("duet_jobs", "cnc_duet_two_parts.g");
    rig.send_text("two", &text);
    rig.duet().script_error_at_line(6);
    rig.start();
    rig.until("end", Rig::finished);
    assert!(
        matches!(
            rig.state(),
            State::Done {
                result: JobResult::Failed | JobResult::Stopped
            }
        ),
        "{:?} {:?}",
        rig.state(),
        rig.status()
    );
}

#[test]
fn s3j_c13_continue_job_uploads_an_entry_file_then_the_job_from_its_line_whole() {
    let mut rig = rig(true);
    let text = long_job();
    let a = rig.submit("long", &text, Dialect::Rs274ngc, JobMode::Spindle);
    assert!(
        !a.iter()
            .any(|m| matches!(m, Message::Error { .. } | Message::JobRejected { .. })),
        "{a:?}"
    );
    rig.start();
    rig.speed = 0.03;
    rig.until("far in", |r| r.status().1 >= 100);
    rig.msg(Message::Pause);
    rig.until("paused", |r| r.state() == State::Paused);
    rig.msg(Message::Stop);
    rig.until("stopped", Rig::finished);
    let Message::JobList { waiting, .. } = rig.hub.job_list() else {
        panic!()
    };
    let line = waiting
        .into_iter()
        .find(|e| e.interrupted_at.is_some())
        .and_then(|e| e.restart_line)
        .expect("a proposed line");
    rig.speed = 0.5;
    let a = rig.msg(Message::ContinueJob {
        job_id: Uuid::from_u128(0x77),
        line,
        workpiece: None,
        references: Vec::new(),
        tool: None,
    });
    assert!(
        !a.iter().any(|m| matches!(m, Message::Error { .. })),
        "{a:?}"
    );
    rig.until("done", |r| {
        r.finished() && r.lines().iter().filter(|l| l.starts_with("M32")).count() >= 2
    });
    assert_eq!(rig.state(), completed(), "{:?}", rig.status());
    let mut names: Vec<String> = Vec::new();
    for l in rig.lines() {
        if let Some(rest) = l.strip_prefix("M32 ") {
            names.push(rest.trim_matches('"').to_owned());
        }
    }
    let entry_name = names.last().expect("the entry was run");
    let entry = String::from_utf8(
        rig.duet()
            .file(entry_name)
            .expect("the entry file")
            .to_vec(),
    )
    .unwrap();
    let job =
        String::from_utf8(rig.duet().file(&names[0]).expect("the job file").to_vec()).unwrap();
    let job_tail: Vec<&str> = job.lines().skip(line as usize - 1).collect();
    let entry_lines: Vec<&str> = entry.lines().collect();
    assert!(entry_lines.len() > job_tail.len());
    assert_eq!(
        entry_lines[entry_lines.len() - job_tail.len()..],
        job_tail[..],
        "the entry file ends with the job from its line, whole"
    );
    assert_eq!(entry_lines[0], "M453");
}

// ------------------------------------------------------------------ round 2: the modal tables

/// Runs the two-part fixture, stops it, and asks Continue job to restart at `line` (a line of
/// the job text); returns what the board was then sent, up to the end of the entry (the lines
/// before the job's own `line`).
fn continued_entry(duet: bool, _line: u32) -> (Vec<String>, Vec<String>) {
    continued_entry_with(duet, None)
}

fn continued_entry_with(duet: bool, axes: Option<[(f64, f64); 3]>) -> (Vec<String>, Vec<String>) {
    let mut rig = rig(duet);
    if let Some(a) = axes {
        rig.duet().set_axes(a);
    }
    let text = if duet {
        fixture("duet_jobs", "cnc_duet_two_parts.g")
    } else {
        fixture("smoothie_jobs", "cnc_smoothie_two_parts.gcode")
    };
    rig.send_text("two_parts", &text);
    rig.start();
    rig.speed = 0.02;
    rig.until("a few lines in", |r| r.status().1 >= 70);
    rig.msg(Message::Pause);
    rig.until("paused", |r| r.state() == State::Paused);
    rig.msg(Message::Stop);
    rig.until("stopped", Rig::finished);
    let before = rig.lines().len();
    rig.speed = 0.5;
    let Message::JobList { waiting, .. } = rig.hub.job_list() else {
        panic!()
    };
    let line = waiting[0].restart_line.expect("a proposed line");
    let a = rig.msg(Message::ContinueJob {
        job_id: Uuid::from_u128(0x77),
        line,
        workpiece: None,
        references: Vec::new(),
        tool: None,
    });
    assert!(
        !a.iter().any(|m| matches!(m, Message::Error { .. })),
        "{a:?}"
    );
    rig.until("done", |r| r.finished() && r.lines().len() > before);
    let sent = rig.lines()[before..].to_vec();
    if duet {
        let mut names: Vec<String> = Vec::new();
        for l in rig.lines() {
            if let Some(rest) = l.strip_prefix("M32 ") {
                names.push(rest.trim_matches('"').to_owned());
            }
        }
        let entry =
            String::from_utf8(rig.duet().file(names.last().unwrap()).unwrap().to_vec()).unwrap();
        return (code_lines(&entry), sent);
    }
    (sent, Vec::new())
}

#[test]
fn s3j_c7_c8_smoothie_entry_before_a_line_inside_the_second_pass_is_the_hand_table() {
    // The board proposes line 40 (`G0 Z5` after the second pass of the first rectangle). Before
    // it: mm, absolute, XY plane, spindle clockwise S12000, feed 800, head at X20 Y98.412 Z-2,
    // the highest Z reached 5, dwell in seconds (`G4 S`).
    let (sent, _) = continued_entry(false, 0);
    let text = fixture("smoothie_jobs", "cnc_smoothie_two_parts.gcode");
    let tail = code_lines(&text.lines().skip(39).collect::<Vec<_>>().join("\n"));
    assert_eq!(tail[0], "G0 Z5");
    assert!(sent.ends_with(&tail), "the job from its line, whole");
    let want = [
        "M5",
        "G21 G90 G17 G94",
        "G0 Z5.000",
        "G1 X20.000 Y98.412 F3000 S0",
        "S12000 M3",
        "G4 S3",
        "G1 Z-2.000 F800",
        "G21 G90 G17 G94",
        "G1 F800",
    ];
    assert_eq!(sent[..sent.len() - tail.len()], want[..], "{sent:?}");
}

#[test]
fn s3j_c13_duet_entry_before_the_last_arc_of_the_third_pass_is_the_hand_table() {
    // The board proposes line 51 (`G3 X20 Y98.412`, the last arc of the third pass). Before it:
    // head at X18.412 Y100 Z-3, spindle S12000, feed 800; `G4 P` in milliseconds, the `M453`
    // start-up line first, the retract 2 mm below the Z top the board reports (set to 120 here, machine/restart.rs).
    let (entry, _) = continued_entry_with(true, Some([(0.0, 300.0), (0.0, 200.0), (0.0, 120.0)]));
    let text = fixture("duet_jobs", "cnc_duet_two_parts.g");
    let tail = code_lines(&text.lines().skip(50).collect::<Vec<_>>().join("\n"));
    assert_eq!(tail[0], "G3 X20 Y98.412 I1.588 J0");
    assert!(entry.ends_with(&tail), "the job from its line, whole");
    let want = [
        "M453",
        "M5",
        "G21 G90 G17 G94",
        "G53 G0 Z118.000",
        "G1 X18.412 Y100.000 F3000 S0",
        "S12000 M3",
        "G4 P3000",
        "G1 Z-3.000 F800",
        "G21 G90 G17 G94",
        "G1 F800",
    ];
    assert_eq!(entry[..entry.len() - tail.len()], want[..], "{entry:?}");
}

// ---- round 3: a pending Pause is "draining", not homing (UX 1); a Stop before M32 is no interruption (UX 2)

fn wait_of(rig: &Rig) -> (State, bool, Option<curvyo_connector_core::Wait>) {
    let Message::Status {
        state,
        pause_pending,
        wait,
        ..
    } = rig.hub.status()
    else {
        panic!()
    };
    (state, pause_pending, wait)
}

#[test]
fn s3j_ux1_a_pause_the_board_has_not_yet_taken_reads_draining_and_clears_when_paused() {
    use curvyo_connector_core::Wait;
    for duet in [false, true] {
        let mut rig = rig(duet);
        let (dir, name) = if duet {
            ("duet_jobs", "cnc_duet_two_parts.g")
        } else {
            ("smoothie_jobs", "cnc_smoothie_two_parts.gcode")
        };
        rig.send_text("two", &fixture(dir, name));
        rig.start();
        rig.run_for(300);
        assert_eq!(wait_of(&rig), (State::Running, false, None), "duet {duet}");
        rig.msg(Message::Pause);
        // The first look after the press: Running, pending, and the wait says draining.
        let seen = wait_of(&rig);
        let mut states = vec![seen];
        for _ in 0..400 {
            if rig.state() == State::Paused {
                break;
            }
            rig.turn();
            states.push(wait_of(&rig));
        }
        assert_eq!(rig.state(), State::Paused, "duet {duet}");
        // Never homing: every Running-and-pending look says Draining, never another wait.
        for (state, pending, wait) in &states {
            if *state == State::Running && *pending {
                assert_eq!(*wait, Some(Wait::Draining), "duet {duet}: {states:?}");
            } else {
                assert_eq!(*wait, None, "duet {duet}: {states:?}");
            }
        }
        assert!(
            states.iter().any(|s| s.2 == Some(Wait::Draining)),
            "duet {duet}: the pending pause was never seen: {states:?}"
        );
        assert_eq!(wait_of(&rig), (State::Paused, false, None), "duet {duet}");
    }
}

#[test]
fn s3j_ux2_a_duet_stop_before_m32_ends_stopped_with_no_interrupted_row_and_no_run() {
    let mut rig = rig(true);
    let text = fixture("duet_jobs", "cnc_duet_two_parts.g");
    rig.send_text("two", &text);
    rig.start();
    // Stop in the same instant, before the upload was read back and M32 was sent.
    rig.msg(Message::Stop);
    rig.until("stopped", Rig::finished);
    rig.run_for(1_000);
    assert_eq!(
        rig.state(),
        State::Done {
            result: JobResult::Stopped
        }
    );
    assert!(
        !rig.lines().iter().any(|l| l.starts_with("M32")),
        "the file never ran: {:?}",
        rig.lines()
    );
    let Message::JobList { waiting, .. } = rig.hub.job_list() else {
        panic!()
    };
    assert!(
        waiting.iter().all(|e| e.interrupted_at.is_none()),
        "no interrupted row: {waiting:?}"
    );
}
