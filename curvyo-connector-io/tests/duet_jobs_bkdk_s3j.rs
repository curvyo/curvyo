//! `specs/bkdk-canonical-machine-interface` slice 3, Duet jobs at the hub (S3j-C10 to C13): the hub
//! is driven by hand with made-up instants over the virtual Duet (a double of the documented web
//! interface, not firmware; `curvyo-connector-core/src/virtual_duet`), in both transport modes:
//! keep-alive, and a close after every answer, with the link reopened as `controller_link` does it.
//! Nothing sleeps.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use curvyo_connector_core::canonical::{Family, dialect_keys};
use curvyo_connector_core::virtual_duet::{Status, VirtualDuet};
use curvyo_connector_core::{
    Dialect, ErrorCode, JobKind, JobMode, JobResult, Message, Peer, RejectReason, Role, State,
};
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::hub::{ControllerChoice, DuetSettings, Hub, HubSettings, TcpSettings};
use curvyo_connector_io::spki::SpkiHash;
use sha2::{Digest, Sha256};
use uuid::Uuid;

const JOB_FILE: &str = "0:/gcodes/curvyo-job.g";
const CONTINUE_FILE: &str = "0:/gcodes/curvyo-continue.g";

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/../curvyo-connector-core/tests/fixtures/duet_jobs/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(path).unwrap()
}

struct Rig {
    hub: Hub,
    board: VirtualDuet,
    link: String,
    t0: Instant,
    now: Duration,
    /// Virtual seconds the board lives per turn of 50 ms.
    speed: f64,
    me: Peer,
    read: Vec<u8>,
    /// The board is unreachable: nothing it says arrives, nothing written reaches it.
    deaf: bool,
    dir: tempfile::TempDir,
}

fn settings() -> DuetSettings {
    DuetSettings {
        tcp: TcpSettings {
            host: "127.0.0.1".into(),
            port: 5010,
            spindle: false,
            timing: Timing::default(),
        },
        config_g: None,
    }
}

fn rig(keep_alive: bool) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let duet = settings();
    let (hub, _n) = Hub::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            controller: ControllerChoice::Duet(duet.clone()),
            require_local_start: false,
            connector_name: "Test mill".into(),
            spki: SpkiHash::of_spki_der(b"test"),
        },
        t0,
    );
    let link = duet.tcp.link_name();
    hub.attach_linked(&link, t0);
    let mut rig = Rig {
        hub,
        board: VirtualDuet::new(keep_alive),
        link,
        t0,
        now: Duration::ZERO,
        speed: 0.05,
        me: Peer::new("Laptop", Role::Owner),
        read: Vec::new(),
        deaf: false,
        dir,
    };
    rig.run_for(400);
    rig
}

fn sha(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

fn id() -> Uuid {
    Uuid::from_u128(0x54)
}

impl Rig {
    fn run_for(&mut self, ms: u64) {
        for _ in 0..ms / 50 {
            self.turn();
        }
    }

    /// One turn of `controller_link`: the stream is read, the hub answers, the write goes out.
    fn turn(&mut self) {
        self.now += Duration::from_millis(50);
        let at = self.at();
        let read = std::mem::take(&mut self.read);
        if read.is_empty() && self.board.closed() {
            // The end of the stream: the Duet endpoint reopens at once when nothing is lost.
            assert!(self.hub.board_closed(&self.link), "a close was a loss");
            self.board.accept();
            self.hub.attach_linked(&self.link, at);
        }
        let write = self.hub.exchange(&read, at).write;
        if self.deaf {
            return;
        }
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
        panic!(
            "{what}: not reached, state {:?} {:?}",
            self.state(),
            self.status()
        );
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
            name: "mill.g".into(),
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

    fn gcodes(&self) -> Vec<String> {
        self.board.gcodes.iter().map(|(_, l)| l.clone()).collect()
    }

    fn run_to_end(&mut self) {
        self.until("end", |r| matches!(r.state(), State::Done { .. }));
    }
}

fn completed() -> State {
    State::Done {
        result: JobResult::Completed,
    }
}

fn failed() -> State {
    State::Done {
        result: JobResult::Failed,
    }
}

const BOTH: [bool; 2] = [true, false];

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
fn s3j_c10_the_controller_says_what_it_is_and_the_head_messages_stay_not_for_duet() {
    for keep in BOTH {
        let rig = rig(keep);
        let Message::Welcome {
            controller: Some(info),
            ..
        } = rig.hub.welcome()
        else {
            panic!("no welcome")
        };
        assert_eq!(info.name, "Duet");
        assert_eq!(info.dialect_keys, Some(dialect_keys(Family::Duet)));
        for m in [
            Message::Home,
            Message::JogKeep,
            Message::Unlock,
            Message::ReadPoints,
        ] {
            let a = rig.hub.stop_only_answer(&m, rig.at()).unwrap();
            assert!(
                matches!(&a, Message::Error { code: ErrorCode::NotForController, message } if message == "Not for Duet yet"),
                "{m:?}: {a:?}"
            );
        }
        assert_eq!(rig.gcodes(), Vec::<String>::new());
    }
}

#[test]
fn s3j_c11_a_laser_job_is_a_mode_mismatch_and_outputs_are_refused_by_name_before_any_upload() {
    let rig = rig(true);
    let a = rig.submit("G21\nG1 X1 S100\nM2\n", Dialect::Gcode, JobMode::Laser);
    assert!(
        a.iter().any(|m| matches!(
            m,
            Message::JobRejected {
                reason: RejectReason::ModeMismatch,
                ..
            }
        )),
        "{a:?}"
    );
    let text = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S12000\nG0 Z5\nM64 P1\nG1 X10 F300\nM5\nM2\n";
    let a = rig.submit(text, Dialect::Rs274ngc, JobMode::Spindle);
    assert!(
        a.iter()
            .any(|m| format!("{m:?}").contains("Line 5: Duet takes no outputs yet")),
        "{a:?}"
    );
    assert_eq!(rig.state(), State::Idle);
    assert!(rig.board.file(JOB_FILE).is_none());
}

#[test]
fn s3j_c11_every_fixture_is_uploaded_as_its_golden_read_back_started_and_ends_done() {
    for keep in BOTH {
        for name in ["cnc_duet_two_parts.g", "cnc_duet_drill_peck.g"] {
            let mut rig = rig(keep);
            let text = fixture(name);
            rig.send(&text);
            assert_eq!(rig.start(), Vec::<Message>::new());
            rig.run_to_end();
            assert_eq!(
                rig.state(),
                completed(),
                "{name} {keep}: {:?}",
                rig.status()
            );
            assert_eq!(rig.board.file(JOB_FILE), Some(text.as_bytes()), "{name}");
            assert!(!rig.board.executed().is_empty(), "{name}");
            let order: Vec<&str> = rig
                .board
                .requests
                .iter()
                .filter(|r| !r.contains("rr_model") && !r.contains("rr_reply"))
                .map(String::as_str)
                .collect();
            let at = |needle: &str| order.iter().position(|r| r.contains(needle)).unwrap();
            assert!(at("rr_upload") < at("rr_download") && at("rr_download") < at("gcode=M32"));
            assert_eq!(rig.status().1 as usize, text.lines().count(), "{name}");
        }
    }
}

#[test]
fn s3j_c11_the_program_lines_fixture_is_uploaded_as_its_golden_and_ends_interrupted_at_a_line_the_double_cannot_run()
 {
    // The hand-typed `G2X41.396...` line is one the virtual Duet (not firmware) answers with an
    // `Error:` reply; the file is still the golden's bytes, and the job never ends Done.
    for keep in BOTH {
        let mut rig = rig(keep);
        let text = fixture("cnc_duet_program_lines.g");
        rig.send(&text);
        rig.start();
        rig.run_to_end();
        assert_eq!(rig.board.file(JOB_FILE), Some(text.as_bytes()));
        let (state, _, detail, ..) = rig.status();
        assert_eq!(state, failed(), "{keep}");
        assert!(detail.unwrap().starts_with("Failed at line "), "{keep}");
    }
}

#[test]
fn s3j_c11_a_canonical_job_is_uploaded_as_the_duet_dialect() {
    let mut rig = rig(true);
    let text = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S12000\nG0 Z5\nG0 X10 Y10\nG1 Z-1 F300\nG1 X20\nM5\nM2\n";
    let a = rig.submit(text, Dialect::Rs274ngc, JobMode::Spindle);
    assert!(
        !a.iter().any(|m| matches!(m, Message::Error { .. })),
        "{a:?}"
    );
    rig.start();
    rig.run_to_end();
    assert_eq!(rig.state(), completed(), "{:?}", rig.status());
    let sent = String::from_utf8(rig.board.file(JOB_FILE).unwrap().to_vec()).unwrap();
    assert!(sent.lines().any(|l| l == "M453"), "{sent}");
    assert!(sent.lines().all(|l| !l.starts_with("(curvyo")), "{sent}");
}

fn not_started(rig: &Rig) -> String {
    let (state, _, detail, ..) = rig.status();
    assert_eq!(state, State::Ready, "{detail:?}");
    detail.unwrap()
}

#[test]
fn s3j_c11_a_mismatch_a_refused_upload_a_password_and_a_halted_board_are_not_started() {
    let text = fixture("cnc_duet_two_parts.g");
    for (what, cause, set) in [
        (
            "readback",
            "The file read back differs from the job",
            (|b: &mut VirtualDuet| b.corrupt_readback()) as fn(&mut VirtualDuet),
        ),
        ("upload", "The upload was refused (err 1)", |b| {
            b.refuse_uploads();
        }),
        ("password", "The Duet asks for a password", |b| {
            b.require_password("secret");
        }),
        ("sessions", "The Duet has no free session", |b| {
            b.fill_sessions();
        }),
    ] {
        let mut rig = rig(true);
        set(&mut rig.board);
        rig.board.expire_session();
        rig.send(&text);
        rig.start();
        rig.run_for(2_000);
        assert_eq!(not_started(&rig), format!("Not started: {cause}"), "{what}");
        assert!(
            rig.gcodes().iter().all(|l| !l.starts_with("M32")),
            "{what}: M32 sent"
        );
    }
    let mut rig = rig(true);
    // Another client halts the board (its own session, so the connector's key goes stale).
    rig.board
        .receive(b"GET /rr_connect?password=reprap HTTP/1.1\r\nHost: x\r\n\r\n");
    let reply = String::from_utf8(rig.board.take_output()).unwrap();
    let key = reply.split("\"sessionKey\":").nth(1).unwrap();
    let key: String = key.chars().take_while(char::is_ascii_digit).collect();
    rig.board.receive(
        format!("GET /rr_gcode?gcode=M112 HTTP/1.1\r\nHost: x\r\nX-Session-Key: {key}\r\n\r\n")
            .as_bytes(),
    );
    rig.board.take_output();
    assert_eq!(rig.board.status(), Status::Halted);
    rig.send(&text);
    rig.start();
    rig.run_for(2_000);
    assert_eq!(not_started(&rig), "Not started: Duet is halted");
}

#[test]
fn s3j_c12_pause_is_m25_resume_is_m24_and_progress_never_goes_back() {
    for keep in BOTH {
        let mut rig = rig(keep);
        let text = fixture("cnc_duet_two_parts.g");
        rig.send(&text);
        rig.start();
        rig.until("running", |r| r.status().1 >= 3);
        rig.msg(Message::Pause);
        rig.until("paused", |r| r.state() == State::Paused);
        assert_eq!(rig.board.status(), Status::Paused);
        let (_, held_at, ..) = rig.status();
        assert!(held_at > 0);
        rig.run_for(500);
        rig.msg(Message::Resume { skip_addons: false });
        rig.until("running", |r| r.state() == State::Running);
        rig.run_to_end();
        assert_eq!(rig.state(), completed(), "{:?}", rig.status());
        let g = rig.gcodes();
        let m25 = g.iter().position(|l| l == "M25").unwrap();
        let m24 = g.iter().position(|l| l == "M24").unwrap();
        assert!(m25 < m24, "{g:?}");
        assert!(rig.status().1 >= held_at);
    }
}

#[test]
fn s3j_c12_stop_is_m25_then_m0_once_the_board_is_paused_and_ends_stopped() {
    for keep in BOTH {
        let mut rig = rig(keep);
        rig.send(&fixture("cnc_duet_two_parts.g"));
        rig.start();
        rig.until("running", |r| r.status().1 >= 3);
        rig.msg(Message::Stop);
        rig.until("stopped", |r| matches!(r.state(), State::Done { .. }));
        assert_eq!(
            rig.state(),
            State::Done {
                result: JobResult::Stopped
            }
        );
        let log: Vec<(Status, String)> = rig.board.gcodes.clone();
        let m0 = log.iter().find(|(_, l)| l == "M0").unwrap();
        assert!(
            matches!(m0.0, Status::Paused),
            "M0 only after paused: {log:?}"
        );
        assert!(log.iter().all(|(_, l)| l != "M112"), "{log:?}");
        assert_eq!(rig.board.status(), Status::Idle);
    }
}

#[test]
fn s3j_c12_the_stop_of_a_held_job_sends_nothing_to_the_board() {
    let mut rig = rig(true);
    rig.send(&fixture("cnc_duet_two_parts.g"));
    let before = rig
        .board
        .requests
        .iter()
        .filter(|r| !r.contains("rr_model"))
        .count();
    rig.msg(Message::Stop);
    rig.run_for(500);
    let after = rig
        .board
        .requests
        .iter()
        .filter(|r| !r.contains("rr_model"))
        .count();
    assert_eq!(before, after, "{:?}", rig.board.requests);
    assert_eq!(rig.gcodes(), Vec::<String>::new());
}

#[test]
fn s3j_c8_a_stop_with_no_job_is_m112_on_the_session_stream() {
    let mut rig = rig(true);
    rig.msg(Message::Stop);
    rig.run_for(500);
    assert_eq!(rig.gcodes(), vec!["M112".to_owned()]);
    assert_eq!(rig.board.status(), Status::Halted);
    assert!(
        rig.board
            .requests
            .iter()
            .any(|r| r == "GET /rr_gcode?gcode=M112 HTTP/1.1"),
        "{:?}",
        rig.board.requests
    );
}

#[test]
fn s3j_c12_an_error_reply_runs_the_stop_and_ends_interrupted_never_done() {
    for keep in BOTH {
        let mut rig = rig(keep);
        let text = fixture("cnc_duet_two_parts.g");
        rig.send(&text);
        rig.board.script_error_at_line(8);
        rig.start();
        rig.run_to_end();
        let (state, _, detail, ..) = rig.status();
        assert_eq!(state, failed(), "{keep}");
        let detail = detail.unwrap();
        assert!(detail.starts_with("Failed at line "), "{detail}");
        assert!(detail.contains("Scripted failure"), "{detail}");
        let g = rig.gcodes();
        assert!(
            g.iter().any(|l| l == "M25") && g.iter().any(|l| l == "M0"),
            "{g:?}"
        );
    }
}

#[test]
fn s3j_c12_a_tool_change_m226_shows_paused_at_that_line_and_resume_goes_on() {
    for keep in BOTH {
        let mut rig = rig(keep);
        let text = fixture("cnc_duet_tool_change.g");
        rig.send(&text);
        rig.start();
        rig.until("paused", |r| r.state() == State::Paused);
        let at = text.lines().position(|l| l == "M226").unwrap() + 1;
        let (_, line, _, _, change) = rig.status();
        assert_eq!(line as usize, at - 1);
        assert!(
            change.as_deref().is_some_and(|c| c.contains("Tool change")),
            "{change:?}"
        );
        rig.msg(Message::Resume { skip_addons: false });
        rig.until("running", |r| r.state() == State::Running);
        rig.run_to_end();
        assert_eq!(rig.state(), completed(), "{:?}", rig.status());
    }
}

fn entry_line(rig: &Rig) -> u32 {
    let Message::JobList { waiting, .. } = rig.hub.job_list() else {
        panic!("no job list")
    };
    waiting
        .into_iter()
        .find(|e| e.interrupted_at.is_some())
        .expect("the interrupted row")
        .restart_line
        .expect("a proposed line")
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

fn continue_message(line: u32) -> Message {
    Message::ContinueJob {
        job_id: id(),
        line,
        workpiece: None,
        references: Vec::new(),
        tool: None,
    }
}

#[test]
fn s3j_c13_pause_stop_continue_job_uploads_the_entry_then_the_job_from_its_line() {
    for keep in BOTH {
        let mut rig = rig(keep);
        let text = long_job();
        let a = rig.submit(&text, Dialect::Rs274ngc, JobMode::Spindle);
        assert!(
            !a.iter().any(|m| matches!(m, Message::Error { .. })),
            "{a:?}"
        );
        let golden = String::from_utf8(Vec::new()).unwrap();
        let _ = golden;
        rig.start();
        rig.speed = 0.03;
        rig.until("past the planner's reach", |r| r.status().1 >= 100);
        rig.msg(Message::Pause);
        rig.until("paused", |r| r.state() == State::Paused);
        rig.msg(Message::Stop);
        rig.until("stopped", |r| matches!(r.state(), State::Done { .. }));
        let line = entry_line(&rig);
        rig.speed = 0.5;
        let a = rig.msg(continue_message(line));
        assert!(
            !a.iter().any(|m| matches!(m, Message::Error { .. })),
            "{a:?}"
        );
        rig.until("done", |r| {
            matches!(r.state(), State::Done { .. }) && r.board.file(CONTINUE_FILE).is_some()
        });
        assert_eq!(rig.state(), completed(), "{:?}", rig.status());
        let file = String::from_utf8(rig.board.file(CONTINUE_FILE).unwrap().to_vec()).unwrap();
        let job = String::from_utf8(rig.board.file(JOB_FILE).unwrap().to_vec()).unwrap();
        let first = job.lines().nth(line as usize - 1).unwrap();
        // The entry's lines come first, then the job's own from its line to the end.
        let at = file.lines().position(|l| l == first).unwrap();
        assert!(at >= 3, "an entry of some lines first: {file}");
        let tail: Vec<&str> = file.lines().skip(at).collect();
        let expected: Vec<&str> = job.lines().skip(line as usize - 1).collect();
        assert_eq!(tail, expected);
        assert!(file.lines().next().is_some_and(|l| l == "M453"), "{file}");
    }
}

/// A stop early in a long job still proposes a real line: the reach of the planner must not
/// reach back before the first move (fix round 1, tester F2).
#[test]
fn s3j_c13_a_stop_at_line_60_proposes_a_line_after_the_first_move() {
    let mut rig = rig(true);
    let text = long_job();
    rig.submit(&text, Dialect::Rs274ngc, JobMode::Spindle);
    rig.start();
    rig.speed = 0.03;
    rig.until("line 60", |r| r.status().1 >= 60);
    rig.msg(Message::Pause);
    rig.until("paused", |r| r.state() == State::Paused);
    rig.msg(Message::Stop);
    rig.until("stopped", |r| matches!(r.state(), State::Done { .. }));
    let Message::JobList { waiting, .. } = rig.hub.job_list() else {
        panic!("no job list")
    };
    let row = waiting
        .into_iter()
        .find(|e| e.interrupted_at.is_some())
        .unwrap();
    assert!(row.restart_line.is_some_and(|l| l > 5), "{row:?}");
    assert_eq!(row.restart_cause, None, "{row:?}");
    rig.speed = 0.5;
    let a = rig.msg(continue_message(row.restart_line.unwrap()));
    assert!(
        !a.iter().any(|m| matches!(m, Message::Error { .. })),
        "{a:?}"
    );
}

#[test]
fn s3j_c13_continue_job_on_an_unhomed_board_says_so_and_sends_nothing() {
    let mut rig = rig(true);
    rig.board.set_unhomed();
    rig.run_for(2_500);
    let a = rig.submit(&long_job(), Dialect::Rs274ngc, JobMode::Spindle);
    assert!(
        !a.iter().any(|m| matches!(m, Message::Error { .. })),
        "{a:?}"
    );
    rig.start();
    rig.speed = 0.03;
    rig.until("moving", |r| r.status().1 >= 100);
    rig.msg(Message::Pause);
    rig.until("paused", |r| r.state() == State::Paused);
    rig.msg(Message::Stop);
    rig.until("stopped", |r| matches!(r.state(), State::Done { .. }));
    let line = entry_line(&rig);
    let uploads = rig
        .board
        .requests
        .iter()
        .filter(|r| r.contains("rr_upload"))
        .count();
    let a = rig.msg(continue_message(line));
    assert!(
        a.iter().any(|m| matches!(m, Message::Error { code: ErrorCode::WrongState, message } if message == "Duet is not homed")),
        "{a:?}"
    );
    rig.run_for(500);
    assert_eq!(
        uploads,
        rig.board
            .requests
            .iter()
            .filter(|r| r.contains("rr_upload"))
            .count()
    );
}

#[test]
fn s3j_c12_a_reply_is_read_often_enough_not_to_miss_an_error_at_a_fast_board() {
    // 0.5 virtual seconds a turn is the fastest the other double tests use; the board drops a
    // reply after one, and the run asks for it twice a cycle.
    let mut rig = rig(true);
    rig.speed = 0.4;
    rig.send(&fixture("cnc_duet_drill_peck.g"));
    rig.board.script_error_at_line(6);
    rig.start();
    rig.run_to_end();
    assert_eq!(rig.state(), failed(), "{:?}", rig.status());
    let _ = rig.dir.path();
}

#[test]
fn s3j_c12_a_lost_and_reopened_link_keeps_the_run() {
    for keep in BOTH {
        let mut rig = rig(keep);
        rig.send(&fixture("cnc_duet_two_parts.g"));
        rig.start();
        rig.until("running", |r| r.status().1 >= 3);
        // The stream fails (not a close the board announced): the controller stays, the run too.
        rig.hub.lose(&rig.link, "gone".into(), rig.at());
        rig.read.clear();
        rig.board.accept();
        rig.hub.attach_linked(&rig.link.clone(), rig.at());
        rig.run_to_end();
        assert_eq!(rig.state(), completed(), "{keep}: {:?}", rig.status());
    }
}

#[test]
fn s3j_c12_ten_seconds_without_an_answer_of_the_object_model_end_the_job_interrupted() {
    let mut rig = rig(true);
    rig.send(&fixture("cnc_duet_two_parts.g"));
    rig.start();
    rig.until("running", |r| r.status().1 >= 3);
    rig.deaf = true;
    rig.run_for(9_000);
    assert_eq!(rig.state(), State::Running, "not before ten seconds");
    rig.run_for(3_000);
    let (state, _, detail, ..) = rig.status();
    assert_eq!(state, failed());
    assert!(
        detail.unwrap().ends_with("Lost the link to the Duet"),
        "never Done"
    );
}

#[test]
fn s3j_c15_a_sent_page_runs_to_done_and_the_boards_moves_are_the_pages_moves() {
    for name in ["cnc_duet_two_parts.g", "cnc_duet_drill_peck.g"] {
        let mut rig = rig(true);
        let text = fixture(name);
        rig.send(&text);
        assert_eq!(rig.start(), Vec::<Message>::new());
        rig.run_to_end();
        assert_eq!(rig.state(), completed(), "{name}: {:?}", rig.status());
        let ran: Vec<[f64; 3]> = rig.board.executed().iter().map(|e| e.target).collect();
        let want = page_waypoints(&text);
        assert!(want.len() > 10, "{name}");
        assert_eq!(first_missing(&want, &ran), None, "{name}: {want:?}");
        let last = want[want.len() - 1];
        let end = rig.board.position();
        assert!(
            (0..3).all(|i| last[i].is_nan() || (end[i] - last[i]).abs() < 0.01),
            "{name}"
        );
        assert!(rig.board.executed().iter().any(|e| e.spindle_on), "{name}");
    }
}
