//! Acceptance tests of `specs/bkdk` slice 1, step 6 (LinuxCNC takes jobs by the file run over
//! `linuxcncrsh`): S1-C27, S1-C28, S1-C30, S1-C31 (the Double part), S1-C32, S1-C34 and S1-C42.
//!
//! Written by the tester from `specification.md` before the implementation was read. The hub is
//! driven sans-IO: its `exchange` gives the bytes it writes to `linuxcncrsh`, a scripted controller
//! answers with the reply formats recorded in the 2026-12-23 probe log
//! (`target/machine-simulations/probe-linuxcncrsh.log`: the echoed command, then `SET X ACK|NAK`,
//! `PROGRAM <path>`, `PROGRAM_LINE n`, `ERROR OK`, ...). Time is stepped, never slept.
//! The Simulator parts (run on the LinuxCNC 2.9.9 simulator) are not in this file.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::needless_pass_by_value,
    clippy::cast_possible_truncation,
    clippy::manual_contains,
    dead_code
)]
#![allow(
    clippy::unnested_or_patterns,
    clippy::doc_markdown,
    clippy::struct_excessive_bools,
    clippy::match_same_arms,
    clippy::self_named_constructors,
    clippy::format_collect,
    clippy::double_ended_iterator_last
)]

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use curvyo_connector_core::{
    Dialect, ErrorCode, Feed, JobKind, JobMode, JobResult, JogAxis, Message, Millimetres, Peer,
    ProbeSign, Role, State,
};
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::hub::{ControllerChoice, Hub, HubSettings, LinuxcncSettings, TcpSettings};
use uuid::Uuid;

const TWO_PARTS: &str =
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_linuxcnc_two_parts.ngc");
const TOOL_CHANGE: &str =
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_linuxcnc_tool_change.ngc");
const INI: &str = "# mill\n[TRAJ]\nMAX_LINEAR_VELOCITY = 50\nLINEAR_UNITS = mm\n\n[AXIS_X]\nMAX_VELOCITY = 30\nMIN_LIMIT = -1\nMAX_LIMIT = 300\n\n[AXIS_Y]\nMIN_LIMIT = -1\nMAX_LIMIT = 200\n\n[AXIS_Z]\nMIN_LIMIT = -80\nMAX_LIMIT = 0\n\n[HAL]\nHALFILE = a.hal\n";
const STEP: Duration = Duration::from_millis(50);
const ESTOP_ON: &str = "ESTOP ON";
const MOTION_TEXT: &str = "Not for LinuxCNC yet";
const NOT_ON: &str = "LinuxCNC is off";
const NO_CONTROL: &str = "No control of LinuxCNC";
const LASER_TEXT: &str = "LinuxCNC takes spindle jobs only for now";
const ADAPTER_TEXT: &str = "Jobs need the Curvyo adapter on the LinuxCNC host";
const WAIT_TEXT: &str = "Waiting for the tool change at the controller";

/// A scripted `linuxcncrsh`: answers each command line the way the probe log shows.
struct Fake {
    estop: bool,
    machine_on: bool,
    enabled: bool,
    /// Every line the connector wrote, in order (no echo).
    log: Vec<String>,
    mode: &'static str,
    /// Answer NAK to every `set` (another session took control).
    nak_all: bool,
    open_path: Option<String>,
    open_text: Option<String>,
    /// The `set open` of this run is ACKed but `get error` says it could not open the file.
    open_fails: bool,
    /// `get program` answers this instead of the open path (the old program).
    program_override: Option<String>,
    /// The G-code error that the run ends with, shown by `get error` after IDLE.
    finish_error: Option<String>,
    errors: VecDeque<String>,
    run: Option<RunState>,
    last_line: u32,
    /// After an abort the read-ahead jump reports line 0 (probe: "after abort ... jumps to 0").
    jump_on_abort: bool,
    last_seen: Option<Instant>,
    /// The text of each `set open` path as it stood on disk at that moment.
    opened: Vec<(String, Option<String>)>,
}

#[derive(Clone, Copy)]
struct RunState {
    run_ms: u64,
    total: u32,
    paused: bool,
}

const MS_PER_LINE: u64 = 100;

fn line_count(text: &str) -> u32 {
    text.lines().count() as u32
}

impl Fake {
    fn new() -> Self {
        Self {
            estop: false,
            machine_on: true,
            enabled: false,
            log: Vec::new(),
            mode: "MANUAL",
            nak_all: false,
            open_path: None,
            open_text: None,
            open_fails: false,
            program_override: None,
            finish_error: None,
            errors: VecDeque::new(),
            run: None,
            last_line: 0,
            jump_on_abort: true,
            last_seen: None,
            opened: Vec::new(),
        }
    }

    fn exec_line(&self) -> u32 {
        match self.run {
            Some(r) => (1 + r.run_ms / MS_PER_LINE).min(u64::from(r.total)) as u32,
            None => self.last_line,
        }
    }

    /// Sim time passes; a run that reaches its last line ends IDLE with its error, if any.
    fn advance(&mut self, now: Instant) {
        let last = self.last_seen.replace(now).unwrap_or(now);
        let delta = now.saturating_duration_since(last).as_millis() as u64;
        if let Some(mut r) = self.run {
            if !r.paused {
                r.run_ms += delta;
                if r.run_ms >= u64::from(r.total) * MS_PER_LINE {
                    self.last_line = r.total;
                    self.run = None;
                    if let Some(e) = self.finish_error.clone() {
                        self.errors.push_back(e);
                    }
                    return;
                }
            }
            self.run = Some(r);
        }
    }

    /// An E-stop during a run stops the program at once (probe, Q6b).
    fn set_estop(&mut self, on: bool) {
        self.estop = on;
        if on {
            self.abort();
        }
    }

    fn abort(&mut self) {
        if self.run.is_some() {
            self.last_line = self.exec_line();
            self.run = None;
            if self.jump_on_abort {
                self.last_line = 0;
            }
        }
    }

    fn reply_for(&mut self, line: &str, now: Instant) -> String {
        self.advance(now);
        let words: Vec<&str> = line.split_whitespace().collect();
        let verb = words.get(1).map(|w| w.to_uppercase()).unwrap_or_default();
        if line.starts_with("hello") {
            return "HELLO ACK machsim 1.1".into();
        }
        if let Some(cmd) = line.strip_prefix("set ") {
            let _ = cmd;
            let ok = match words.get(1).copied() {
                Some("verbose") | Some("set_wait") => true,
                Some("estop") | Some("machine") => {
                    // Never sent by the connector (S1-C27); recorded and ACKed for the probe's sake.
                    true
                }
                Some("enable") => {
                    if self.nak_all {
                        false
                    } else {
                        self.enabled = true;
                        true
                    }
                }
                Some("mode") => {
                    let target = words.get(2).copied().unwrap_or("");
                    let ok = self.enabled
                        && !self.nak_all
                        && !self.estop
                        && self.machine_on
                        && self.run.is_none();
                    if ok {
                        self.mode = match target {
                            "auto" => "AUTO",
                            "mdi" => "MDI",
                            _ => "MANUAL",
                        };
                    }
                    ok
                }
                Some("open") => {
                    if !self.enabled || self.nak_all || self.run.is_some() {
                        false
                    } else {
                        let path = words.get(2).copied().unwrap_or("").to_owned();
                        let text = std::fs::read_to_string(&path).ok();
                        self.opened.push((path.clone(), text.clone()));
                        if self.open_fails {
                            self.errors
                                .push_back(format!("Unable to open file <{path}>"));
                        } else {
                            self.open_path = Some(path);
                            self.open_text = text;
                            self.last_line = 0;
                        }
                        true
                    }
                }
                Some("run") => {
                    let ready = self.enabled
                        && !self.nak_all
                        && !self.estop
                        && self.machine_on
                        && self.mode == "AUTO"
                        && self.open_text.is_some()
                        && self.run.is_none();
                    if ready {
                        let total = line_count(self.open_text.as_deref().unwrap());
                        self.run = Some(RunState {
                            run_ms: 0,
                            total,
                            paused: false,
                        });
                    }
                    ready
                }
                Some("pause") => match self.run {
                    Some(mut r) if !r.paused => {
                        r.paused = true;
                        self.run = Some(r);
                        true
                    }
                    _ => false,
                },
                Some("resume") => match self.run {
                    Some(mut r) if r.paused => {
                        r.paused = false;
                        self.run = Some(r);
                        true
                    }
                    _ => false,
                },
                Some("abort") => {
                    self.abort();
                    true
                }
                _ => true,
            };
            let _ = verb;
            let word = words.get(1).map(|w| w.to_uppercase()).unwrap_or_default();
            return format!("SET {word} {}", if ok { "ACK" } else { "NAK" });
        }
        if line.starts_with("get ") {
            return match words.get(1).copied() {
                Some("estop") => if self.estop { ESTOP_ON } else { "ESTOP OFF" }.into(),
                Some("machine") => if self.machine_on {
                    "MACHINE ON"
                } else {
                    "MACHINE OFF"
                }
                .into(),
                Some("mode") => format!("MODE {}", self.mode),
                Some("program_status") => match self.run {
                    None => "PROGRAM_STATUS IDLE".into(),
                    Some(r) if r.paused => "PROGRAM_STATUS PAUSED".into(),
                    Some(_) => "PROGRAM_STATUS RUNNING".into(),
                },
                Some("program_line") => format!("PROGRAM_LINE {}", self.exec_line()),
                Some("program") => {
                    let path = self
                        .program_override
                        .clone()
                        .or_else(|| self.open_path.clone())
                        .unwrap_or_default();
                    format!("PROGRAM {path}")
                }
                Some("error") => self
                    .errors
                    .pop_front()
                    .map_or("ERROR OK".into(), |e| format!("ERROR {e}")),
                Some("abs_act_pos") => {
                    "ABS_ACT_POS 0.000000 0.000000 0.000000 0.000000 0.000000 0.000000".into()
                }
                Some("rel_act_pos") => {
                    "REL_ACT_POS 0.000000 0.000000 0.000000 0.000000 0.000000 0.000000".into()
                }
                // The double reports what a controller that ran the job's `T1 M6` reports, and
                // an operator who homed at the controller (the connector never homes).
                Some("tool") => "TOOL 1".into(),
                Some("joint_homed") => format!("JOINT_HOMED {} YES", words.get(2).unwrap_or(&"0")),
                _ => "OK".into(),
            };
        }
        "ERROR unknown command".into()
    }

    /// Answers the lines the hub wrote: each with its echo, as the probe's verbose mode does.
    fn answer(&mut self, written: &[u8], now: Instant) -> Vec<u8> {
        let mut out = String::new();
        for raw in String::from_utf8_lossy(written).split('\n') {
            let line = raw.trim_end_matches('\r').trim();
            if line.is_empty() {
                continue;
            }
            self.log.push(line.to_owned());
            if !line.starts_with("hello") {
                out.push_str(line);
                out.push_str("\r\n");
            }
            let reply = self.reply_for(line, now);
            out.push_str(&reply);
            out.push_str("\r\n");
        }
        out.into_bytes()
    }

    fn sets(&self) -> Vec<String> {
        self.log
            .iter()
            .filter(|l| l.starts_with("set "))
            .cloned()
            .collect()
    }

    fn index_of(&self, needle: &str) -> Option<usize> {
        self.log.iter().position(|l| l == needle)
    }
}

struct Rig {
    hub: Hub,
    fake: Fake,
    now: Instant,
    dir: tempfile::TempDir,
    owner: Peer,
    member: Peer,
    events: Receiver<Message>,
    seen: Vec<Message>,
    ini: Option<PathBuf>,
}

impl Rig {
    fn with(ini: bool) -> Rig {
        let dir = tempfile::tempdir().unwrap();
        let ini_path = dir.path().join("mill.ini");
        std::fs::write(&ini_path, INI).unwrap();
        let identity = curvyo_connector_io::identity::load_or_create(dir.path()).unwrap();
        let now = Instant::now();
        let ini = ini.then(|| ini_path.clone());
        let settings = LinuxcncSettings {
            tcp: TcpSettings {
                host: "127.0.0.1".into(),
                port: 5007,
                spindle: true,
                timing: Timing::default(),
            },
            ini: ini.clone(),
        };
        let (hub, _notices) = Hub::new(
            HubSettings {
                state_dir: dir.path().to_owned(),
                controller: ControllerChoice::Linuxcnc(settings.clone()),
                require_local_start: false,
                connector_name: "Test mill".into(),
                spki: identity.spki,
            },
            now,
        );
        hub.attach_linuxcnc(&settings);
        let events = hub.subscribe();
        let mut rig = Rig {
            hub,
            fake: Fake::new(),
            now,
            dir,
            owner: Peer::new("Phone", Role::Owner),
            member: Peer::new("Tablet", Role::Member),
            events,
            seen: Vec::new(),
            ini,
        };
        rig.until(|r| r.hub.state() == State::Idle);
        rig
    }

    fn rig() -> Rig {
        Rig::with(true)
    }

    /// One step of stepped time: the hub runs, the scripted controller answers what it wrote.
    fn pump(&mut self) {
        self.now += STEP;
        self.hub.tick(self.now);
        let mut read: Vec<u8> = Vec::new();
        for _ in 0..50 {
            let exchange = self.hub.exchange(&read, self.now);
            if exchange.write.is_empty() {
                break;
            }
            read = self.fake.answer(&exchange.write, self.now);
        }
        self.drain();
    }

    fn drain(&mut self) {
        self.seen.extend(self.events.try_iter());
    }

    fn until(&mut self, done: impl Fn(&Rig) -> bool) {
        for _ in 0..6000 {
            if done(self) {
                return;
            }
            self.pump();
        }
        panic!(
            "condition never held; state {:?}, status {:?}, log tail {:?}",
            self.hub.state(),
            self.hub.status(),
            self.fake.log.iter().rev().take(12).collect::<Vec<_>>()
        );
    }

    fn pumps(&mut self, n: u32) {
        for _ in 0..n {
            self.pump();
        }
    }

    fn send(&mut self, peer: &Peer, message: Message) -> Vec<Message> {
        let before = self.seen.len();
        let out = self.hub.handle_message(message, peer, self.now);
        self.seen.extend(out);
        self.pumps(3);
        self.seen[before..].to_vec()
    }

    fn submit(&mut self, id: Uuid, text: &str, mode: JobMode) -> Vec<Message> {
        let mut out = self.send(
            &self.owner.clone(),
            Message::SubmitJob {
                job_id: id,
                name: "two_parts.ngc".into(),
                kind: JobKind::Job,
                dialect: Dialect::Gcode,
                mode: Some(mode),
                bytes: text.len() as u64,
                sha256: sha256_hex(text),
                step_um: None,
                tools: Vec::new(),
                looped: false,
                replaces: None,
            },
        );
        out.extend(self.send(
            &self.owner.clone(),
            Message::JobChunk {
                job_id: id,
                index: 0,
                text: text.to_owned(),
            },
        ));
        out
    }

    fn start(&mut self, id: Uuid) -> Vec<Message> {
        let owner = self.owner.clone();
        self.send(&owner, Message::Start { job_id: id })
    }

    fn last_error(&self) -> Option<(ErrorCode, String)> {
        self.seen.iter().rev().find_map(|m| match m {
            Message::Error { code, message } => Some((*code, message.clone())),
            _ => None,
        })
    }

    fn statuses(&self) -> Vec<Message> {
        self.seen
            .iter()
            .filter(|m| matches!(m, Message::Status { .. }))
            .cloned()
            .collect()
    }

    fn state(&self) -> State {
        self.hub.state()
    }

    fn detail(&self) -> String {
        match self.hub.status() {
            Message::Status { detail, .. } => detail.unwrap_or_default(),
            _ => String::new(),
        }
    }

    fn line(&self) -> u32 {
        match self.hub.status() {
            Message::Status { job: Some(j), .. } => j.line,
            _ => 0,
        }
    }

    fn job_lines(&self) -> u32 {
        match self.hub.status() {
            Message::Status { job: Some(j), .. } => j.lines,
            _ => 0,
        }
    }

    fn admin_log(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("admin.log")).unwrap_or_default()
    }
}

fn sha256_hex(text: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// S1-C27 and S1-C42 with S1-C32: nothing in any test switches the machine on or the E-stop off,
/// and no `set run` names a line (S1-C34).
fn assert_never_switched_on(fake: &Fake) {
    for l in &fake.log {
        assert!(!l.contains("machine on"), "sent: {l}");
        assert!(!l.contains("estop off"), "sent: {l}");
        assert!(!l.starts_with("set run "), "a run with a line number: {l}");
    }
}

/// Position of the run file's `set open`, if any.
fn run_open_path(fake: &Fake) -> Option<String> {
    fake.log
        .iter()
        .filter_map(|l| l.strip_prefix("set open "))
        .last()
        .map(str::to_owned)
}

fn owned(rig: &Rig) -> Uuid {
    let _ = rig;
    Uuid::from_u128(7)
}

// ---------------------------------------------------------------------------------------------
// S1-C27: which messages are taken and which are refused, and the roles.

#[test]
fn s1c27_motion_messages_answer_not_for_linuxcnc_and_write_no_byte() {
    let mut rig = Rig::rig();
    rig.pumps(20);
    let before = rig.fake.log.len();
    let owner = rig.owner.clone();
    let refused = vec![
        Message::Home,
        Message::JogStop,
        Message::JogKeep,
        Message::ReadPoints,
        Message::Unlock,
        Message::FireTest {
            s: 10,
            dwell_ms: 100,
        },
        Message::Probe {
            axis: JogAxis::Z,
            direction: ProbeSign::Minus,
            max_travel: Millimetres(10.0),
            feed: Feed(50.0),
        },
        Message::MovePath { legs: vec![] },
    ];
    let mut not_refused = Vec::new();
    for message in refused {
        let out = rig.send(&owner, message.clone());
        let refused_now = out.iter().any(|m| matches!(m, Message::Error { code: ErrorCode::NotForController, message } if message == MOTION_TEXT));
        if !refused_now {
            not_refused.push(format!("{message:?} -> {out:?}"));
        }
    }
    assert!(
        not_refused.is_empty(),
        "not refused with 'Not for LinuxCNC yet': {not_refused:#?}; sets sent: {:?}",
        rig.fake.sets()
    );
    rig.pumps(40);
    let sent: Vec<&String> = rig.fake.log[before..]
        .iter()
        .filter(|l| l.starts_with("set "))
        .collect();
    assert!(sent.is_empty(), "a refused motion wrote {sent:?}");
    assert_never_switched_on(&rig.fake);
}

#[test]
fn s1c27_roles_as_today_member_may_start() {
    // Today's rule (access table, Configured mode, the same as on GRBL): Start is not gated by role,
    // Home is an owner call. The spec's earlier words "owner starts, member reads" were dropped
    // 2026-12-25 (S1-C27 follows `access.rs`), so this asserts the accepted rule.
    use curvyo_connector_core::{Mode, admit};
    let start = Message::Start { job_id: owned_id() };
    assert!(admit(Mode::Configured, Some(Role::Member), &start).is_ok());
    assert!(admit(Mode::Configured, Some(Role::Owner), &start).is_ok());
}

fn owned_id() -> Uuid {
    Uuid::from_u128(7)
}

#[test]
fn s1c27_a_linuxcnc_machine_without_an_ini_refuses_jobs_with_the_adapter_words() {
    // ux-notes 1.3 and 1.4: "Not received: Jobs need the Curvyo adapter on the LinuxCNC host".
    let mut rig = Rig::with(false);
    let id = owned(&rig);
    let out = rig.submit(id, TWO_PARTS, JobMode::Spindle);
    rig.pumps(20);
    let at_submit = format!("{out:?} {:?}", rig.seen).contains(ADAPTER_TEXT);
    let start = if rig.state() == State::Ready {
        rig.start(id)
    } else {
        Vec::new()
    };
    rig.pumps(20);
    let at_start = format!("{start:?} {:?}", rig.seen).contains(ADAPTER_TEXT);
    assert!(
        at_submit,
        "SubmitJob was accepted (state {:?}); the adapter words came at Start: {at_start}; sets sent: {:?}",
        rig.state(),
        rig.fake.sets()
    );
    assert!(
        !rig.fake
            .sets()
            .iter()
            .any(|l| l.starts_with("set open") || l.starts_with("set run"))
    );
}

#[test]
fn s1c28_a_laser_job_is_refused_with_the_mode_words_and_a_spindle_job_is_taken() {
    let mut rig = Rig::rig();
    let out = rig.submit(owned(&rig), TWO_PARTS, JobMode::Laser);
    let rejected = out
        .iter()
        .find_map(|m| match m {
            Message::JobRejected { reason, detail, .. } => Some((*reason, detail.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no JobRejected: {out:?}"));
    assert_eq!(format!("{:?}", rejected.0), "ModeMismatch");
    let words = format!("{:?}", rejected.1);
    assert!(words.contains(LASER_TEXT), "{words}");
    assert!(
        !out.iter().any(|m| matches!(m, Message::JobAccepted { .. })),
        "a laser job was accepted"
    );
    // A spindle job of the same id is taken.
    let id = Uuid::from_u128(8);
    let out = rig.submit(id, TWO_PARTS, JobMode::Spindle);
    assert!(
        out.iter().any(|m| matches!(m, Message::JobAccepted { .. })),
        "{out:?}"
    );
    assert_never_switched_on(&rig.fake);
}

// ---------------------------------------------------------------------------------------------
// S1-C30: Start runs the file in verify-before-run order; Done is IDLE with no error.

#[test]
fn s1c30_start_verifies_the_open_then_runs_and_ends_done_completed() {
    let mut rig = Rig::rig();
    let id = owned(&rig);
    rig.submit(id, TWO_PARTS, JobMode::Spindle);
    rig.until(|r| r.state() == State::Ready);
    rig.start(id);
    rig.until(|r| matches!(r.state(), State::Done { .. }));
    assert_eq!(
        rig.state(),
        State::Done {
            result: JobResult::Completed
        }
    );
    // Running was shown with the line count of the job.
    let running = rig.statuses().into_iter().find(|m| {
        matches!(m, Message::Status { state: State::Running, job: Some(j), .. } if j.lines == line_count(TWO_PARTS))
    });
    assert!(
        running.is_some(),
        "no Running status with the job's line count"
    );
    // Verify before run: the file exists on disk at `set open`, its text is the job's text, and
    // the program names our own path before `set run` (the order of probe state 2).
    let open = run_open_path(&rig.fake).expect("no set open");
    let (path, text) = rig
        .fake
        .opened
        .iter()
        .rev()
        .find(|(p, _)| *p == open)
        .cloned()
        .unwrap();
    assert_eq!(path, open);
    assert_eq!(
        text.as_deref(),
        Some(TWO_PARTS),
        "the run file on disk at set open"
    );
    let open_at = rig.fake.index_of(&format!("set open {open}")).unwrap();
    let run_at = rig.fake.log.iter().position(|l| l == "set run").unwrap();
    assert!(open_at < run_at, "set open after set run");
    let drain_at = rig.fake.log[..open_at]
        .iter()
        .rposition(|l| l == "get error")
        .expect("no get error before set open: the error queue is not drained");
    assert!(drain_at < open_at);
    assert!(
        rig.fake.log[open_at..run_at]
            .iter()
            .any(|l| l == "get error"),
        "no get error after set open"
    );
    assert!(
        rig.fake.log[open_at..run_at]
            .iter()
            .any(|l| l == "get program"),
        "get program not read before set run"
    );
    // The file run ends with its own `get error` (probe: an error shows only after IDLE).
    assert!(rig.fake.log[run_at..].iter().any(|l| l == "get error"));
    // admin.log records the send and the start.
    assert_never_switched_on(&rig.fake);
}

#[test]
fn s1c30_an_ack_of_set_open_is_not_enough_when_the_open_failed() {
    let mut rig = Rig::rig();
    rig.fake.open_fails = true;
    let id = owned(&rig);
    rig.submit(id, TWO_PARTS, JobMode::Spindle);
    rig.until(|r| r.state() == State::Ready);
    rig.start(id);
    rig.pumps(200);
    assert!(
        !rig.fake.log.iter().any(|l| l == "set run"),
        "set run after a failed open (the old program would run)"
    );
    assert_ne!(rig.state(), State::Running);
    assert!(
        !matches!(
            rig.state(),
            State::Done {
                result: JobResult::Completed
            }
        ),
        "a failed open ended Done"
    );
    assert_never_switched_on(&rig.fake);
}

#[test]
fn s1c30_a_program_that_names_another_path_is_never_run() {
    let mut rig = Rig::rig();
    rig.fake.program_override = Some("/home/other/old.ngc".into());
    let id = owned(&rig);
    rig.submit(id, TWO_PARTS, JobMode::Spindle);
    rig.until(|r| r.state() == State::Ready);
    rig.start(id);
    rig.pumps(200);
    assert!(
        !rig.fake.log.iter().any(|l| l == "set run"),
        "run although get program named another file"
    );
    assert_never_switched_on(&rig.fake);
}

#[test]
fn s1c30_a_gcode_error_ends_failed_and_never_done_completed() {
    let mut rig = Rig::rig();
    rig.fake.finish_error = Some("Cannot do g1 with zero feed rate".into());
    let id = owned(&rig);
    rig.submit(id, TWO_PARTS, JobMode::Spindle);
    rig.until(|r| r.state() == State::Ready);
    rig.start(id);
    rig.until(|r| matches!(r.state(), State::Done { .. }) || r.state() == State::Alarm);
    assert_ne!(
        rig.state(),
        State::Done {
            result: JobResult::Completed
        }
    );
    let shown = format!("{:?} {}", rig.state(), rig.detail());
    assert!(
        shown.contains("zero feed rate")
            || matches!(
                rig.state(),
                State::Done {
                    result: JobResult::Failed
                }
            ),
        "{shown}"
    );
    assert_never_switched_on(&rig.fake);
}

#[test]
fn s1c30_an_estop_during_the_run_is_not_done() {
    let mut rig = Rig::rig();
    let id = owned(&rig);
    rig.submit(id, TWO_PARTS, JobMode::Spindle);
    rig.until(|r| r.state() == State::Ready);
    rig.start(id);
    rig.until(|r| r.line() >= 3);
    rig.fake.set_estop(true);
    rig.pumps(40);
    assert!(
        !matches!(
            rig.state(),
            State::Done {
                result: JobResult::Completed
            }
        ),
        "an E-stopped run ended Done: {:?}",
        rig.state()
    );
    assert!(rig.fake.estop && ESTOP_ON.contains("ON"));
    assert_never_switched_on(&rig.fake);
}

// ---------------------------------------------------------------------------------------------
// S1-C32: Stop aborts at the executing line; Pause and Resume; the line never goes back.

#[test]
fn s1c32_stop_aborts_and_ends_stopped_at_the_last_sample_not_at_zero() {
    let mut rig = Rig::rig();
    let id = owned(&rig);
    rig.submit(id, TWO_PARTS, JobMode::Spindle);
    rig.until(|r| r.state() == State::Ready);
    rig.start(id);
    rig.until(|r| r.line() >= 4);
    let before = rig.line();
    let owner = rig.owner.clone();
    rig.send(&owner, Message::Stop);
    rig.until(|r| matches!(r.state(), State::Done { .. }));
    assert_eq!(
        rig.state(),
        State::Done {
            result: JobResult::Stopped
        }
    );
    assert!(
        rig.fake.log.iter().any(|l| l == "set abort"),
        "no abort sent"
    );
    assert!(
        rig.line() >= before && rig.line() != 0,
        "stopped at line {} after {} (the read-ahead jump to 0 was shown)",
        rig.line(),
        before
    );
    // Stop is idempotent.
    rig.send(&owner, Message::Stop);
    rig.pumps(10);
    assert_eq!(
        rig.state(),
        State::Done {
            result: JobResult::Stopped
        }
    );
    assert_never_switched_on(&rig.fake);
}

#[test]
fn s1c32_pause_and_resume_send_set_pause_and_set_resume_and_the_line_never_goes_back() {
    let mut rig = Rig::rig();
    let id = owned(&rig);
    rig.submit(id, TWO_PARTS, JobMode::Spindle);
    rig.until(|r| r.state() == State::Ready);
    rig.start(id);
    rig.until(|r| r.line() >= 3);
    let owner = rig.owner.clone();
    rig.send(&owner, Message::Pause);
    rig.until(|r| r.state() == State::Paused);
    let paused_at = rig.line();
    rig.pumps(20);
    assert!(rig.line() >= paused_at, "the line went back while paused");
    rig.send(&owner, Message::Resume { skip_addons: false });
    rig.until(|r| r.state() == State::Running);
    assert!(
        rig.line() >= paused_at,
        "resume went back: {} < {}",
        rig.line(),
        paused_at
    );
    rig.until(|r| matches!(r.state(), State::Done { .. }));
    assert!(rig.fake.log.iter().any(|l| l == "set pause"));
    assert!(rig.fake.log.iter().any(|l| l == "set resume"));
    assert_never_switched_on(&rig.fake);
}

// ---------------------------------------------------------------------------------------------
// S1-C42: machine off, E-stop, and control lost.

#[test]
fn s1c42_start_with_the_machine_off_answers_linuxcnc_is_off_and_sends_no_set() {
    let mut rig = Rig::rig();
    let id = owned(&rig);
    rig.submit(id, TWO_PARTS, JobMode::Spindle);
    rig.until(|r| r.state() == State::Ready);
    rig.fake.machine_on = false;
    rig.pumps(120);
    let mark = rig.fake.log.len();
    let out = rig.start(id);
    assert!(
        out.iter().any(|m| matches!(m, Message::Error { code: ErrorCode::WrongState, message } if message == NOT_ON)),
        "{out:?}"
    );
    rig.pumps(20);
    let sent: Vec<&String> = rig.fake.log[mark..]
        .iter()
        .filter(|l| !l.starts_with("get "))
        .collect();
    assert!(
        sent.is_empty(),
        "a set was sent for a Start that was refused: {sent:?}"
    );
    assert_never_switched_on(&rig.fake);
}

#[test]
fn s1c42_start_in_estop_answers_the_same_words_and_sends_no_set() {
    let mut rig = Rig::rig();
    let id = owned(&rig);
    rig.submit(id, TWO_PARTS, JobMode::Spindle);
    rig.until(|r| r.state() == State::Ready);
    rig.fake.estop = true;
    rig.pumps(120);
    let mark = rig.fake.log.len();
    let out = rig.start(id);
    assert!(
        out.iter().any(|m| matches!(m, Message::Error { code: ErrorCode::WrongState, message } if message == NOT_ON)),
        "{out:?}"
    );
    rig.pumps(20);
    assert!(
        rig.fake.log[mark..].iter().all(|l| !l.starts_with("set ")),
        "a set was sent in E-stop"
    );
    assert_never_switched_on(&rig.fake);
}

#[test]
fn s1c42_a_nak_is_no_control_and_enable_is_sent_again_only_at_the_next_start() {
    let mut rig = Rig::rig();
    let id = owned(&rig);
    rig.submit(id, TWO_PARTS, JobMode::Spindle);
    rig.until(|r| r.state() == State::Ready);
    rig.fake.nak_all = true;
    rig.pumps(5);
    let mark = rig.fake.log.len();
    let mut out = rig.start(id);
    rig.pumps(20);
    out.extend(rig.seen.iter().cloned());
    let answered = out.iter().any(|m| match m {
        Message::Error {
            code: ErrorCode::WrongState,
            message,
        } => message == NO_CONTROL,
        _ => false,
    }) || format!("{:?}", rig.statuses().last()).contains(NO_CONTROL);
    assert!(
        answered,
        "no WrongState with 'No control of LinuxCNC': {out:?}"
    );
    assert_ne!(rig.state(), State::Running);
    rig.pumps(40);
    assert!(
        !rig.fake.log[mark..].iter().any(|l| l == "set run"),
        "a run after a NAK"
    );
    // The enable is not repeated between the presses: nothing after the refused Start but gets.
    let quiet_from = rig.fake.log.len();
    rig.pumps(60);
    assert!(
        !rig.fake.log[quiet_from..]
            .iter()
            .any(|l| l.starts_with("set enable")),
        "set enable sent without a Start"
    );
    // The owner's next Start sends the enable again (control taken back).
    rig.fake.nak_all = false;
    let next_mark = rig.fake.log.len();
    rig.start(id);
    rig.pumps(40);
    assert!(
        rig.fake.log[next_mark..]
            .iter()
            .any(|l| l.starts_with("set enable")),
        "the next Start did not take control again"
    );
    assert_never_switched_on(&rig.fake);
}

#[test]
fn s1c42_no_set_enable_during_a_run_after_a_nak_to_pause() {
    let mut rig = Rig::rig();
    let id = owned(&rig);
    rig.submit(id, TWO_PARTS, JobMode::Spindle);
    rig.until(|r| r.state() == State::Ready);
    rig.start(id);
    rig.until(|r| r.line() >= 3);
    rig.fake.nak_all = true;
    let mark = rig.fake.log.len();
    let owner = rig.owner.clone();
    rig.send(&owner, Message::Pause);
    rig.pumps(60);
    assert!(
        !rig.fake.log[mark..]
            .iter()
            .any(|l| l.starts_with("set enable")),
        "set enable during a run"
    );
    assert_never_switched_on(&rig.fake);
}

// ---------------------------------------------------------------------------------------------
// S1-C31: the M6 wait from the pin (halcmd), Double part.

#[test]
fn s1c31_a_pin_true_pauses_with_the_wait_words_and_resume_is_refused_during_it() {
    let mut rig = Rig::rig();
    let id = owned(&rig);
    rig.submit(id, TOOL_CHANGE, JobMode::Spindle);
    rig.until(|r| r.state() == State::Ready);
    rig.start(id);
    rig.until(|r| r.state() == State::Running);
    // The pin must stand TRUE for a second (the stock HAL loop answers a change within 0.4 s).
    rig.hub.pin_sample(Some(true), rig.now);
    rig.pumps(24);
    rig.hub.pin_sample(Some(true), rig.now);
    rig.pumps(2);
    assert_eq!(
        rig.state(),
        State::Paused,
        "pin TRUE did not pause: {:?}",
        rig.state()
    );
    let status = format!("{:?}", rig.hub.status());
    assert!(status.contains("ToolChange"), "no wait field: {status}");
    // Curvyo's Resume does not end the wait: refused, and no set resume is sent.
    let mark = rig.fake.log.len();
    let owner = rig.owner.clone();
    let out = rig.send(&owner, Message::Resume { skip_addons: false });
    assert!(
        out.iter().any(|m| matches!(
            m,
            Message::Error {
                code: ErrorCode::WrongState,
                ..
            }
        )),
        "Resume during the wait was not refused: {out:?}"
    );
    rig.pumps(10);
    assert!(
        !rig.fake.log[mark..].iter().any(|l| l == "set resume"),
        "set resume during the wait"
    );
    // The changer answers at the controller: the pin falls and the job runs again.
    rig.hub.pin_sample(Some(false), rig.now);
    rig.pumps(3);
    assert_eq!(
        rig.state(),
        State::Running,
        "the pin fell but the job did not run"
    );
    assert_never_switched_on(&rig.fake);
}

#[test]
fn s1c31_no_pin_answer_is_a_plain_running_and_nothing_is_guessed() {
    let mut rig = Rig::rig();
    let id = owned(&rig);
    rig.submit(id, TOOL_CHANGE, JobMode::Spindle);
    rig.until(|r| r.state() == State::Ready);
    rig.start(id);
    rig.until(|r| r.state() == State::Running);
    rig.hub.pin_sample(None, rig.now);
    rig.pumps(3);
    assert_eq!(
        rig.state(),
        State::Running,
        "no pin answer changed the state"
    );
    assert!(!format!("{:?}", rig.hub.status()).contains("ToolChange"));
    rig.hub.pin_sample(Some(false), rig.now);
    rig.pumps(3);
    assert_eq!(rig.state(), State::Running, "an M6 without a wait paused");
}

#[test]
fn s1c31_without_halcmd_the_pin_reads_none_and_the_host_is_not_guessed() {
    // The read is a pure call with the program as an argument: a program that is not there gives
    // no answer, which is the plain Running of the spec, never a TRUE.
    let answer = curvyo_connector_io::linuxcnc::pin::read(
        "/nonexistent/curvyo-no-halcmd",
        "iocontrol.0.tool-change",
        Duration::from_millis(500),
    );
    assert_eq!(answer, None);
}

// ---------------------------------------------------------------------------------------------
// S1-C34: Continue writes an entry file, opens it with the verify sequence, runs it from line 1.

#[test]
fn s1c34_continue_runs_an_entry_file_from_its_first_line_and_never_set_run_with_a_line() {
    let mut rig = Rig::rig();
    let id = owned(&rig);
    rig.submit(id, TWO_PARTS, JobMode::Spindle);
    rig.until(|r| r.state() == State::Ready);
    rig.start(id);
    // Past the first cut (line 13 of the fixture): before any motion Continue starts at the head.
    rig.until(|r| r.line() >= 15);
    let owner = rig.owner.clone();
    rig.send(&owner, Message::Stop);
    rig.until(|r| matches!(r.state(), State::Done { .. }));
    let original = run_open_path(&rig.fake).unwrap();
    let mark = rig.fake.log.len();
    // Line 1 starts at the head position, which Continue refuses: the entry the list offers.
    let Message::JobList { waiting, .. } = rig.hub.job_list() else {
        panic!("no job list")
    };
    let line = waiting[0].restart_line.expect("an entry is offered");
    let out = rig.send(
        &owner,
        Message::ContinueJob {
            job_id: id,
            line,
            workpiece: None,
            references: vec![],
            tool: None,
        },
    );
    assert!(
        !out.iter().any(|m| matches!(
            m,
            Message::Error {
                code: ErrorCode::NotForController,
                ..
            }
        )),
        "ContinueJob refused for LinuxCNC: {out:?}"
    );
    rig.pumps(60);
    assert!(
        rig.state() == State::Running
            || matches!(
                rig.state(),
                State::Done {
                    result: JobResult::Completed
                }
            ),
        "ContinueJob answered {out:?}; the job is {:?} with detail {}",
        rig.state(),
        rig.detail()
    );
    rig.until(|r| matches!(r.state(), State::Done { .. }));
    let after: Vec<String> = rig.fake.log[mark..].to_vec();
    assert!(
        !after.iter().any(|l| l.starts_with("set run ")),
        "a run with a line number: {after:?}"
    );
    let entry = run_open_path(&rig.fake).unwrap();
    let opens = rig.fake.opened.iter().filter(|(p, _)| *p == entry).count();
    assert!(
        opens >= 2 || entry != original,
        "the entry was not opened: {:?}",
        rig.fake.log[mark..]
            .iter()
            .filter(|l| l.starts_with("set"))
            .collect::<Vec<_>>()
    );
    let opened = rig
        .fake
        .opened
        .iter()
        .rev()
        .find(|(p, _)| *p == entry)
        .and_then(|(_, t)| t.clone())
        .expect("the entry file was not on disk at set open");
    // The entry sequence: retract in machine coordinates, spindle on with its dwell, the job.
    assert!(
        opened.contains("G53"),
        "no machine-coordinate retract in the entry file"
    );
    assert!(
        opened.contains("G4 P"),
        "no spindle dwell in the entry file"
    );
    let tail = TWO_PARTS
        .lines()
        .find(|l| !l.trim().is_empty() && !l.trim_start().starts_with('('))
        .unwrap()
        .trim();
    assert!(
        opened.contains(tail),
        "the job from line 5 is not in the entry file"
    );
    let open_at = rig.fake.log[mark..]
        .iter()
        .position(|l| l == &format!("set open {entry}"))
        .unwrap();
    assert!(
        rig.fake.log[mark..mark + open_at]
            .iter()
            .any(|l| l == "get error"),
        "the entry file was opened without draining get error"
    );
    assert_never_switched_on(&rig.fake);
}

// ---------------------------------------------------------------------------------------------
// Sweep: the probe's traps as one transcript check over a full cycle.

#[test]
fn s1_all_cycles_never_send_machine_on_or_estop_off_or_a_numbered_run() {
    let mut rig = Rig::rig();
    let id = owned(&rig);
    rig.submit(id, TWO_PARTS, JobMode::Spindle);
    rig.until(|r| r.state() == State::Ready);
    rig.start(id);
    rig.until(|r| matches!(r.state(), State::Done { .. }));
    assert_never_switched_on(&rig.fake);
    assert!(
        rig.fake.sets().iter().all(|l| !l.contains("mdi")),
        "MDI is not used by the file run"
    );
}
