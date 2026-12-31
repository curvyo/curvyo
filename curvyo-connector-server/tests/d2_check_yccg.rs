//! `specs/yccg-cloud` stage d2c's end, the d2 check (plan D2c.7; criteria 87, 90, 94 connector
//! and `S`): a real `curvyo-sync-server` process `S` and a real connector process `K` with the
//! fake controller, driven by the headless app of `curvyo-connector-io`'s tests. The owner enrols
//! `K` with the one-time code, opens a channel through `S`, sends and starts a job, and it
//! completes; `admin rooms` on `S` shows the connector online. Then the connector and `S` part of
//! the penetration checklist of adrs.md §d.4: neither process crashes and no job starts.
//!
//! Everything runs over loopback: a headless client in a network namespace of its own needs a
//! veth pair into the namespace of `S`, which needs root; the spec's own-namespace run stays
//! manual (plan D2c.7 note).
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../../curvyo-connector-io/tests/common/cloud_relay.rs"]
pub(crate) mod cloud_relay;

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use cloud_relay::{App, Cloud, Joiner, ROOM, hello_refusal, identity};
use curvyo_connector_core::{
    ConnectorConfig, ConnectorMachine, ControllerConfig, JobKind, JobResult, JobShape, Message,
    State, Uuid, job_messages,
};
use curvyo_connector_io::client::{CONNECT_TIMEOUT, Connection, connect, open_paired};
use curvyo_connector_io::pin_verifier::PinMode;
use curvyo_connector_io::token::Token;
use curvyo_crypto_core::Identity;
use curvyo_sync_core::{
    CHANNEL_BODY_MAX, ChannelReason, ClientFrame, PROTOCOL_TAGS, PairEvent, RefusalReason,
};

const BIN: &str = env!("CARGO_BIN_EXE_curvyo-connector-server");
pub(crate) const WAIT: Duration = Duration::from_secs(30);
/// The owner's headless app.
pub(crate) const OWNER: u8 = 1;
const TEXT: &str = "G0 X1\nG1 X2 F100\nG1 X3\n";

/// The server binary: built next to this crate's binary by a workspace test build.
pub(crate) fn sync_server_bin() -> PathBuf {
    let path = Path::new(BIN).with_file_name("curvyo-sync-server");
    assert!(
        path.exists(),
        "{} is not built: run the workspace's tests (cargo nextest run --workspace)",
        path.display()
    );
    path
}

/// A child process and its stdout lines.
pub(crate) struct Process {
    child: Child,
    lines: Receiver<String>,
    seen: Vec<String>,
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Process {
    pub(crate) fn spawn(command: &mut Command) -> Self {
        let mut child = command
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
        Self {
            child,
            lines,
            seen: Vec::new(),
        }
    }

    pub(crate) fn line_until(&mut self, want: impl Fn(&str) -> bool) -> String {
        let until = Instant::now() + WAIT;
        while Instant::now() < until {
            if let Ok(line) = self.lines.recv_timeout(Duration::from_millis(50)) {
                self.seen.push(line.clone());
                if want(&line) {
                    return line;
                }
            }
        }
        panic!("no such line in {:?}", self.seen);
    }

    /// Every stdout line so far.
    pub(crate) fn lines(&mut self) -> Vec<String> {
        while let Ok(line) = self.lines.recv_timeout(Duration::from_millis(200)) {
            self.seen.push(line);
        }
        self.seen.clone()
    }

    pub(crate) fn alive(&mut self) -> bool {
        self.child.try_wait().unwrap().is_none()
    }

    /// SIGTERM, then the exit.
    pub(crate) fn stop(mut self) {
        let _ = Command::new("kill")
            .arg("-TERM")
            .arg(self.child.id().to_string())
            .status();
        let until = Instant::now() + WAIT;
        while self.alive() {
            assert!(Instant::now() < until, "the process does not exit");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

fn free_port() -> u16 {
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    free.local_addr().unwrap().port()
}

/// The bearer token of `S`'s metrics endpoint (criterion 108's scrape).
pub(crate) const METRICS_TOKEN: &str = "metrics-token-of-the-d2-check";

/// `S` on a free loopback port with its data directory and its metrics endpoint on another free
/// loopback port (the token in `secrets`); its `ws://` address and the metrics address.
pub(crate) fn sync_server(data: &Path, secrets: &Path) -> (Process, String, String) {
    let token = secrets.join("metrics-token");
    std::fs::write(&token, METRICS_TOKEN).unwrap();
    let mut server = Process::spawn(
        Command::new(sync_server_bin())
            .args(["--listen", "127.0.0.1:0", "--data"])
            .arg(data)
            .env("CURVYO_SYNC_METRICS_LISTEN", "127.0.0.1:0")
            .env("CURVYO_SYNC_METRICS_TOKEN_FILE", &token),
    );
    let field = |line: &str, event: &str| {
        let (_, rest) = line.split_once(event).unwrap();
        rest.split(' ').next().unwrap().to_owned()
    };
    // Either line may come first.
    let mut find = |event: &str| match server.seen.iter().find(|l| l.contains(event)) {
        Some(line) => field(line, event),
        None => field(&server.line_until(|l| l.contains(event)), event),
    };
    let metrics = find(" event=metrics address=");
    let addr = find(" event=listening address=");
    (server, format!("ws://{addr}"), metrics)
}

pub(crate) fn connector(state: &Path) -> (Process, String) {
    let mut k = Process::spawn(
        Command::new(BIN)
            .args(["--listen", "127.0.0.1:0", "--state-dir"])
            .arg(state),
    );
    let line = k.line_until(|l| l.starts_with("Listening on "));
    let address = line["Listening on ".len()..].to_owned();
    (k, address)
}

fn fake(listen: String) -> ConnectorConfig {
    ConnectorConfig {
        machines: vec![ConnectorMachine {
            id: None,
            name: "workshop-laser".into(),
            require_home: false,
            fixed: false,
            controller: ControllerConfig::Fake {
                lines_per_second: 200,
                alarm_at_line: None,
                spindle: false,
            },
            addons: Vec::new(),
            locks: std::collections::BTreeMap::new(),
            inputs: Vec::new(),
        }],
        format: 1,
        name: "workshop-laser".into(),
        owner: Some("Marc".into()),
        listen: Some(listen),
        log_level: curvyo_connector_core::LogLevel::Info,
        advertise: false,
    }
}

/// The next message `pick` takes on `owner`.
pub(crate) fn next(owner: &mut Connection, what: &str, pick: impl Fn(&Message) -> bool) -> Message {
    let until = Instant::now() + WAIT;
    loop {
        let message = owner
            .recv_message(until)
            .unwrap_or_else(|e| panic!("no {what}: {e}"));
        if pick(&message) {
            return message;
        }
    }
}

/// `S` and `K` running, `K` enrolled in the owner's machine room on `S` with the one-time code,
/// the owner's app holding a channel to it.
pub(crate) struct D2 {
    // Fields drop in order: the app first, the processes last.
    pub(crate) app: App,
    pub(crate) cloud: Cloud,
    pub(crate) connector_identity: Identity,
    _owner: Connection,
    pub(crate) k: Process,
    pub(crate) s: Process,
    pub(crate) data: tempfile::TempDir,
    pub(crate) state: tempfile::TempDir,
    /// `S`'s metrics endpoint (`127.0.0.1:<port>`), token [`METRICS_TOKEN`].
    pub(crate) metrics: String,
    _secrets: tempfile::TempDir,
}

impl D2 {
    pub(crate) fn start() -> Self {
        Self::start_via(str::to_owned)
    }

    /// As [`D2::start`], with the app and the connector dialling `front(S's address)`, a hop in
    /// front of `S` (the marker run's capture).
    pub(crate) fn start_via(front: impl FnOnce(&str) -> String) -> Self {
        let data = tempfile::tempdir().unwrap();
        let state = tempfile::tempdir().unwrap();
        let secrets = tempfile::tempdir().unwrap();
        let (s, url, metrics) = sync_server(data.path(), secrets.path());
        let url = front(&url);
        // K configured on the LAN (maintenance), then started again configured.
        let (k, address) = connector(state.path());
        let mut setup = connect(&address, PinMode::Capture, CONNECT_TIMEOUT).unwrap();
        let listen = format!("127.0.0.1:{}", free_port());
        let answer = setup
            .request(
                &Message::ApplyConfig {
                    config: fake(listen.clone()),
                    client_name: "curvyoctl@test".into(),
                },
                Instant::now() + WAIT,
            )
            .unwrap();
        let Message::ConfigApplied {
            token: Some(token), ..
        } = answer
        else {
            panic!("{answer:?}");
        };
        let token = Token::from_hex(token.expose()).unwrap();
        let spki = setup.spki;
        drop(setup);
        k.stop();
        let (k, address) = connector(state.path());
        assert_eq!(address, listen);
        let (mut owner, _) = open_paired(&address, spki, &token, CONNECT_TIMEOUT).unwrap();

        // The one-time code (criterion 67), compared on both sides, then the machine welcome.
        owner
            .send(&Message::Enrol {
                url: url.clone(),
                replace: false,
            })
            .unwrap();
        let code = match next(&mut owner, "EnrolCode", |m| {
            matches!(m, Message::EnrolCode { .. } | Message::EnrolFailed { .. })
        }) {
            Message::EnrolCode { code, .. } => code.expose().to_owned(),
            other => panic!("{other:?}"),
        };
        let cloud = Cloud::external(&url);
        let mut joiner = Joiner::join(&cloud, &code, identity(OWNER), "Headless app");
        let Some(PairEvent::Compare { peer, .. }) =
            joiner.wait(|e| matches!(e, PairEvent::Compare { .. }))
        else {
            panic!("no comparison: {:?}", joiner.events);
        };
        next(&mut owner, "EnrolCheck", |m| {
            matches!(m, Message::EnrolCheck { .. })
        });
        let (mut app, genesis) = App::found_for_enrolment(&cloud, identity(OWNER), peer);
        joiner.enrol(ROOM, genesis);
        let enrolled = next(&mut owner, "the enrolment's end", |m| {
            matches!(m, Message::Enrolled { .. } | Message::EnrolFailed { .. })
        });
        assert!(matches!(enrolled, Message::Enrolled { .. }), "{enrolled:?}");
        assert!(
            app.open_when_online("Headless app"),
            "the connector is never reached through S"
        );
        Self {
            app,
            cloud,
            connector_identity: peer,
            _owner: owner,
            k,
            s,
            data,
            state,
            metrics,
            _secrets: secrets,
        }
    }

    /// `S`'s process id.
    pub(crate) fn s_pid(&self) -> u32 {
        self.s.child.id()
    }

    pub(crate) fn jobs_log(&self) -> String {
        let text = std::fs::read_to_string(curvyo_connector_io::machine_dir::path_of(
            self.state.path(),
            "jobs.log",
        ))
        .unwrap_or_default();
        curvyo_connector_core::log_chain::entries(&text)
    }

    /// `curvyo-sync-server admin rooms` on `S`'s data directory.
    pub(crate) fn admin_rooms(&self) -> String {
        let output = Command::new(sync_server_bin())
            .args(["admin", "rooms", "--data"])
            .arg(self.data.path())
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    /// The owner's app sends `TEXT` as `job_id` through its channel and starts it; the state it
    /// ends in.
    pub(crate) fn run_job(&mut self, job_id: Uuid) -> State {
        let (submit, chunks) = job_messages(
            job_id,
            JobShape::laser(JobKind::Job),
            None,
            &[],
            "lid.gcode",
            TEXT,
        );
        self.app.send(&submit);
        for chunk in chunks {
            self.app.send(&chunk);
        }
        self.app
            .wait_for("JobAccepted", |m| matches!(m, Message::JobAccepted { .. }));
        self.app.send(&Message::Start { job_id });
        let done = self.app.wait_for("the job's end", |m| {
            matches!(
                m,
                Message::Status {
                    state: State::Done { .. },
                    ..
                }
            )
        });
        let Message::Status { state, .. } = done else {
            unreachable!()
        };
        state
    }
}

/// Criteria 87, 90 (d2 check, plan D2c.7): enrol with the one-time code, a channel through a real
/// `S`, a job sent and started through it completes; the connector's `jobs.log` names the cloud
/// and the member, and the operator's `admin rooms` shows the connector online since its
/// admission and nothing of the job.
#[test]
fn d2_enrol_open_a_channel_and_a_job_through_a_real_server_completes() {
    let mut d2 = D2::start();
    let state = d2.run_job(Uuid::from_u128(0xd2));
    assert_eq!(
        state,
        State::Done {
            result: JobResult::Completed
        }
    );
    let log = d2.jobs_log();
    assert!(
        log.lines()
            .any(|l| l.contains("\tCompleted\tHeadless app (") && l.contains("\tvia=cloud member=")),
        "{log}"
    );
    let rooms = d2.admin_rooms();
    let line = rooms
        .lines()
        .find(|l| l.starts_with(&curvyo_connector_io::hex::encode(&ROOM.0)))
        .unwrap_or_else(|| panic!("{rooms}"));
    assert!(line.contains("  online since "), "{rooms}");
    assert!(
        rooms.lines().next().unwrap().ends_with("CONNECTOR"),
        "{rooms}"
    );
    assert!(!rooms.contains("lid.gcode"), "{rooms}");
    assert!(d2.k.alive() && d2.s.alive());
}

/// Waits `for_` and says whether the connector authenticated `app` on its channel.
pub(crate) fn authenticated_within(app: &mut App, for_: Duration) -> bool {
    let until = Instant::now() + for_;
    while Instant::now() < until && !app.ended {
        app.pump();
        if app
            .inbox
            .iter()
            .any(|m| matches!(m, Message::Authenticated { .. }))
        {
            return true;
        }
    }
    false
}

/// Criterion 94 (connector and `S`, adrs.md §d.4's checklist as far as it runs headless): a
/// swapped connector key, a replayed Noise message 1, a protocol 5 `Hello` to the machine room,
/// an unknown relay tag, truncated relay frames, an oversized channel body, invalid JSON inside
/// the channel and a message for a closed channel. Neither `K` nor `S` crashes, no job starts,
/// and the owner's app still runs a job afterwards.
#[test]
fn d2_94_the_penetration_checklist_against_k_and_s() {
    let mut d2 = D2::start();
    let peer = d2.connector_identity;

    // Key swap: the connector's member id with another agreement key; the handshake fails.
    let forged = Identity {
        member: peer.member,
        agreement: identity(9).identity().agreement,
    };
    let mut swapped = App::enter_identity(&d2.cloud, identity(OWNER), forged).expect("admitted");
    swapped.open("Swapped");
    assert!(
        !authenticated_within(&mut swapped, Duration::from_secs(3)),
        "a channel to a swapped key"
    );

    // Replay of message 1 on a new channel number of another connection.
    let mut replay = App::enter_identity(&d2.cloud, identity(OWNER), peer).expect("admitted");
    replay.frame(&ClientFrame::ChannelOpen {
        channel: 77,
        target: peer.member,
        handshake: d2.app.last_handshake.clone(),
    });
    assert!(!authenticated_within(&mut replay, Duration::from_secs(2)));

    // Downgrade: a protocol 5 `Hello` to the machine room is refused after its valid proof.
    assert_eq!(
        hello_refusal(&d2.cloud, &identity(OWNER), PROTOCOL_TAGS, 0),
        Some(RefusalReason::Protocol)
    );

    // Bad and truncated relay frames on admitted connections: `S` closes them and goes on.
    let hello = ClientFrame::Hello {
        protocol: curvyo_sync_core::PROTOCOL_MACHINE,
        room: ROOM,
        since_seq: 0,
        identity: identity(OWNER).identity().member,
    }
    .encode();
    let mut bad: Vec<Vec<u8>> = vec![vec![0xff], vec![0xff; 40], Vec::new()];
    bad.extend((1..hello.len()).step_by(7).map(|n| hello[..n].to_vec()));
    for bytes in bad {
        let mut stranger = App::enter_identity(&d2.cloud, identity(OWNER), peer).expect("admitted");
        stranger.raw(bytes);
        stranger.pump();
    }

    // An oversized channel body ends that channel `too-large`.
    let mut big = App::enter_identity(&d2.cloud, identity(OWNER), peer).expect("admitted");
    assert!(big.open_when_online("Big"));
    big.frame(&ClientFrame::ChannelMsg {
        channel: big.channel_number(),
        bytes: vec![0x5a; CHANNEL_BODY_MAX + 1],
    });
    let until = Instant::now() + WAIT;
    while !big.ended {
        assert!(Instant::now() < until, "the oversized body was carried");
        big.pump();
    }
    assert_eq!(big.ended_for, Some(ChannelReason::TooLarge));

    // Invalid JSON inside the channel and a message for a closed number.
    d2.app.send_text("{\"type\":\"Start\",");
    d2.app.send_text("not json at all");
    d2.app.frame(&ClientFrame::ChannelMsg {
        channel: 999,
        bytes: vec![1, 2, 3],
    });
    std::thread::sleep(Duration::from_millis(500));

    assert!(d2.k.alive(), "K crashed");
    assert!(d2.s.alive(), "S crashed");
    assert_eq!(d2.jobs_log().lines().count(), 0, "a job started");
    // The owner's app, on a fresh channel if the JSON ended its own, still runs a job.
    if d2.app.ended {
        assert!(d2.app.open_when_online("Headless app"));
    }
    assert_eq!(
        d2.run_job(Uuid::from_u128(0x94)),
        State::Done {
            result: JobResult::Completed
        }
    );
}
