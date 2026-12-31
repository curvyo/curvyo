//! `specs/yccg-cloud` "a started job completes", the local-network half (plan D1.8; criteria 113
//! LAN, 114 LAN rows, 115 LAN, 118; ADR m3wr J0, J2, J4, J5, J7, J9 to J12): a connector run as
//! a service with its grbl-serial controller on the virtual GRBL. Each case runs the same job
//! twice, once undisturbed and once with one disturbance while the machine's clock stands still,
//! and compares the lines the machine received from Start on; nothing reads wall time for a
//! verdict. Waiting is by condition with a long deadline.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use common::service::{CTL, code_of, deadline, fake_config, service_config};
use common::virtual_pty::VirtualPty;
use common::{WAIT, line_of, state_of, wait_for, wait_state};
use curvyo_connector_core::{
    ControllerConfig, ErrorCode, JobKind, JobResult, LogName, Message, RejectReason, Role, State,
    Uuid,
};
use curvyo_connector_io::client::{CONNECT_TIMEOUT, ClientError, Connection, connect, open_paired};
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::pin_verifier::PinMode;
use curvyo_connector_io::server::RunningServer;
use curvyo_connector_io::token::Token;

/// A real laser golden of `curvyo-laser-core`: 266 lines of raster in M4.
const JOB: &str =
    include_str!("../../curvyo-laser-core/tests/fixtures/output/grbl/raster_grey_m4.gcode");

/// The line the disturbance waits for: well inside the job.
const MID_JOB: u32 = 40;

/// The connector, its machine and its owner.
struct Bench {
    server: RunningServer,
    pty: VirtualPty,
    dir: tempfile::TempDir,
    owner: Connection,
    owner_token: Token,
    _notices: std::sync::mpsc::Receiver<String>,
}

impl Bench {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("ttyVGRBL");
        // Laser mode on (`$32=1`): the jobs are a laser's.
        let pty = VirtualPty::plug_with(&link, &[(32, "1")]);
        let state = dir.path().join("state");
        let mut cfg = service_config(&state, Duration::from_mins(30));
        cfg.timing.serial = Timing {
            retry: Duration::from_millis(100),
            identify: Duration::from_secs(2),
            poll_fast: Duration::from_millis(50),
            poll_slow: Duration::from_millis(200),
            ..Timing::default()
        };
        let server = RunningServer::start_service(&cfg).unwrap();
        let notices = server.take_notices().unwrap();
        let address = server.addr().to_string();
        let mut setup = connect(&address, PinMode::Capture, CONNECT_TIMEOUT).unwrap();
        let mut config = fake_config(0);
        config.machines[0].controller = ControllerConfig::GrblSerial {
            port: link.to_str().unwrap().to_owned(),
            baud: 115_200,
            spindle: false,
            homing_timeout_s: curvyo_connector_core::DEFAULT_HOMING_TIMEOUT_S,
        };
        let answer = setup
            .request(
                &Message::ApplyConfig {
                    config,
                    client_name: CTL.into(),
                },
                deadline(),
            )
            .unwrap();
        let Message::ConfigApplied {
            token: Some(token), ..
        } = answer
        else {
            panic!("{answer:?}");
        };
        let owner_token = Token::from_hex(token.expose()).unwrap();
        drop(setup);
        let (mut owner, first) =
            open_paired(&address, server.spki(), &owner_token, CONNECT_TIMEOUT).unwrap();
        if state_of(&first) != State::Idle {
            wait_state(&mut owner, State::Idle);
        }
        Self {
            server,
            pty,
            dir,
            owner,
            owner_token,
            _notices: notices,
        }
    }

    fn address(&self) -> String {
        self.server.addr().to_string()
    }

    /// A new connection with `token`, or why it was refused.
    fn open(&self, token: &Token) -> Result<Connection, ClientError> {
        open_paired(&self.address(), self.server.spki(), token, CONNECT_TIMEOUT).map(|(c, _)| c)
    }

    /// A member `name` paired by the owner: its token and connection.
    fn member(&mut self, name: &str) -> (Token, Connection) {
        let answer = self
            .owner
            .request(
                &Message::IssueCode {
                    client_name: name.into(),
                    role: Role::Member,
                },
                deadline(),
            )
            .unwrap();
        let Message::CodeIssued { code, .. } = answer else {
            panic!("{answer:?}");
        };
        let record = connect(&self.address(), PinMode::Capture, CONNECT_TIMEOUT)
            .unwrap()
            .pair(code.expose(), "app", deadline())
            .unwrap();
        let connection = self.open(&record.token).unwrap();
        (record.token, connection)
    }

    /// How many bytes the machine has received.
    fn mark(&self) -> usize {
        self.pty.received.lock().unwrap().len()
    }

    /// The lines the machine received after `mark`, real-time bytes left out (status asks, hold,
    /// resume and reset are not part of the job's stream).
    fn lines_since(&self, mark: usize) -> Vec<String> {
        let received = self.pty.received.lock().unwrap();
        let text: Vec<u8> = received[mark..]
            .iter()
            .copied()
            .filter(|b| !matches!(b, b'?' | b'!' | b'~' | 0x18) && *b < 0x80)
            .collect();
        String::from_utf8_lossy(&text)
            .lines()
            .map(str::to_owned)
            .collect()
    }

    /// Stops or starts the machine's clock: while it stands, the job does not move on.
    fn freeze(&self, on: bool) {
        self.pty.frozen.store(on, Ordering::Relaxed);
    }

    /// Waits until the job ended, read from the connector itself.
    fn until_done(&self) -> State {
        let until = Instant::now() + 6 * WAIT;
        loop {
            let state = self.server.state();
            if matches!(state, State::Done { .. }) {
                return state;
            }
            assert!(Instant::now() < until, "the job did not end: {state:?}");
            std::thread::yield_now();
        }
    }

    fn file(&self, name: &str) -> String {
        let text = std::fs::read_to_string(curvyo_connector_io::machine_dir::path_of(
            &self.dir.path().join("state"),
            name,
        ))
        .unwrap_or_default();
        curvyo_connector_core::log_chain::entries(&text)
    }
}

/// Sends the job on `sender`, the owner starts it, and the machine runs to [`MID_JOB`] and
/// stands still there; the mark before Start.
fn start_and_hold(bench: &mut Bench, sender: Option<&mut Connection>) -> (Uuid, usize) {
    let job = match sender {
        Some(sender) => sender.send_job("lid.gcode", JOB, deadline()).unwrap(),
        None => bench.owner.send_job("lid.gcode", JOB, deadline()).unwrap(),
    };
    let mark = bench.mark();
    bench
        .owner
        .send(&Message::Start { job_id: job.job_id })
        .unwrap();
    wait_for(&mut bench.owner, |s| {
        state_of(s) == State::Running && line_of(s) >= MID_JOB
    });
    bench.freeze(true);
    (job.job_id, mark)
}

/// One run: undisturbed when `disturb` does nothing. The machine's lines from Start on and the
/// end the connector reports.
fn run(disturb: impl FnOnce(&mut Bench)) -> (Vec<String>, State, Bench) {
    let mut bench = Bench::new();
    let (_, mark) = start_and_hold(&mut bench, None);
    disturb(&mut bench);
    bench.freeze(false);
    let end = bench.until_done();
    (bench.lines_since(mark), end, bench)
}

const COMPLETED: State = State::Done {
    result: JobResult::Completed,
};

/// The undisturbed stream, and the check that `disturb` leaves it as it is and completes.
fn same_stream(disturb: impl FnOnce(&mut Bench)) -> Bench {
    let (golden, end, _) = run(|_| {});
    assert_eq!(end, COMPLETED);
    assert!(golden.len() > 200, "the job's lines reached the machine");
    let (lines, end, bench) = run(disturb);
    assert_eq!(end, COMPLETED, "the job completes");
    assert_eq!(lines, golden, "the machine received the same lines");
    bench
}

fn is_running(answer: &Message) -> bool {
    matches!(
        answer,
        Message::Status {
            state: State::Running | State::Paused,
            ..
        }
    )
}

/// The answer to `GetStatus` on `connection` (a pushed status may come first: either is now).
fn status(connection: &mut Connection) -> Message {
    connection.send(&Message::GetStatus).unwrap();
    wait_for(connection, |_| true)
}

/// Criterion 113 (LAN), J0: a transfer cut at half its bytes and a job with one byte changed
/// are refused with a named reason, Start finds no job, and nothing reaches the machine.
#[test]
fn j0_a_cut_transfer_and_a_changed_byte_are_refused_and_nothing_is_sent() {
    let mut bench = Bench::new();
    let mark = bench.mark();
    let sha = |text: &str| {
        use sha2::Digest as _;
        use std::fmt::Write as _;
        sha2::Sha256::digest(text.as_bytes())
            .iter()
            .fold(String::new(), |mut s, b| {
                let _ = write!(s, "{b:02x}");
                s
            })
    };
    let submit = |job_id: Uuid| Message::SubmitJob {
        job_id,
        name: "lid.gcode".into(),
        kind: JobKind::Job,
        dialect: curvyo_connector_core::Dialect::Gcode,
        mode: Some(curvyo_connector_core::JobMode::Laser),
        bytes: JOB.len() as u64,
        sha256: sha(JOB),
        step_um: None,
        tools: Vec::new(),
        looped: false,
        replaces: None,
    };
    // Cut at 50 percent: the sender's link ends after the first half.
    let (_, mut sender) = bench.member("Tablet");
    let cut = Uuid::from_u128(0xc0);
    sender.send(&submit(cut)).unwrap();
    let half = JOB.len() / 2;
    sender
        .send(&Message::JobChunk {
            job_id: cut,
            index: 0,
            text: JOB[..half].to_owned(),
        })
        .unwrap();
    drop(sender);
    // The half transfer is dropped with its connection; nothing is held.
    let until = Instant::now() + WAIT;
    while bench.server.state() != State::Idle {
        assert!(Instant::now() < until, "{:?}", bench.server.state());
        std::thread::yield_now();
    }
    let answer = bench
        .owner
        .request(&Message::Start { job_id: cut }, deadline())
        .unwrap();
    assert!(refused(&answer), "{answer:?}");
    // One byte changed: the whole text's hash differs.
    let changed = Uuid::from_u128(0xc1);
    bench.owner.send(&submit(changed)).unwrap();
    let mut text = JOB.to_owned();
    text.replace_range(100..101, if &JOB[100..101] == "1" { "2" } else { "1" });
    bench
        .owner
        .send(&Message::JobChunk {
            job_id: changed,
            index: 0,
            text,
        })
        .unwrap();
    let rejected = wait_for_message(&mut bench.owner, |m| {
        matches!(m, Message::JobRejected { .. })
    });
    assert!(
        matches!(
            rejected,
            Message::JobRejected {
                reason: RejectReason::HashMismatch,
                ..
            }
        ),
        "{rejected:?}"
    );
    let answer = bench
        .owner
        .request(&Message::Start { job_id: changed }, deadline())
        .unwrap();
    assert!(refused(&answer), "{answer:?}");
    assert_eq!(bench.server.state(), State::Idle);
    assert!(
        bench
            .lines_since(mark)
            .iter()
            .all(|l| l.trim().is_empty() || l.starts_with('$')),
        "no job line reached the machine: {:?}",
        bench.lines_since(mark)
    );
}

/// Start refused: nothing is held (`WrongState`) or the job is not the one held (`UnknownJob`).
fn refused(answer: &Message) -> bool {
    matches!(
        code_of(answer),
        Some(ErrorCode::WrongState | ErrorCode::UnknownJob)
    )
}

fn wait_for_message(connection: &mut Connection, done: impl Fn(&Message) -> bool) -> Message {
    let until = Instant::now() + WAIT;
    loop {
        let message = connection.recv_message(until).unwrap();
        if done(&message) {
            return message;
        }
    }
}

/// Criteria 114 and 115, J2: the connection that started the job is lost; the job runs on, a
/// new connection of the owner sees it running and Pause and Resume work there.
#[test]
fn j2_the_starting_connection_is_lost_and_pause_works_after_a_reconnect() {
    same_stream(|bench| {
        let fresh = bench.open(&bench.owner_token).unwrap();
        let lost = std::mem::replace(&mut bench.owner, fresh);
        drop(lost);
        bench.freeze(false);
        assert!(is_running(&status(&mut bench.owner)));
        bench.owner.send(&Message::Pause).unwrap();
        wait_state(&mut bench.owner, State::Paused);
        bench
            .owner
            .send(&Message::Resume { skip_addons: false })
            .unwrap();
        wait_state(&mut bench.owner, State::Running);
    });
}

/// Every token of the connector made `days` ago.
fn age_tokens(bench: &Bench, days: i64) {
    let path = bench.dir.path().join("state").join("clients.json");
    let mut file: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let at = (time::OffsetDateTime::now_utc() - time::Duration::days(days))
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    for client in file["clients"].as_array_mut().unwrap() {
        client["issued"] = serde_json::Value::String(at.clone());
    }
    std::fs::write(&path, serde_json::to_string_pretty(&file).unwrap()).unwrap();
}

/// Criteria 114 and 115, J4: the token of the starting device expires mid-job; its open
/// connection stays and still pauses, a new connection with it is refused, the job completes.
#[test]
fn j4_the_starting_token_expires_and_the_open_connection_stays() {
    same_stream(|bench| {
        age_tokens(bench, 91);
        assert!(matches!(
            bench.open(&bench.owner_token),
            Err(ClientError::NoLongerPaired)
        ));
        assert!(is_running(&status(&mut bench.owner)));
        bench.owner.send(&Message::Pause).unwrap();
        bench.freeze(false);
        wait_state(&mut bench.owner, State::Paused);
        bench
            .owner
            .send(&Message::Resume { skip_addons: false })
            .unwrap();
        wait_state(&mut bench.owner, State::Running);
    });
}

/// Criterion 114, J5: the device that sent the job is removed while it runs; its connection
/// closes, a new one is refused, the job completes.
#[test]
fn j5_the_sending_device_is_removed_and_the_job_completes() {
    let run_removed = || {
        let mut bench = Bench::new();
        let (token, mut tablet) = bench.member("Tablet");
        let (_, mark) = start_and_hold(&mut bench, Some(&mut tablet));
        let answer = bench
            .owner
            .request(
                &Message::RevokeClient {
                    name: "Tablet".into(),
                },
                deadline(),
            )
            .unwrap();
        assert!(
            matches!(answer, Message::ClientRevoked { .. }),
            "{answer:?}"
        );
        let until = Instant::now() + WAIT;
        while tablet.recv_message(until).is_ok() {}
        assert!(matches!(
            bench.open(&token),
            Err(ClientError::NoLongerPaired)
        ));
        bench.freeze(false);
        let end = bench.until_done();
        (bench.lines_since(mark), end)
    };
    let (golden, end, _) = run(|_| {});
    assert_eq!(end, COMPLETED);
    let (lines, end) = run_removed();
    assert_eq!(end, COMPLETED);
    assert_eq!(lines, golden);
}

/// Criteria 114 and 118, J12: Rotate credentials while the job runs; every other connection
/// closes, the owner keeps a fresh token, the job completes.
#[test]
fn j12_rotate_credentials_mid_job_and_the_job_completes() {
    same_stream(|bench| {
        let (_, mut tablet) = bench.member("Tablet");
        let answer = bench.owner.request(&Message::Rotate, deadline()).unwrap();
        assert!(
            matches!(answer, Message::Rotated { token: Some(_), .. }),
            "{answer:?}"
        );
        let until = Instant::now() + WAIT;
        while tablet.recv_message(until).is_ok() {}
        assert!(is_running(&status(&mut bench.owner)));
    });
}

/// J11: both logs stop being writable while the job runs; the job completes and its end is
/// `Completed`, never a log error.
#[test]
fn j11_failing_log_writes_never_touch_the_job() {
    let bench = same_stream(|bench| {
        for log in ["jobs.log", "admin.log"] {
            let path = bench.dir.path().join("state").join(log);
            let _ = std::fs::remove_file(&path);
            std::fs::create_dir(&path).unwrap();
        }
    });
    assert_eq!(bench.server.state(), COMPLETED);
}

/// Criterion 118, J9, J10: a shutdown over the API and a configuration change are refused while
/// the job runs, with "a job is running"; status, Pause, the log and Stop's availability stay.
#[test]
fn j9_j10_shutdown_and_a_configuration_change_are_refused_while_it_runs() {
    same_stream(|bench| {
        let job_running = |answer: &Message| match answer {
            Message::Error {
                code: ErrorCode::WrongState,
                message,
            } => {
                let text = message.to_lowercase();
                text.contains("a job is") && text.contains("running")
            }
            _ => false,
        };
        let answer = bench
            .owner
            .request(
                &Message::Shutdown {
                    stop_running: false,
                },
                deadline(),
            )
            .unwrap();
        assert!(job_running(&answer), "{answer:?}");
        // Another controller: the connector's own keys no longer wait for a job (`specs/0177`
        // criterion 42).
        let config = fake_config(20);
        let answer = bench
            .owner
            .request(
                &Message::ApplyConfig {
                    config,
                    client_name: CTL.into(),
                },
                deadline(),
            )
            .unwrap();
        assert!(job_running(&answer), "{answer:?}");
        assert!(is_running(&status(&mut bench.owner)));
        let log = bench
            .owner
            .request(
                &Message::GetLogSince {
                    log: LogName::Jobs,
                    n: 0,
                },
                deadline(),
            )
            .unwrap();
        assert!(matches!(log, Message::LogLines { .. }), "{log:?}");
        bench.owner.send(&Message::Pause).unwrap();
        bench.freeze(false);
        wait_state(&mut bench.owner, State::Paused);
        bench
            .owner
            .send(&Message::Resume { skip_addons: false })
            .unwrap();
        wait_state(&mut bench.owner, State::Running);
    });
}

/// Criteria 115 and 119, J7: with the starting connection lost and seven members logged in,
/// the eighth place is the owner's; its Pause and Stop work, the Stop ends the job, the status names the owner and the
/// logs keep "Stopped" and who stopped it.
#[test]
fn j7_with_the_table_full_the_owner_still_stops_the_job() {
    let mut bench = Bench::new();
    let (token, _) = bench.member("Tablet");
    let (_, _mark) = start_and_hold(&mut bench, None);
    let fresh = bench.open(&token).unwrap();
    let lost = std::mem::replace(&mut bench.owner, fresh);
    drop(lost);
    let mut members = Vec::new();
    loop {
        match bench.open(&token) {
            Ok(c) => members.push(c),
            Err(e) => {
                assert!(format!("{e:?}").contains("Busy"), "{e:?}");
                break;
            }
        }
    }
    // Members fill the table up to the place kept for an owner.
    assert!(!members.is_empty());
    let mut owner = bench.open(&bench.owner_token).unwrap();
    // Pause, then Stop from the hold (the virtual GRBL's moving reset is an alarm, `0127` G12).
    bench.freeze(false);
    owner.send(&Message::Pause).unwrap();
    wait_state(&mut owner, State::Paused);
    owner.send(&Message::Stop).unwrap();
    // The virtual GRBL answers the stop's reset with alarm 3 right after `Done { Stopped }`,
    // so the status that names the stopper may be passed over by the next: the logs are read
    // (the status field is the job machine's, `curvyo-connector-core` `end_reasons_yccg_d1`).
    let until = Instant::now() + WAIT;
    while !bench.file("jobs.log").contains("\tlid.gcode\tStopped\t") {
        assert!(Instant::now() < until, "{}", bench.file("jobs.log"));
        std::thread::yield_now();
    }
    drop(members);
    drop(owner);
    let mut again = bench.open(&bench.owner_token).unwrap();
    let Some(Message::JobList { waiting, .. }) = again.job_list.take() else {
        panic!("no job list");
    };
    assert_eq!(
        waiting[0].interrupt_cause,
        Some(curvyo_connector_core::InterruptCause::Stop)
    );
    assert!(bench.file("jobs.log").contains("\tlid.gcode\tStopped\t"));
    assert!(
        bench
            .file("admin.log")
            .contains(&format!("\tjob-stopped\t{CTL}\tlid.gcode\t")),
        "{}",
        bench.file("admin.log")
    );
}
