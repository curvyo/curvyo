//! `specs/bkdk` slice 1, step 6, at the hub: `LinuxCNC` takes a job by the file run over
//! `linuxcncrsh` (S1-C27, S1-C30 to S1-C32, S1-C42). The hub is driven by hand with made-up
//! instants and a double of `linuxcncrsh` that answers the way the 2.9.9 simulator did
//! (verbose echo, `SET X ACK|NAK`, `NAME value`); nothing sleeps.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use curvyo_connector_core::{
    Dialect, ErrorCode, JobKind, JobMode, Message, Peer, Role, State, Wait,
};
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::hub::{ControllerChoice, Hub, HubSettings, LinuxcncSettings, TcpSettings};
use curvyo_connector_io::spki::SpkiHash;
use sha2::{Digest, Sha256};
use uuid::Uuid;

const JOB: &str = "G21\nG90\nG0 X0 Y0 Z5\nM3 S1000\nG1 X10 Y0 Z-1 F300\nG1 X10 Y10\nM5\nM2\n";

/// A `linuxcncrsh` that is on, homed and idle until the test says otherwise.
struct Rsh {
    estop: bool,
    machine: bool,
    program: String,
    status: &'static str,
    line: u32,
    errors: VecDeque<String>,
    nak: Option<&'static str>,
    /// Every line the connector wrote, in order.
    log: Vec<String>,
    /// Replies not yet handed to the hub.
    out: String,
    /// What `set open` took (its path is the file's).
    opened: Option<String>,
    /// `get program` answers with this instead of the opened path.
    program_says: Option<String>,
    /// An error that comes with the open.
    open_error: Option<String>,
}

impl Rsh {
    fn new() -> Self {
        Self {
            estop: false,
            machine: true,
            program: "NONE".into(),
            status: "IDLE",
            line: 0,
            errors: VecDeque::new(),
            nak: None,
            log: Vec::new(),
            out: String::new(),
            opened: None,
            program_says: None,
            open_error: None,
        }
    }

    fn say(&mut self, text: &str) {
        self.out.push_str(text);
        self.out.push_str("\r\n");
    }

    /// Takes what the hub wrote and prepares the replies of the next read.
    fn take(&mut self, write: &[u8]) {
        let text = String::from_utf8(write.to_vec()).unwrap();
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            self.log.push(line.to_owned());
            self.reply(line);
        }
    }

    fn reply(&mut self, line: &str) {
        if line.starts_with("hello") || line == "set enable EMCTOO" || line == "set verbose on" {
            return;
        }
        let lower = line.to_lowercase();
        self.say(&lower);
        let mut words = line.split_whitespace();
        let (verb, name) = (words.next().unwrap(), words.next().unwrap_or(""));
        if verb == "set" {
            let up = name.to_uppercase();
            if self.nak == Some(name) {
                self.say(&format!("SET {up} NAK"));
                return;
            }
            match name {
                "open" => {
                    let path = line.strip_prefix("set open ").unwrap().to_owned();
                    self.program.clone_from(&path);
                    self.opened = Some(path);
                    if let Some(e) = self.open_error.take() {
                        self.errors.push_back(e);
                    }
                }
                "run" => {
                    self.status = "RUNNING";
                    self.line = 1;
                }
                "pause" => self.status = "PAUSED",
                "resume" => self.status = "RUNNING",
                "abort" => {
                    self.status = "IDLE";
                    self.line = 0;
                }
                _ => {}
            }
            self.say(&format!("SET {up} ACK"));
            return;
        }
        let value = match name {
            "estop" => format!("ESTOP {}", if self.estop { "ON" } else { "OFF" }),
            "machine" => format!("MACHINE {}", if self.machine { "ON" } else { "OFF" }),
            "program_status" => format!("PROGRAM_STATUS {}", self.status),
            "program_line" => format!("PROGRAM_LINE {}", self.line),
            "program" => format!(
                "PROGRAM {}",
                self.program_says.clone().unwrap_or(self.program.clone())
            ),
            "error" => format!("ERROR {}", self.errors.pop_front().unwrap_or("OK".into())),
            "abs_act_pos" => "ABS_ACT_POS 0.000 0.000 5.000".into(),
            "rel_act_pos" => "REL_ACT_POS 0.000 0.000 5.000".into(),
            "joint_homed" => format!("JOINT_HOMED {} YES", words.next().unwrap()),
            other => format!("GET {} NAK", other.to_uppercase()),
        };
        self.say(&value);
    }
}

struct Rig {
    hub: Hub,
    rsh: Rsh,
    t0: Instant,
    now: Duration,
    me: Peer,
    dir: tempfile::TempDir,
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

fn rig(with_ini: bool) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let ini = dir.path().join("mill.ini");
    std::fs::write(&ini, "[TRAJ]\nLINEAR_UNITS = mm\n").unwrap();
    let t0 = Instant::now();
    let settings = LinuxcncSettings {
        tcp: TcpSettings {
            host: "127.0.0.1".into(),
            port: 5007,
            spindle: true,
            timing: Timing::default(),
        },
        ini: with_ini.then_some(ini),
    };
    let (hub, _n) = Hub::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            controller: ControllerChoice::Linuxcnc(settings.clone()),
            require_local_start: false,
            connector_name: "Test mill".into(),
            spki: SpkiHash::of_spki_der(b"test"),
        },
        t0,
    );
    hub.attach_linuxcnc(&settings);
    let mut rig = Rig {
        hub,
        rsh: Rsh::new(),
        t0,
        now: Duration::ZERO,
        me: Peer::new("Laptop", Role::Owner),
        dir,
    };
    rig.run_for(1_200);
    rig
}

impl Rig {
    /// The hub and the double talk for `ms` milliseconds, 50 ms a turn.
    fn run_for(&mut self, ms: u64) {
        for _ in 0..ms / 50 {
            self.turn();
        }
    }

    fn turn(&mut self) {
        self.now += Duration::from_millis(50);
        let read = std::mem::take(&mut self.rsh.out);
        let at = self.t0 + self.now;
        let write = self.hub.exchange(read.as_bytes(), at).write;
        self.rsh.take(&write);
    }

    fn at(&self) -> Instant {
        self.t0 + self.now
    }

    fn send(&self, id: Uuid, text: &str) {
        let submit = Message::SubmitJob {
            job_id: id,
            name: "mill.gcode".into(),
            kind: JobKind::Job,
            dialect: Dialect::Gcode,
            mode: Some(JobMode::Spindle),
            bytes: text.len() as u64,
            sha256: sha(text),
            step_um: None,
            tools: Vec::new(),
            looped: false,
            replaces: None,
        };
        let a = self.hub.handle_message(submit, &self.me, self.at());
        assert!(
            !a.iter().any(|m| matches!(m, Message::Error { .. })),
            "{a:?}"
        );
        let chunk = Message::JobChunk {
            job_id: id,
            index: 0,
            text: text.to_owned(),
        };
        self.hub.handle_message(chunk, &self.me, self.at());
    }

    fn msg(&self, m: Message) -> Vec<Message> {
        self.hub.handle_message(m, &self.me, self.at())
    }

    fn start(&self, id: Uuid) -> Vec<Message> {
        self.msg(Message::Start { job_id: id })
    }

    fn written_since(&self, from: usize) -> Vec<String> {
        self.rsh.log[from..].to_vec()
    }
}

fn id() -> Uuid {
    Uuid::from_u128(7)
}

fn status_of(rig: &Rig) -> Message {
    rig.hub.status()
}

#[test]
fn s1_c27_without_the_adapter_a_job_is_not_for_the_controller_and_no_byte_goes_out() {
    let mut rig = rig(false);
    let before = rig.rsh.log.len();
    // The session asks this gate before the job machine (`on_logged_in`).
    let answer = rig
        .hub
        .stop_only_answer(&Message::Start { job_id: id() }, rig.at())
        .unwrap();
    let Message::Error { code, message } = &answer else {
        panic!("{answer:?}")
    };
    assert_eq!(*code, ErrorCode::NotForController);
    assert_eq!(message, "Jobs need the Curvyo adapter on the LinuxCNC host");
    for m in [Message::Home, Message::JogStop, Message::Unlock] {
        let a = rig.hub.stop_only_answer(&m, rig.at()).unwrap();
        assert!(
            matches!(&a, Message::Error { code: ErrorCode::NotForController, message } if message == "Not for LinuxCNC yet"),
            "{a:?}"
        );
    }
    rig.run_for(300);
    assert!(
        rig.written_since(before)
            .iter()
            .all(|l| l.starts_with("get ")),
        "{:?}",
        rig.written_since(before)
    );
}

#[test]
fn s1_c27_the_polls_never_ask_for_the_spindle_and_the_link_says_verbose_once() {
    let rig = rig(true);
    assert!(
        rig.rsh.log.iter().all(|l| !l.contains("spindle")),
        "{:?}",
        rig.rsh.log
    );
    assert_eq!(
        rig.rsh
            .log
            .iter()
            .filter(|l| *l == "set verbose on")
            .count(),
        1
    );
    assert!(rig.rsh.log.iter().any(|l| l == "get rel_act_pos"));
    assert!(rig.rsh.log.iter().any(|l| l == "get joint_homed 2"));
}

#[test]
fn s1_c30_start_verifies_then_runs_the_file_it_wrote() {
    let mut rig = rig(true);
    rig.send(id(), JOB);
    let from = rig.rsh.log.len();
    assert_eq!(rig.start(id()).len(), 0, "no direct answer");
    rig.run_for(1_000);
    let sent: Vec<String> = rig
        .written_since(from)
        .into_iter()
        .filter(|l| {
            !l.starts_with("get program_") && l != "get abs_act_pos" && l != "get rel_act_pos"
        })
        .collect();
    let path = rig.rsh.opened.clone().expect("set open sent");
    assert!(std::path::Path::new(&path).is_absolute(), "{path}");
    // The file is on disk with the job's text, before the open.
    assert_eq!(std::fs::read_to_string(&path).unwrap(), JOB);
    let pos = |needle: &str| sent.iter().position(|l| l.starts_with(needle)).unwrap();
    assert!(pos("get estop") < pos("set mode auto"), "{sent:?}");
    assert!(pos("set mode auto") < pos("set open"), "{sent:?}");
    assert!(pos("set open") < pos("set run"), "{sent:?}");
    let between = &sent[pos("set open")..pos("set run")];
    assert!(between.iter().any(|l| l == "get error"), "{sent:?}");
    assert!(between.iter().any(|l| l == "get program"), "{sent:?}");
    assert!(
        sent.iter()
            .all(|l| !l.contains("machine on") && !l.contains("estop off")),
        "{sent:?}"
    );
    assert_eq!(rig.hub.state(), State::Running);
    // Progress: LinuxCNC runs line 4; three lines are done.
    rig.rsh.line = 4;
    rig.run_for(600);
    let Message::Status { job: Some(job), .. } = status_of(&rig) else {
        panic!()
    };
    assert_eq!(job.line, 3, "lines done is the executing line minus one");
}

#[test]
fn s1_c30_a_program_that_is_not_ours_is_never_run() {
    let mut rig = rig(true);
    rig.send(id(), JOB);
    rig.rsh.program_says = Some("/elsewhere/other.ngc".into());
    let from = rig.rsh.log.len();
    rig.start(id());
    rig.run_for(1_000);
    assert!(rig.written_since(from).iter().all(|l| l != "set run"));
    assert_eq!(rig.hub.state(), State::Ready);
}

#[test]
fn s1_c30_an_error_after_the_open_is_never_run_either() {
    let mut rig = rig(true);
    rig.send(id(), JOB);
    rig.rsh.open_error = Some("bad file".into());
    rig.start(id());
    rig.run_for(1_500);
    assert!(
        rig.rsh.log.iter().all(|l| l != "set run"),
        "{:?}",
        rig.rsh.log
    );
    assert_eq!(rig.hub.state(), State::Ready);
}

#[test]
fn s1_c30_the_run_ends_done_when_idle_follows_a_run_with_no_error() {
    let mut rig = rig(true);
    rig.send(id(), JOB);
    rig.start(id());
    rig.run_for(1_000);
    rig.rsh.line = 7;
    rig.run_for(600);
    rig.rsh.status = "IDLE";
    rig.run_for(1_000);
    assert!(
        matches!(rig.hub.state(), State::Done { .. }),
        "{:?}",
        rig.hub.state()
    );
    let log = std::fs::read_to_string(curvyo_connector_io::machine_dir::path_of(
        rig.dir.path(),
        "jobs.log",
    ))
    .unwrap();
    assert!(log.contains("Completed"), "{log}");
}

#[test]
fn s1_c30_an_error_at_the_end_is_an_interrupted_job() {
    let mut rig = rig(true);
    rig.send(id(), JOB);
    rig.start(id());
    rig.run_for(1_000);
    rig.rsh.line = 3;
    rig.run_for(600);
    rig.rsh.errors.push_back("Z axis limit".into());
    rig.rsh.status = "IDLE";
    rig.run_for(1_000);
    let log = std::fs::read_to_string(curvyo_connector_io::machine_dir::path_of(
        rig.dir.path(),
        "jobs.log",
    ))
    .unwrap();
    assert!(!log.contains("Completed"), "{log}");
    assert!(log.to_lowercase().contains("z axis limit"), "{log}");
}

#[test]
fn s1_c30_an_estop_during_the_run_is_an_alarm_not_done() {
    let mut rig = rig(true);
    rig.send(id(), JOB);
    rig.start(id());
    rig.run_for(1_000);
    rig.rsh.line = 3;
    rig.run_for(600);
    rig.rsh.estop = true;
    rig.rsh.status = "IDLE";
    rig.run_for(1_000);
    assert_eq!(rig.hub.state(), State::Alarm);
    let Message::Status { alarm, .. } = status_of(&rig) else {
        panic!()
    };
    assert_eq!(alarm.as_deref(), Some("E-stop"));
}

#[test]
fn s1_c32_pause_resume_and_stop_reach_the_machine_and_are_confirmed_by_what_it_reports() {
    let mut rig = rig(true);
    rig.send(id(), JOB);
    rig.start(id());
    rig.run_for(1_000);
    rig.rsh.line = 4;
    rig.run_for(600);
    let from = rig.rsh.log.len();
    rig.msg(Message::Pause);
    rig.run_for(600);
    assert!(rig.written_since(from).iter().any(|l| l == "set pause"));
    assert_eq!(rig.hub.state(), State::Paused);
    let from = rig.rsh.log.len();
    rig.msg(Message::Resume { skip_addons: false });
    rig.run_for(600);
    assert!(rig.written_since(from).iter().any(|l| l == "set resume"));
    assert_eq!(rig.hub.state(), State::Running);
    let from = rig.rsh.log.len();
    rig.msg(Message::Stop);
    rig.run_for(1_000);
    assert!(rig.written_since(from).iter().any(|l| l == "set abort"));
    assert_ne!(rig.hub.state(), State::Running);
    assert!(
        rig.rsh
            .log
            .iter()
            .all(|l| !l.contains("machine on") && !l.contains("estop off"))
    );
}

#[test]
fn s1_c32_stop_of_a_held_job_discards_it_and_aborts_a_program_somebody_else_started() {
    let mut rig = rig(true);
    rig.send(id(), JOB);
    rig.run_for(300);
    assert_eq!(rig.hub.state(), State::Ready);
    let from = rig.rsh.log.len();
    rig.msg(Message::Stop);
    rig.run_for(600);
    assert!(
        rig.written_since(from).iter().any(|l| l == "set abort"),
        "{:?}",
        rig.written_since(from)
    );
    assert_eq!(rig.hub.state(), State::Idle);
}

#[test]
fn s1_c31_the_tool_change_wait_is_a_pause_with_its_reason_and_resume_is_refused() {
    let mut rig = rig(true);
    rig.send(id(), JOB);
    rig.start(id());
    rig.run_for(1_000);
    rig.rsh.line = 4;
    rig.run_for(600);
    assert!(rig.hub.wants_pin());
    rig.hub.pin_sample(Some(true), rig.at());
    // A pin that is TRUE for an instant is the stock HAL loop's answer, not a wait.
    assert_eq!(rig.hub.state(), State::Running);
    rig.run_for(1_100);
    rig.hub.pin_sample(Some(true), rig.at());
    assert_eq!(rig.hub.state(), State::Paused);
    let Message::Status { wait, .. } = status_of(&rig) else {
        panic!()
    };
    assert_eq!(wait, Some(Wait::ToolChange));
    let a = rig.msg(Message::Resume { skip_addons: false });
    assert!(
        matches!(&a[0], Message::Error { code: ErrorCode::WrongState, message } if message == "Confirm the tool change at the controller"),
        "{a:?}"
    );
    // Nothing was written for Resume or Pause during the wait.
    assert!(rig.rsh.log.iter().all(|l| l != "set resume"));
    rig.hub.pin_sample(Some(false), rig.at());
    assert_eq!(rig.hub.state(), State::Running);
    let Message::Status { wait, .. } = status_of(&rig) else {
        panic!()
    };
    assert_eq!(wait, None);
}

#[test]
fn s1_c31_the_wait_names_the_line_of_the_m6_not_the_line_before_it() {
    // The simulator reported line 4 while `T2 M6` was line 6 (the tester's run: 14 and 19).
    let mut rig = rig(true);
    rig.send(
        id(),
        "G21\nG90\nG0 X0 Y0 Z5\nG1 X1 F300\nG1 X2\nT2 M6\nG1 X3\nM2\n",
    );
    rig.start(id());
    rig.run_for(1_000);
    rig.rsh.line = 4;
    rig.run_for(600);
    rig.hub.pin_sample(Some(true), rig.at());
    rig.run_for(1_100);
    rig.hub.pin_sample(Some(true), rig.at());
    assert_eq!(rig.hub.state(), State::Paused);
    let Message::Status { job: Some(job), .. } = status_of(&rig) else {
        panic!()
    };
    assert_eq!(
        job.line, 5,
        "the shown line is the one after the lines done: 6"
    );
    // The reports of the wait keep it there.
    rig.run_for(600);
    let Message::Status { job: Some(job), .. } = status_of(&rig) else {
        panic!()
    };
    assert_eq!(job.line, 5);
    // A Stop inside the wait leaves the job interrupted where the wait stood (lines done, as for any
    // stop), no longer inside the canned cycle the controller's reported line was in.
    rig.msg(Message::Stop);
    rig.run_for(1_000);
    let Message::JobList { waiting, .. } = rig.hub.job_list() else {
        panic!()
    };
    assert_eq!(waiting[0].interrupted_at, Some(5), "{waiting:?}");
}

#[test]
fn s1_c31_without_halcmd_the_run_is_plain_running() {
    let mut rig = rig(true);
    rig.send(id(), JOB);
    rig.start(id());
    rig.run_for(1_600);
    rig.hub.pin_sample(None, rig.at());
    assert_eq!(rig.hub.state(), State::Running);
}

#[test]
fn s1_c42_a_start_on_a_machine_that_is_off_is_wrong_state_and_sends_no_set() {
    let mut rig = rig(true);
    rig.send(id(), JOB);
    rig.rsh.machine = false;
    rig.run_for(1_200);
    let from = rig.rsh.log.len();
    let a = rig.start(id());
    assert!(
        matches!(&a[0], Message::Error { code: ErrorCode::WrongState, message } if message == "LinuxCNC is off"),
        "{a:?}"
    );
    rig.run_for(600);
    assert!(
        rig.written_since(from)
            .iter()
            .all(|l| l.starts_with("get ")),
        "{:?}",
        rig.written_since(from)
    );
    assert_eq!(rig.hub.state(), State::Ready);
}

#[test]
fn s1_c42_a_start_while_another_session_runs_a_program_is_wrong_state_and_sends_no_set() {
    let mut rig = rig(true);
    rig.send(id(), JOB);
    rig.rsh.status = "RUNNING";
    rig.run_for(1_200);
    let from = rig.rsh.log.len();
    let a = rig.start(id());
    assert!(
        matches!(&a[0], Message::Error { code: ErrorCode::WrongState, message } if message == "A program is running"),
        "{a:?}"
    );
    rig.run_for(600);
    assert!(
        rig.written_since(from)
            .iter()
            .all(|l| l.starts_with("get ")),
        "{:?}",
        rig.written_since(from)
    );
    assert_eq!(rig.hub.state(), State::Ready);
}

#[test]
fn s1_c42_a_nak_means_no_control_and_the_next_start_enables_again() {
    let mut rig = rig(true);
    rig.send(id(), JOB);
    rig.rsh.nak = Some("mode");
    rig.start(id());
    rig.run_for(1_000);
    assert_eq!(rig.hub.state(), State::Ready);
    let Message::Status { detail, .. } = status_of(&rig) else {
        panic!()
    };
    let detail = detail.unwrap_or_default();
    assert!(detail.contains("No control of LinuxCNC"), "{detail}");
    rig.rsh.nak = None;
    let from = rig.rsh.log.len();
    rig.start(id());
    rig.run_for(1_000);
    let sent = rig.written_since(from);
    let enable = sent
        .iter()
        .position(|l| l == "set enable EMCTOO")
        .expect("enable again");
    let mode = sent.iter().position(|l| l == "set mode auto").unwrap();
    assert!(enable < mode, "{sent:?}");
    assert_eq!(rig.hub.state(), State::Running);
}

#[test]
fn s1_c30_a_link_lost_mid_run_ends_the_job_interrupted() {
    let mut rig = rig(true);
    rig.send(id(), JOB);
    rig.start(id());
    rig.run_for(1_000);
    rig.rsh.line = 4;
    rig.run_for(600);
    rig.hub.lose("127.0.0.1:5007", "gone".into(), rig.at());
    assert_ne!(rig.hub.state(), State::Running);
    let log = std::fs::read_to_string(curvyo_connector_io::machine_dir::path_of(
        rig.dir.path(),
        "jobs.log",
    ))
    .unwrap();
    assert!(!log.contains("Completed"), "{log}");
}

fn not_for_linuxcnc(answer: Option<&Message>, what: &str) {
    assert!(
        matches!(answer, Some(Message::Error { code: ErrorCode::NotForController, message }) if message == "Not for LinuxCNC yet"),
        "{what}: {answer:?}"
    );
}

#[test]
fn s1_c27_every_motion_point_and_plan_message_is_not_for_linuxcnc_and_a_change_plan_too() {
    let rig = rig(true);
    let plan = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../curvyo-connector-core/tests/fixtures/messages/submit_change_plan.json"
    ))
    .unwrap();
    let plan = curvyo_connector_core::decode(&plan).unwrap();
    let messages = [
        ("SubmitChangePlan", plan),
        ("Home", Message::Home),
        ("JogStop", Message::JogStop),
        ("JogKeep", Message::JogKeep),
        ("Unlock", Message::Unlock),
        ("ReadPoints", Message::ReadPoints),
        (
            "FireTest",
            Message::FireTest {
                s: 10,
                dwell_ms: 100,
            },
        ),
        ("MovePath", Message::MovePath { legs: Vec::new() }),
    ];
    let before = rig.rsh.log.len();
    for (what, message) in messages {
        not_for_linuxcnc(rig.hub.stop_only_answer(&message, rig.at()).as_ref(), what);
    }
    assert_eq!(rig.written_since(before), Vec::<String>::new());
}

#[test]
fn s1_c27_without_the_adapter_the_hubs_own_gate_refuses_a_job_too() {
    let rig = rig(false);
    let text = "G21\nM2\n";
    let a = rig.msg(Message::SubmitJob {
        job_id: id(),
        name: "mill.gcode".into(),
        kind: JobKind::Job,
        dialect: Dialect::Gcode,
        mode: Some(JobMode::Spindle),
        bytes: text.len() as u64,
        sha256: sha(text),
        step_um: None,
        tools: Vec::new(),
        looped: false,
        replaces: None,
    });
    assert!(
        a.iter().any(|m| matches!(m, Message::Error { code: ErrorCode::NotForController, message } if message == "Jobs need the Curvyo adapter on the LinuxCNC host")),
        "{a:?}"
    );
    assert_eq!(status_state(&rig), State::Idle);
}

fn status_state(rig: &Rig) -> State {
    match rig.hub.status() {
        Message::Status { state, .. } => state,
        other => panic!("{other:?}"),
    }
}
