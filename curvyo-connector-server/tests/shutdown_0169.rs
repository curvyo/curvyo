//! `specs/0169` criteria 3, 14, 16, 19, 24 (part 1): the program started on a file the desktop
//! app wrote (`local_setup`), as the app starts it with `--state-dir` and nothing else: the
//! owner's `Shutdown`, `require_home` and the log level, end to end with the fake controller.
#![allow(clippy::unwrap_used)]

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use curvyo_connector_core::{
    ConnectorConfig, ConnectorMachine, ConnectorMode, ControllerConfig, ErrorCode, LogLevel,
    Message, State,
};
use curvyo_connector_io::client::{CONNECT_TIMEOUT, Connection, open_paired};
use curvyo_connector_io::local_setup::{self, Provisioned};
use curvyo_connector_io::state_dir;

const BIN: &str = env!("CARGO_BIN_EXE_curvyo-connector-server");
const WAIT: Duration = Duration::from_secs(20);
const JOB: &str = "G21\nG90\nM4 S0\nG1 X10 F1000 S500\nM5\n";

struct Running {
    child: Child,
    lines: Receiver<String>,
    address: String,
    made: Provisioned,
    seen: Vec<String>,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn config(port: u16, lines_per_second: u32) -> ConnectorConfig {
    ConnectorConfig {
        machines: vec![ConnectorMachine {
            id: None,
            name: "workshop-laser".into(),
            require_home: false,
            fixed: false,
            controller: ControllerConfig::Fake {
                lines_per_second,
                alarm_at_line: None,
                spindle: false,
            },
            addons: Vec::new(),
            locks: std::collections::BTreeMap::new(),
            inputs: Vec::new(),
        }],
        format: 1,
        name: "workshop-laser".into(),
        owner: None,
        listen: Some(format!("127.0.0.1:{port}")),
        log_level: LogLevel::Info,
        advertise: true,
    }
}

fn free_port() -> u16 {
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    free.local_addr().unwrap().port()
}

/// Writes the file as the app does on a first Start, then starts the program with exactly
/// `--state-dir <dir>`.
fn start(dir: &std::path::Path, config: &ConnectorConfig) -> Running {
    let made = local_setup::provision_owner(dir, config, "marc-laptop").unwrap();
    let mut child = Command::new(BIN)
        .arg("--state-dir")
        .arg(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    let out = child.stdout.take().unwrap();
    let (sender, lines) = channel();
    std::thread::spawn(move || {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            let _ = sender.send(line);
        }
    });
    Running {
        child,
        lines,
        address: config.listen.clone().unwrap(),
        made,
        seen: Vec::new(),
    }
}

impl Running {
    /// Connects as the app's owner; the program may still be starting, so a refused connection
    /// is tried again until the deadline. The wait between tries is the journal channel's.
    fn owner(&mut self) -> Connection {
        let until = Instant::now() + WAIT;
        loop {
            match open_paired(
                &self.address,
                self.made.spki,
                &self.made.token,
                CONNECT_TIMEOUT,
            ) {
                Ok((connection, _)) => return connection,
                Err(e) if Instant::now() >= until => panic!("{e:?} in {:?}", self.seen),
                Err(_) => {
                    if let Ok(line) = self.lines.recv_timeout(Duration::from_millis(20)) {
                        self.seen.push(line);
                    }
                }
            }
        }
    }

    /// Every line the program printed until it ended.
    fn rest(&mut self) -> Vec<String> {
        let mut all = std::mem::take(&mut self.seen);
        all.extend(self.lines.iter());
        all
    }
}

fn wait_state(c: &mut Connection, state: State) {
    let until = Instant::now() + WAIT;
    loop {
        let m = c.recv_message(until);
        if let Message::Status { state: s, .. } = m.unwrap()
            && s == state
        {
            return;
        }
    }
}

fn code_of(m: &Message) -> Option<ErrorCode> {
    match m {
        Message::Error { code, .. } => Some(*code),
        _ => None,
    }
}

#[test]
fn the_app_written_file_starts_configured_and_an_owners_shutdown_ends_it_with_0() {
    let dir = tempfile::tempdir().unwrap();
    let mut running = start(dir.path(), &config(free_port(), 20));
    let mut owner = running.owner();
    assert_eq!(
        owner.session,
        Some(("marc-laptop".into(), curvyo_connector_core::Role::Owner))
    );
    // Configured mode, no maintenance window (criterion 16).
    assert!(matches!(
        owner.greeting.mode,
        Some(ConnectorMode::Configured { .. })
    ));
    assert!(local_setup::is_held(dir.path()));

    let answer = owner
        .request(
            &Message::Shutdown {
                stop_running: false,
            },
            Instant::now() + WAIT,
        )
        .unwrap();
    assert_eq!(answer, Message::ShuttingDown);
    assert_eq!(running.child.wait().unwrap().code(), Some(0));
    assert!(!local_setup::is_held(dir.path()), "the lock is released");
    drop(state_dir::lock(dir.path()).unwrap());
    let lines = running.rest();
    assert_eq!(
        lines.last().map(String::as_str),
        Some("Exiting"),
        "{lines:?}"
    );
    let admin = std::fs::read_to_string(dir.path().join("admin.log"))
        .map(|t| curvyo_connector_core::log_chain::entries(&t))
        .unwrap();
    assert!(admin.contains("\tshutdown\tmarc-laptop\t\t\n"), "{admin}");
    assert!(
        admin.contains("\tconfigured\tmarc-laptop\t\tlocal file\n"),
        "{admin}"
    );
}

#[test]
fn shutdown_during_a_job_is_wrong_state_until_stop_running_then_it_stops_safely() {
    let dir = tempfile::tempdir().unwrap();
    // One line a second: the job outlives the test's messages.
    let mut running = start(dir.path(), &config(free_port(), 1));
    let mut owner = running.owner();
    let job = owner
        .send_job("long.gcode", JOB, Instant::now() + WAIT)
        .unwrap();
    owner.send(&Message::Start { job_id: job.job_id }).unwrap();
    wait_state(&mut owner, State::Running);

    let refused = owner
        .request(
            &Message::Shutdown {
                stop_running: false,
            },
            Instant::now() + WAIT,
        )
        .unwrap();
    assert_eq!(
        code_of(&refused),
        Some(ErrorCode::WrongState),
        "{refused:?}"
    );
    owner.send(&Message::GetStatus).unwrap();
    wait_state(&mut owner, State::Running);

    let answer = owner
        .request(
            &Message::Shutdown { stop_running: true },
            Instant::now() + WAIT,
        )
        .unwrap();
    assert_eq!(answer, Message::ShuttingDown);
    assert_eq!(running.child.wait().unwrap().code(), Some(0));
    let lines = running.rest();
    assert!(
        lines.iter().any(|l| l == "Stopping long.gcode"),
        "the SIGTERM path ran: {lines:?}"
    );
    assert!(!local_setup::is_held(dir.path()));
}

#[test]
fn require_home_and_the_log_level_come_from_the_file_alone() {
    let dir = tempfile::tempdir().unwrap();
    let mut file = config(free_port(), 5000);
    file.machines[0].require_home = true;
    file.log_level = LogLevel::Error;
    let mut running = start(dir.path(), &file);
    let mut owner = running.owner();
    let job = owner
        .send_job("sign.gcode", JOB, Instant::now() + WAIT)
        .unwrap();
    wait_state(&mut owner, State::Ready);
    let refused = owner
        .request(
            &Message::Start { job_id: job.job_id },
            Instant::now() + WAIT,
        )
        .unwrap();
    assert_eq!(
        code_of(&refused),
        Some(ErrorCode::HomeRequired),
        "{refused:?}"
    );
    owner.send(&Message::Home).unwrap();
    wait_state(&mut owner, State::Homing);
    wait_state(&mut owner, State::Ready);
    owner.send(&Message::Start { job_id: job.job_id }).unwrap();
    wait_state(
        &mut owner,
        State::Done {
            result: curvyo_connector_core::JobResult::Completed,
        },
    );
    let answer = owner
        .request(
            &Message::Shutdown {
                stop_running: false,
            },
            Instant::now() + WAIT,
        )
        .unwrap();
    assert_eq!(answer, Message::ShuttingDown);
    assert_eq!(running.child.wait().unwrap().code(), Some(0));
    // At `error` nothing of the journal is printed: no banner, no job lines, no "Exiting".
    let lines = running.rest();
    assert_eq!(lines, Vec::<String>::new(), "{lines:?}");
}
