//! `specs/bkdk-canonical-machine-interface` slice 3, Smoothieware jobs at the hub (S3j-C1 to C6,
//! C8, C9): the hub is driven by hand with made-up instants over the virtual Smoothie (a double
//! of the documented protocol, not firmware; `curvyo-connector-core/src/virtual_smoothie`).
//! Nothing sleeps.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use curvyo_connector_core::canonical::{Family, dialect_keys};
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

const CONFIG: &str = "alpha_steps_per_mm 80\nbeta_steps_per_mm 80\nplanner_queue_size 32\n";

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/../curvyo-connector-core/tests/fixtures/smoothie_jobs/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(path).unwrap()
}

/// The lines a job streams: the golden less blank and comment-only lines and the held `M600`.
fn streamed(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| {
            let t = curvyo_connector_core::gcode_line::strip(l);
            !t.is_empty() && !t.eq_ignore_ascii_case("M600")
        })
        .map(str::to_owned)
        .collect()
}

struct Rig {
    hub: Hub,
    board: VirtualSmoothie,
    t0: Instant,
    now: Duration,
    /// Virtual seconds the board lives per turn of 50 ms.
    speed: f64,
    me: Peer,
    read: Vec<u8>,
    dir: tempfile::TempDir,
}

fn settings() -> SmoothieSettings {
    SmoothieSettings {
        link: SmoothieLink::Tcp(TcpSettings {
            host: "127.0.0.1".into(),
            port: 5009,
            spindle: false,
            timing: Timing::default(),
        }),
        config_file: "/sd/config".into(),
    }
}

fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let smoothie = settings();
    let (hub, _n) = Hub::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            controller: ControllerChoice::Smoothie(smoothie.clone()),
            require_local_start: false,
            connector_name: "Test mill".into(),
            spki: SpkiHash::of_spki_der(b"test"),
        },
        t0,
    );
    hub.attach_linked(&smoothie.link_name(), t0);
    let mut rig = Rig {
        hub,
        board: VirtualSmoothie::new(CONFIG),
        t0,
        now: Duration::ZERO,
        speed: 0.5,
        me: Peer::new("Laptop", Role::Owner),
        read: Vec::new(),
        dir,
    };
    rig.run_for(200);
    rig
}

fn sha(text: &str) -> String {
    use std::fmt::Write as _;
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

fn id() -> Uuid {
    Uuid::from_u128(0x53)
}

impl Rig {
    fn run_for(&mut self, ms: u64) {
        for _ in 0..ms / 50 {
            self.turn();
        }
    }

    fn turn(&mut self) {
        self.now += Duration::from_millis(50);
        let read = std::mem::take(&mut self.read);
        let write = self.hub.exchange(&read, self.at()).write;
        self.board.receive(&write);
        self.read = self.board.advance(self.speed);
    }

    fn until(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
        for _ in 0..6_000 {
            if done(self) {
                return;
            }
            self.turn();
        }
        panic!("{what}: not reached, state {:?}", self.hub.state());
    }

    fn at(&self) -> Instant {
        self.t0 + self.now
    }

    fn msg(&self, m: Message) -> Vec<Message> {
        self.hub.handle_message(m, &self.me, self.at())
    }

    fn submit(&self, text: &str, dialect: Dialect, mode: JobMode) -> Vec<Message> {
        let mut answers = self.msg(Message::SubmitJob {
            job_id: id(),
            name: "mill.gcode".into(),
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
            job_id: id(),
            index: 0,
            text: text.to_owned(),
        }));
        answers
    }

    fn send(&self, text: &str) {
        let a = self.submit(text, Dialect::Gcode, JobMode::Spindle);
        assert!(
            !a.iter().any(|m| matches!(m, Message::Error { .. })),
            "{a:?}"
        );
    }

    fn start(&self) -> Vec<Message> {
        self.msg(Message::Start { job_id: id() })
    }

    fn state(&self) -> State {
        self.hub.state()
    }

    fn status(&self) -> (State, u32, Option<String>, Option<String>, Option<String>) {
        let Message::Status {
            state,
            job,
            detail,
            alarm,
            tool_change,
            ..
        } = self.hub.status()
        else {
            panic!()
        };
        (state, job.map_or(0, |j| j.line), detail, alarm, tool_change)
    }

    fn sent_lines(&self) -> Vec<String> {
        self.board.lines.clone()
    }
}

fn completed() -> State {
    State::Done {
        result: JobResult::Completed,
    }
}

/// The end points of every `G0` and `G1` line of an absolute-mode job, in order (the page's straight moves; after an arc X and Y are unknown).
fn page_waypoints(text: &str) -> Vec<[f64; 3]> {
    let mut here = [0.0_f64; 3];
    let mut points = Vec::new();
    for line in text.lines() {
        let mut words = line
            .split(';')
            .next()
            .unwrap_or_default()
            .split_whitespace();
        let Some(first) = words.next() else { continue };
        let is_line = matches!(first, "G0" | "G1");
        let mut moved = false;
        for w in std::iter::once(first).chain(words) {
            let (axis, value) = w.split_at(1);
            if let (Some(i), Ok(v)) = (
                ["X", "Y", "Z"].iter().position(|a| *a == axis),
                value.parse::<f64>(),
            ) {
                here[i] = v;
                moved = true;
            }
        }
        if is_line && moved {
            // A move that does not move is not run by the board.
            if points
                .last()
                .is_none_or(|p: &[f64; 3]| (0..3).any(|i| p[i].to_bits() != here[i].to_bits()))
            {
                points.push(here);
            }
        } else if matches!(first, "G2" | "G3") {
            // Where an arc really ends is the board's rounding: unknown (matches anything).
            here[0] = f64::NAN;
            here[1] = f64::NAN;
        }
    }
    points
}

/// The index of the first of `wanted` that does not appear in `ran` in order, if any (the double also ran the segments of arcs).
fn first_missing(wanted: &[[f64; 3]], ran: &[[f64; 3]]) -> Option<usize> {
    let mut it = ran.iter();
    wanted
        .iter()
        .position(|w| !it.any(|r| (0..3).all(|i| w[i].is_nan() || (r[i] - w[i]).abs() < 0.01)))
}

#[test]
fn s3j_c1_the_controller_says_what_it_is_and_what_it_takes() {
    let rig = rig();
    let info = rig.hub.summary().controller.clone().unwrap();
    assert_eq!(info.name, "Smoothieware");
    assert_eq!(info.dialect_keys, Some(dialect_keys(Family::Smoothie)));
    assert_eq!(rig.state(), State::Idle);
}

#[test]
fn s3j_c3_every_fixture_streams_its_golden_lines_in_order_and_ends_done_on_idle() {
    for name in [
        "cnc_smoothie_two_parts.gcode",
        "cnc_smoothie_drill_peck.gcode",
    ] {
        let mut rig = rig();
        let text = fixture(name);
        rig.send(&text);
        assert_eq!(rig.start(), Vec::<Message>::new());
        rig.until(name, |r| matches!(r.state(), State::Done { .. }));
        assert_eq!(rig.state(), completed(), "{name}: {:?}", rig.status());
        assert_eq!(rig.sent_lines(), streamed(&text), "{name}");
        // Done only once the board was idle: nothing runs any more.
        assert!(!rig.board.moving(), "{name}");
        let (_, line, ..) = rig.status();
        assert_eq!(line as usize, text.lines().count(), "{name}");
    }
}

#[test]
fn s3j_c3_the_program_lines_fixture_streams_its_golden_up_to_the_line_the_double_cannot_run() {
    // The hand-typed `G91` before an absolute arc is a line the virtual Smoothie (not firmware)
    // answers `error` to; the stream is still the golden's lines in order, and the job ends
    // interrupted at that line, never Done.
    let mut rig = rig();
    let text = fixture("cnc_smoothie_program_lines.gcode");
    rig.send(&text);
    rig.start();
    rig.until("end", |r| matches!(r.state(), State::Done { .. }));
    let sent = rig.sent_lines();
    assert_eq!(sent, streamed(&text)[..sent.len()]);
    let (state, _, detail, ..) = rig.status();
    assert_eq!(
        state,
        State::Done {
            result: JobResult::Failed
        }
    );
    assert!(detail.unwrap().starts_with("Failed at line 11: "));
}

#[test]
fn s3j_c3_a_job_is_not_done_while_the_board_still_runs_what_was_answered_while_the_board_still_runs_what_was_answered()
 {
    let mut rig = rig();
    let text = fixture("cnc_smoothie_two_parts.gcode");
    rig.send(&text);
    rig.start();
    // The board's queue is 32 blocks: every `ok` can be in before the last move ran.
    rig.speed = 0.2;
    rig.until("all lines sent", |r| {
        r.sent_lines().len() == streamed(&text).len() || {
            assert_eq!(r.state(), State::Running, "{:?}", r.status());
            false
        }
    });
    assert_eq!(rig.state(), State::Running, "answered is not done");
    rig.speed = 0.5;
    rig.until("done", |r| matches!(r.state(), State::Done { .. }));
    assert_eq!(rig.state(), completed());
}

#[test]
fn s3j_c3_an_error_line_ends_the_job_interrupted_with_the_board_text_and_the_line() {
    let mut rig = rig();
    let text = fixture("cnc_smoothie_two_parts.gcode");
    rig.send(&text);
    rig.board.script_error_at_line(8);
    rig.start();
    rig.until("end", |r| matches!(r.state(), State::Done { .. }));
    let (state, _, detail, ..) = rig.status();
    assert_eq!(
        state,
        State::Done {
            result: JobResult::Failed
        }
    );
    // The eighth line the board got is the eighth streamed line.
    let job_line = text
        .lines()
        .enumerate()
        .filter(|(_, l)| !curvyo_connector_core::gcode_line::strip(l).is_empty())
        .nth(7)
        .unwrap()
        .0
        + 1;
    assert_eq!(
        detail.unwrap(),
        format!("Failed at line {job_line}: Scripted failure")
    );
    // No line after the failed one was sent.
    assert_eq!(rig.sent_lines().len(), 8);
}

#[test]
fn s3j_c3_a_halt_ends_the_job_at_once_with_an_alarm_and_the_position_lost() {
    let mut rig = rig();
    rig.send(&fixture("cnc_smoothie_two_parts.gcode"));
    rig.start();
    rig.run_for(200);
    rig.board.receive(&[0x18]);
    rig.until("end", |r| r.state() != State::Running);
    let (state, _, detail, alarm, _) = rig.status();
    assert_eq!(state, State::Alarm, "{detail:?}");
    assert_eq!(alarm.as_deref(), Some("Halted"));
    // The job ended interrupted: the row says where.
    let log = std::fs::read_to_string(curvyo_connector_io::machine_dir::path_of(
        rig.dir.path(),
        "jobs.log",
    ))
    .unwrap();
    assert!(log.contains("Smoothieware halted"), "{log}");
    // The board clears when somebody resets it; the connector sees it and the alarm goes.
    rig.board.receive(b"M999\n");
    rig.until("cleared", |r| r.state() != State::Alarm);
}

#[test]
fn s3j_c3_a_start_on_a_halted_board_is_not_started_and_nothing_runs() {
    let mut rig = rig();
    rig.board.receive(&[0x18]);
    rig.send(&fixture("cnc_smoothie_two_parts.gcode"));
    rig.start();
    rig.run_for(500);
    let (state, _, detail, ..) = rig.status();
    assert_eq!(state, State::Ready);
    assert_eq!(
        detail.as_deref(),
        Some("Not started: Smoothieware is halted (!!)")
    );
    assert!(rig.sent_lines().is_empty(), "{:?}", rig.sent_lines());
}

#[test]
fn s3j_c4_pause_shows_paused_at_idle_resume_goes_on_and_the_line_never_goes_back() {
    let mut rig = rig();
    let text = fixture("cnc_smoothie_two_parts.gcode");
    rig.send(&text);
    rig.start();
    rig.run_for(300);
    rig.msg(Message::Pause);
    rig.until("paused", |r| r.state() == State::Paused);
    assert!(!rig.board.moving(), "Paused only once the board is idle");
    let (_, held_at, ..) = rig.status();
    assert!(held_at > 0);
    let sent = rig.sent_lines().len();
    rig.run_for(500);
    assert_eq!(rig.sent_lines().len(), sent, "nothing streams while paused");
    rig.msg(Message::Resume { skip_addons: false });
    rig.until("running", |r| r.state() == State::Running);
    let mut last = held_at;
    rig.until("done", |r| matches!(r.state(), State::Done { .. }));
    let (_, line, ..) = rig.status();
    assert!(line >= last);
    last = line;
    assert_eq!(last as usize, text.lines().count());
    assert_eq!(rig.sent_lines(), streamed(&text));
}

#[test]
fn s3j_c4_stop_of_a_paused_job_sends_m5_and_keeps_the_position() {
    let mut rig = rig();
    rig.send(&fixture("cnc_smoothie_two_parts.gcode"));
    rig.start();
    rig.run_for(300);
    rig.msg(Message::Pause);
    rig.until("paused", |r| r.state() == State::Paused);
    rig.msg(Message::Stop);
    rig.until("stopped", |r| matches!(r.state(), State::Done { .. }));
    assert_eq!(
        rig.state(),
        State::Done {
            result: JobResult::Stopped
        }
    );
    let lines = rig.sent_lines();
    assert_eq!(lines.last().map(String::as_str), Some("M5"));
    assert!(
        lines.iter().all(|l| l != "M999" && l != "M112"),
        "{lines:?}"
    );
    assert!(rig.board.position_known());
    assert!(!rig.board.halted());
}

#[test]
fn s3j_c4_stop_while_the_board_moves_is_ctrl_x_then_m999_and_the_position_is_lost() {
    let mut rig = rig();
    rig.send(&fixture("cnc_smoothie_two_parts.gcode"));
    rig.start();
    rig.speed = 0.02;
    rig.run_for(500);
    assert!(rig.board.moving());
    rig.msg(Message::Stop);
    rig.until("stopped", |r| matches!(r.state(), State::Done { .. }));
    assert_eq!(
        rig.state(),
        State::Done {
            result: JobResult::Stopped
        }
    );
    rig.run_for(1_000);
    let lines = rig.sent_lines();
    assert_eq!(lines.last().map(String::as_str), Some("M999"));
    assert!(!rig.board.halted(), "M999 cleared the halt");
    assert!(!rig.board.position_known(), "the halt lost the position");
}

#[test]
fn s3j_c4_stop_of_a_held_job_that_never_started_sends_abort_not_a_halt() {
    let mut rig = rig();
    rig.send(&fixture("cnc_smoothie_two_parts.gcode"));
    rig.msg(Message::Stop);
    rig.run_for(300);
    assert_eq!(rig.state(), State::Idle);
    assert_eq!(rig.sent_lines(), vec!["abort".to_owned()]);
    assert!(!rig.board.halted());
}

#[test]
fn s3j_c5_a_tool_change_holds_the_stream_at_the_pause_word_and_resume_goes_on() {
    let mut rig = rig();
    let text = fixture("cnc_smoothie_tool_change.gcode");
    rig.send(&text);
    rig.start();
    rig.until("paused", |r| r.state() == State::Paused);
    let at = text.lines().position(|l| l == "M600").unwrap() + 1;
    let (_, line, _, _, change) = rig.status();
    assert_eq!(line as usize, at - 1);
    assert!(
        change.as_deref().is_some_and(|c| c.contains("Tool change")),
        "{change:?}"
    );
    assert!(
        rig.sent_lines().iter().all(|l| l != "M600"),
        "the pause word is never sent"
    );
    let before = rig.sent_lines().len();
    rig.run_for(500);
    assert_eq!(rig.sent_lines().len(), before);
    rig.msg(Message::Resume { skip_addons: false });
    rig.until("done", |r| matches!(r.state(), State::Done { .. }));
    assert_eq!(rig.state(), completed());
    assert_eq!(rig.sent_lines(), streamed(&text));
}

#[test]
fn s3j_c1_the_messages_that_move_the_head_stay_not_for_smoothieware_and_nothing_is_sent() {
    let rig = rig();
    for m in [
        Message::Home,
        Message::JogStop,
        Message::JogKeep,
        Message::Unlock,
        Message::ReadPoints,
        Message::MovePath { legs: Vec::new() },
        Message::FireTest {
            s: 10,
            dwell_ms: 100,
        },
    ] {
        let a = rig.hub.stop_only_answer(&m, rig.at()).unwrap();
        assert!(
            matches!(&a, Message::Error { code: ErrorCode::NotForController, message } if message == "Not for Smoothieware yet"),
            "{m:?}: {a:?}"
        );
    }
    assert_eq!(rig.sent_lines(), Vec::<String>::new());
}

#[test]
fn s3j_c1_a_laser_job_is_taken_since_slice_4_because_smoothieware_has_a_laser_key() {
    // Slice 3 answered `ModeMismatch` (S3j-C2); S4-C11 narrows that to the controllers whose kind
    // takes no laser key (LinuxCNC and the Duet), so this one is taken now.
    let rig = rig();
    let a = rig.submit("G21\nG1 X1 S0.5\nM2\n", Dialect::Gcode, JobMode::Laser);
    assert!(
        a.iter().any(|m| matches!(m, Message::JobAccepted { .. })),
        "{a:?}"
    );
}

#[test]
fn s3j_c3_a_line_that_would_run_as_a_console_word_is_refused_before_any_byte() {
    let mut rig = rig();
    rig.send("G21\nrm /sd/config\nM2\n");
    rig.start();
    rig.run_for(600);
    let (state, _, detail, ..) = rig.status();
    assert_eq!(
        state,
        State::Done {
            result: JobResult::Failed
        }
    );
    assert_eq!(
        detail.as_deref(),
        Some("Failed at line 2: Not a G-code line")
    );
    assert!(rig.sent_lines().is_empty(), "{:?}", rig.sent_lines());
}

#[test]
fn s3j_c6_an_output_block_in_a_canonical_job_is_refused_by_name_and_no_byte_is_sent() {
    let rig = rig();
    let text = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S12000\nG0 Z5\nM64 P1\nG1 X10 F300\nM5\nM2\n";
    let a = rig.submit(text, Dialect::Rs274ngc, JobMode::Spindle);
    assert!(
        a.iter().any(
            |m| matches!(m, Message::JobRejected { .. } | Message::Error { .. })
                && format!("{m:?}").contains("Line 5: Smoothieware takes no outputs yet")
        ),
        "{a:?}"
    );
    assert_eq!(rig.state(), State::Idle);
    assert_eq!(rig.sent_lines(), Vec::<String>::new());
}

#[test]
fn s3j_c3_a_canonical_job_is_streamed_as_the_dialect_text_of_the_kinds_default_key() {
    let mut rig = rig();
    let text = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S12000\nG0 Z5\nG0 X10 Y10\nG1 Z-1 F300\nG1 X20\nM5\nM2\n";
    let a = rig.submit(text, Dialect::Rs274ngc, JobMode::Spindle);
    assert!(
        !a.iter().any(|m| matches!(m, Message::Error { .. })),
        "{a:?}"
    );
    rig.start();
    rig.until("done", |r| matches!(r.state(), State::Done { .. }));
    assert_eq!(rig.state(), completed(), "{:?}", rig.status());
    let lines = rig.sent_lines();
    assert_eq!(lines.first().map(String::as_str), Some("G21 G90 G17 G94"));
    assert!(lines.iter().any(|l| l == "M3 S12000"), "{lines:?}");
    assert!(lines.iter().all(|l| !l.starts_with("(curvyo")), "{lines:?}");
}

fn entry_line(rig: &Rig) -> u32 {
    let Message::JobList { waiting, .. } = rig.hub.job_list() else {
        panic!("no job list")
    };
    let row = waiting
        .into_iter()
        .find(|e| e.interrupted_at.is_some())
        .expect("the interrupted row");
    row.restart_line.expect("a proposed line")
}

/// A canonical mill job of 120 moves, long enough that a restart goes back inside it.
fn long_job() -> String {
    let mut text =
        String::from("(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S12000\nG0 Z5\n");
    for i in 1..=120 {
        let _ = writeln!(text, "G1 X{} Y{} F600", i * 2, i);
    }
    text.push_str("G0 Z5\nM5\nM2\n");
    text
}

#[test]
fn s3j_c8_pause_stop_continue_job_streams_the_entry_in_the_dialect_then_the_job_from_its_line() {
    let mut rig = rig();
    // A canonical job inside the board's reach (absolute work moves; the board reports no Z top,
    // so the retract is the highest Z a `G0` reached).
    let mut text =
        String::from("(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S12000\nG0 Z5\n");
    for i in 1..=120 {
        let _ = writeln!(text, "G1 X{} Y{} F600", i * 2, i);
    }
    text.push_str("G0 Z5\nM5\nM2\n");
    let a = rig.submit(&text, Dialect::Rs274ngc, JobMode::Spindle);
    assert!(
        !a.iter().any(|m| matches!(m, Message::Error { .. })),
        "{a:?}"
    );
    rig.start();
    rig.speed = 0.05;
    rig.until("past the planner's reach", |r| r.status().1 >= 70);
    rig.msg(Message::Pause);
    rig.until("paused", |r| r.state() == State::Paused);
    rig.msg(Message::Stop);
    rig.until("stopped", |r| matches!(r.state(), State::Done { .. }));
    assert_eq!(
        rig.state(),
        State::Done {
            result: JobResult::Stopped
        }
    );
    let line = entry_line(&rig);
    let before = rig.sent_lines().len();
    rig.speed = 0.5;
    let a = rig.msg(Message::ContinueJob {
        job_id: id(),
        line,
        workpiece: None,
        references: Vec::new(),
        tool: None,
    });
    assert!(
        !a.iter().any(|m| matches!(m, Message::Error { .. })),
        "{a:?}"
    );
    rig.run_for(1_000);
    assert!(
        rig.state() != State::Idle,
        "{a:?} {:?} {:?}",
        rig.status(),
        rig.hub.job_list()
    );
    rig.until("done", |r| {
        matches!(r.state(), State::Done { .. }) && r.sent_lines().len() > before
    });
    assert_eq!(rig.state(), completed(), "{:?}", rig.status());
    let sent: Vec<String> = rig.sent_lines()[before.min(rig.sent_lines().len())..]
        .iter()
        .skip_while(|l| *l == "M5")
        .cloned()
        .collect();
    // The entry, written in the Smoothie dialect (`plain_entry`, S3j-C8): the mode line, the
    // retract to the highest Z a `G0` reached, the travel above the entry at the entry's X and
    // Y, the spindle on with the dialect's `G4 S` dwell, the descent at feed; then the job's
    // own lines from where it stopped to the end.
    assert_eq!(
        sent[..6],
        [
            "G21 G90 G17 G94",
            "G0 Z5.000",
            "G1 X66.000 Y33.000 F3000 S0",
            "S12000 M3",
            "G4 S3",
            "G1 Z5.000 F600"
        ]
    );
    assert!(
        sent.iter().all(|l| !l.contains("M9") && !l.contains('$')),
        "{sent:?}"
    );
    assert!(sent.contains(&"G1 X240 Y120".to_owned()));
    assert_eq!(sent.last().map(String::as_str), Some("G0 Z5"));
}

/// The controller on its own over the double, with the settings dialogue (S3j-C1: Busy both ways;
/// `3q0n` S10b: Read still passes against the same double).
mod controller_level {
    use std::time::Duration;

    use curvyo_connector_core::virtual_smoothie::VirtualSmoothie;
    use curvyo_connector_core::{ControllerCommand, Event, Job, JobKind, JobMode};
    use curvyo_connector_io::controller::Controller;
    use curvyo_connector_io::settings_file::RealFs;
    use curvyo_connector_io::smoothie::SmoothieController;
    use uuid::Uuid;

    struct Wire {
        ctl: SmoothieController,
        board: VirtualSmoothie,
        at: Duration,
        feed: Vec<u8>,
        _dir: tempfile::TempDir,
    }

    fn wire() -> Wire {
        let dir = tempfile::tempdir().unwrap();
        let mut ctl = SmoothieController::new(
            "board",
            "/sd/config",
            Box::new(RealFs),
            curvyo_connector_io::machine_dir::path_of(dir.path(), "backups"),
            curvyo_connector_io::file_settings::utc_stamp(),
        );
        ctl.link(true);
        Wire {
            ctl,
            board: VirtualSmoothie::new(super::CONFIG),
            at: Duration::from_secs(1),
            feed: Vec::new(),
            _dir: dir,
        }
    }

    fn job(text: &str) -> Job {
        Job {
            job_id: Uuid::from_u128(1),
            name: "j".into(),
            kind: JobKind::Job,
            dialect: curvyo_connector_core::Dialect::Gcode,
            mode: Some(JobMode::Spindle),
            text: text.into(),
        }
    }

    impl Wire {
        fn turns(&mut self, n: usize) -> Vec<Event> {
            let mut events = Vec::new();
            for _ in 0..n {
                self.at += Duration::from_millis(50);
                let advance = self.ctl.advance(&std::mem::take(&mut self.feed), self.at);
                events.extend(advance.events);
                self.board.receive(&advance.write);
                self.feed = self.board.advance(0.5);
            }
            events
        }
    }

    #[test]
    fn s3j_c1_settings_read_passes_against_the_double_and_a_job_waits_for_it() {
        let mut w = wire();
        let asked = w.ctl.command(&ControllerCommand::ReadSettings, None, w.at);
        assert_eq!(asked, Vec::<Event>::new());
        // A start while the dialogue is in flight is refused, nothing is written for it.
        let refused = w.ctl.command(
            &ControllerCommand::Start {
                job_id: Uuid::from_u128(1),
            },
            Some(&job("G21\nM2\n")),
            w.at,
        );
        assert_eq!(
            refused,
            vec![Event::StartRefused {
                text: "Smoothieware is busy with its settings".into()
            }]
        );
        let events = w.turns(40);
        let read = events
            .iter()
            .find_map(|e| match e {
                Event::FileSettingsRead { file, .. } => file.clone(),
                _ => None,
            })
            .expect("the file was read");
        assert_eq!(read.text.trim_end(), super::CONFIG.trim_end());
    }

    #[test]
    fn s3j_c1_settings_write_passes_against_the_double_and_a_job_goes_after_it() {
        use curvyo_connector_core::{SettingKey, SettingWrite, WriteValue};
        let mut w = wire();
        w.ctl.command(&ControllerCommand::ReadSettings, None, w.at);
        let base = w
            .turns(40)
            .into_iter()
            .find_map(|e| match e {
                Event::FileSettingsRead { file, .. } => file.map(|f| f.hash),
                _ => None,
            })
            .expect("the file was read");
        let rows = vec![SettingWrite {
            key: "smoothie:alpha_steps_per_mm".parse::<SettingKey>().unwrap(),
            value: WriteValue::new("83").unwrap(),
            base: None,
        }];
        w.ctl.command(
            &ControllerCommand::WriteSettings {
                rows,
                file_base: Some(base),
            },
            None,
            w.at,
        );
        let events = w.turns(80);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::FileSettingsWritten { .. })),
            "{events:?}"
        );
        assert!(
            w.board.config().contains("alpha_steps_per_mm 83"),
            "{}",
            w.board.config()
        );
        // A job after the write runs on the same board.
        let job = job("G21\nG0 X1\nM2\n");
        let started = w.ctl.command(
            &ControllerCommand::Start { job_id: job.job_id },
            Some(&job),
            w.at,
        );
        assert_eq!(started, Vec::<Event>::new());
        assert!(
            w.turns(60)
                .iter()
                .any(|e| matches!(e, Event::JobFinished { .. }))
        );
    }

    #[test]
    fn s3j_c1_settings_are_refused_while_a_job_runs_and_the_job_goes_on() {
        let mut w = wire();
        let job = job("G21\nG0 X1\nG0 X2\nM2\n");
        let started = w.ctl.command(
            &ControllerCommand::Start { job_id: job.job_id },
            Some(&job),
            w.at,
        );
        assert_eq!(started, Vec::<Event>::new());
        let answer = w.ctl.command(&ControllerCommand::ReadSettings, None, w.at);
        assert_eq!(
            answer,
            vec![Event::SettingsRefused(
                "Smoothieware is busy with a job".into()
            )]
        );
        let events = w.turns(60);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::JobFinished { .. })),
            "{events:?}"
        );
    }

    #[test]
    fn s3j_c4_abort_for_a_held_job_is_one_abort_line_and_nothing_while_settings_run() {
        let mut w = wire();
        w.ctl.abort_held(w.at);
        let advance = w.ctl.advance(&[], w.at);
        assert_eq!(advance.write, b"abort\r\n");
        // A step in flight: its answer would be taken for the `ok` of the abort.
        w.ctl.command(&ControllerCommand::ReadSettings, None, w.at);
        let first = w.ctl.advance(&[], w.at).write;
        assert_eq!(first, b"cat /sd/config\r\n");
        w.ctl.abort_held(w.at);
        assert_eq!(w.ctl.advance(&[], w.at).write, Vec::<u8>::new());
    }
}

#[test]
fn s3j_c8_continue_job_after_an_error_line_streams_the_entry_then_the_job() {
    let mut rig = rig();
    let a = rig.submit(&long_job(), Dialect::Rs274ngc, JobMode::Spindle);
    assert!(
        !a.iter().any(|m| matches!(m, Message::Error { .. })),
        "{a:?}"
    );
    rig.board.script_error_at_line(80);
    rig.start();
    rig.until("interrupted", |r| matches!(r.state(), State::Done { .. }));
    let (state, _, detail, ..) = rig.status();
    assert_eq!(
        state,
        State::Done {
            result: JobResult::Failed
        }
    );
    assert!(detail.unwrap().ends_with(": Scripted failure"));
    let line = entry_line(&rig);
    let before = rig.sent_lines().len();
    // The board stands still and knows where it is, but the connector's proof of the position
    // is the operator's word on a machine that cannot home: the workpiece step answers it.
    let Message::Status {
        machine_position: Some(machine),
        work_offset: Some(offset),
        ..
    } = rig.hub.status()
    else {
        panic!("{:?}", rig.hub.status())
    };
    let _ = machine;
    let ask = |workpiece| Message::ContinueJob {
        job_id: id(),
        line,
        workpiece,
        references: Vec::new(),
        tool: None,
    };
    let a = rig.msg(ask(None));
    let a = if a.iter().any(|m| matches!(m, Message::Error { .. })) {
        rig.msg(ask(Some(offset)))
    } else {
        a
    };
    assert!(
        !a.iter().any(|m| matches!(m, Message::Error { .. })),
        "{a:?}"
    );
    rig.run_for(1_000);
    rig.until("done", |r| matches!(r.state(), State::Done { .. }));
    assert_eq!(rig.state(), completed(), "{:?}", rig.status());
    let sent: Vec<String> = rig.sent_lines()[before..].to_vec();
    // The entry first (dialect words), then the job from its line to its end; the line the
    // board refused is sent again.
    assert!(sent.iter().any(|l| l.starts_with("G4 S")), "{sent:?}");
    assert_eq!(sent.last().map(String::as_str), Some("G0 Z5"));
}

#[test]
fn s3j_c15_a_sent_page_runs_to_done_and_the_boards_moves_are_the_pages_moves() {
    for name in [
        "cnc_smoothie_two_parts.gcode",
        "cnc_smoothie_drill_peck.gcode",
    ] {
        let mut rig = rig();
        let text = fixture(name);
        rig.send(&text);
        assert_eq!(rig.start(), Vec::<Message>::new());
        rig.until(name, |r| matches!(r.state(), State::Done { .. }));
        assert_eq!(rig.state(), completed(), "{name}: {:?}", rig.status());
        let ran: Vec<[f64; 3]> = rig.board.executed.iter().map(|e| e.target).collect();
        let want = page_waypoints(&text);
        assert!(want.len() > 10, "{name}");
        assert_eq!(
            first_missing(&want, &ran).map(|i| (i, want[i], want[i.saturating_sub(1)])),
            None,
            "{name}"
        );
        let last = want[want.len() - 1];
        let end = rig.board.position();
        assert!(
            (0..3).all(|i| last[i].is_nan() || (end[i] - last[i]).abs() < 0.01),
            "{name}"
        );
        assert!(rig.board.executed.iter().any(|e| e.spindle_on), "{name}");
    }
}

// ---- slice 4 (S4-C11, S4-C12): a laser job on the Smoothie link ----

const LASER_JOB: &str =
    include_str!("../../curvyo-connector-core/tests/fixtures/canonical/raster_grey_m4.ngc");
const LASER_GOLDEN: &str = include_str!(
    "../../curvyo-connector-core/tests/fixtures/canonical/raster_grey_m4.laser-smoothie.s255.gcode"
);

#[test]
fn s4_c11_a_laser_job_streams_the_smoothie_golden_line_by_line_and_the_burns_are_the_jobs() {
    let mut rig = rig();
    let a = rig.submit(LASER_JOB, Dialect::Rs274ngc, JobMode::Laser);
    assert!(
        !a.iter().any(|m| matches!(m, Message::Error { .. })),
        "{a:?}"
    );
    rig.start();
    rig.until("done", |r| matches!(r.state(), State::Done { .. }));
    assert_eq!(rig.state(), completed(), "{:?}", rig.status());
    assert_eq!(rig.sent_lines(), streamed(LASER_GOLDEN));
    // Done only once the board was idle, and the burns it ran are the job's, in order.
    assert!(!rig.board.moving());
    let burns: Vec<([f64; 2], f64)> = rig
        .board
        .burns()
        .iter()
        .map(|b| ([b.target[0], b.target[1]], b.power))
        .collect();
    assert_eq!(
        burns,
        [
            ([1.0, 0.0], 0.5),
            ([2.0, 0.0], 0.502),
            ([3.0, 0.0], 0.001),
            ([5.0, 0.0], 1.0)
        ]
    );
}

#[test]
fn s4_c12_an_error_line_in_a_laser_job_ends_it_interrupted_at_that_line() {
    let mut rig = rig();
    rig.submit(LASER_JOB, Dialect::Rs274ngc, JobMode::Laser);
    // the fifth streamed line is `G1 X1 ... S0.500`
    rig.board.script_error_at_line(5);
    rig.start();
    rig.until("end", |r| matches!(r.state(), State::Done { .. }));
    let (state, _, detail, ..) = rig.status();
    assert_eq!(
        state,
        State::Done {
            result: JobResult::Failed
        }
    );
    assert!(
        detail.unwrap().starts_with("Failed at line "),
        "{:?}",
        rig.status()
    );
    assert_eq!(rig.sent_lines().len(), 5);
    assert_eq!(rig.board.burns().len(), 0);
}

#[test]
fn s4_c12_stop_of_a_burning_laser_job_is_the_stop_of_slice_3() {
    let mut rig = rig();
    rig.submit(LASER_JOB, Dialect::Rs274ngc, JobMode::Laser);
    rig.speed = 0.01;
    rig.start();
    rig.until("burning", |r| r.sent_lines().len() >= 6);
    rig.msg(Message::Stop);
    rig.until("stopped", |r| matches!(r.state(), State::Done { .. }));
    assert_eq!(
        rig.state(),
        State::Done {
            result: JobResult::Stopped
        },
        "{:?}",
        rig.status()
    );
    // S3j-C4: a moving board gets Ctrl-X and then `M999`; nothing of the job runs on.
    rig.run_for(500);
    assert!(!rig.board.moving() && !rig.board.halted());
    assert!(!rig.board.position_known());
    assert!(rig.board.burns().len() < 4, "{:?}", rig.board.burns());
    assert!(rig.sent_lines().len() < streamed(LASER_GOLDEN).len());
}

#[test]
fn s4_c12_continue_job_on_a_laser_job_is_not_for_laser_jobs_yet() {
    let mut rig = rig();
    rig.submit(LASER_JOB, Dialect::Rs274ngc, JobMode::Laser);
    rig.board.script_error_at_line(6);
    rig.start();
    rig.until("end", |r| matches!(r.state(), State::Done { .. }));
    let a = rig.msg(Message::ContinueJob {
        job_id: id(),
        line: 1,
        workpiece: None,
        references: Vec::new(),
        tool: None,
    });
    assert!(
        a.iter().any(|m| matches!(m, Message::Error {
            code: ErrorCode::NotForController,
            message
        } if message == "Not for laser jobs yet")),
        "{a:?}"
    );
    let before = rig.sent_lines().len();
    rig.run_for(500);
    assert_eq!(rig.sent_lines().len(), before, "nothing was sent");
}
