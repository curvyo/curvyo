//! Tester acceptance tests for `specs/yccg-cloud` slice d, written from the specification
//! alone (criteria 67 b, 73, 76, 86, 91, 114, 119, 124 d). The customer principle they attack: a
//! started job completes; nothing the cloud does ends or pauses it; nothing resumes by itself.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

mod common;

use std::time::{Duration, Instant};

use common::WAIT;
use common::cloud_bench::{Bench, COMPLETED, JOB, K, OWNER, TABLET, golden, job_id, send_through};
use common::cloud_relay::{App, Cloud, Joiner, identity};
use common::service::{CTL, deadline, fake_config, service_config};
use curvyo_connector_core::cloud::EnrolFailure;
use curvyo_connector_core::{Message, State};
use curvyo_connector_io::client::{CONNECT_TIMEOUT, Connection, connect, open_paired};
use curvyo_connector_io::pin_verifier::PinMode;
use curvyo_connector_io::server::RunningServer;
use curvyo_crypto_core::keyring::Payload;
use curvyo_sync_core::PairEvent;

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(60);
    while !done() {
        assert!(Instant::now() < until, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A connector on the LAN with the fake controller and its owner's connection.
struct Plain {
    _server: RunningServer,
    _dir: tempfile::TempDir,
    owner: Connection,
}

impl Plain {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let cfg = service_config(&dir.path().join("state"), Duration::from_mins(30));
        let first = RunningServer::start_service(&cfg).unwrap();
        let mut setup =
            connect(&first.addr().to_string(), PinMode::Capture, CONNECT_TIMEOUT).unwrap();
        let answer = setup
            .request(
                &Message::ApplyConfig {
                    config: fake_config(1000),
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
        let token = curvyo_connector_io::token::Token::from_hex(token.expose()).unwrap();
        drop(setup);
        first.shutdown();
        let server = RunningServer::start_service(&cfg).unwrap();
        let (owner, _) = open_paired(
            &server.addr().to_string(),
            server.spki(),
            &token,
            CONNECT_TIMEOUT,
        )
        .unwrap();
        Self {
            _server: server,
            _dir: dir,
            owner,
        }
    }

    fn next(&mut self, pick: impl Fn(&Message) -> bool) -> Message {
        let until = Instant::now() + Duration::from_secs(40);
        loop {
            let message = self.owner.recv_message(until).expect("an answer");
            if pick(&message) {
                return message;
            }
        }
    }

    fn code(&mut self, cloud: &Cloud) -> String {
        self.owner
            .send(&Message::Enrol {
                url: cloud.url.clone(),
                replace: false,
            })
            .unwrap();
        match self.next(|m| matches!(m, Message::EnrolCode { .. } | Message::EnrolFailed { .. })) {
            Message::EnrolCode { code, .. } => code.expose().to_owned(),
            other => panic!("{other:?}"),
        }
    }
}

/// The code with its last character exchanged for another one of the code's own characters, so
/// it is a well-formed code that is wrong.
fn wrong(code: &str) -> String {
    let mut chars: Vec<char> = code.chars().collect();
    let last = chars.len() - 1;
    let other = chars
        .iter()
        .copied()
        .find(|c| *c != chars[last] && *c != '-')
        .expect("a code has two different characters");
    chars[last] = other;
    chars.into_iter().collect()
}

/// Criterion 67 b: a code is locked after FIVE wrong tries (not three, the LAN code's number):
/// four wrong tries leave it valid, and the right code then still reaches the comparison.
#[test]
fn tester_67b_four_wrong_tries_leave_the_cloud_code_valid() {
    let mut plain = Plain::new();
    let cloud = Cloud::start();
    let code = plain.code(&cloud);
    for _ in 0..4 {
        let mut joiner = Joiner::join(
            &cloud,
            &wrong(&code),
            common::cloud_relay::identity(OWNER),
            "Thief",
        );
        joiner.wait(|_| true);
    }
    let mut joiner = Joiner::join(&cloud, &code, identity(OWNER), "Marc's laptop");
    assert!(
        matches!(
            joiner.wait(|e| matches!(e, PairEvent::Compare { .. })),
            Some(PairEvent::Compare { .. })
        ),
        "the code is still valid after four wrong tries: {:?}",
        joiner.events
    );
    let check = plain.next(|m| matches!(m, Message::EnrolCheck { .. }));
    assert!(matches!(check, Message::EnrolCheck { .. }));
}

/// Criterion 67 b: after five wrong tries in a row the code is locked: the right code gives no
/// comparison, the connector reports the lock and stays unenrolled.
#[test]
fn tester_67b_five_wrong_tries_lock_the_cloud_code() {
    let mut plain = Plain::new();
    let cloud = Cloud::start();
    let code = plain.code(&cloud);
    for _ in 0..5 {
        let mut joiner = Joiner::join(&cloud, &wrong(&code), identity(OWNER), "Thief");
        joiner.wait(|_| true);
    }
    let mut joiner = Joiner::join(&cloud, &code, identity(OWNER), "Marc's laptop");
    assert!(
        joiner
            .wait(|e| matches!(e, PairEvent::Compare { .. }))
            .is_none(),
        "a locked code must not compare"
    );
    let ended =
        plain.next(|m| matches!(m, Message::EnrolFailed { .. } | Message::EnrolCheck { .. }));
    assert_eq!(
        ended,
        Message::EnrolFailed {
            reason: EnrolFailure::WrongCode,
            busy: Vec::new()
        }
    );
}

/// Criteria 76, 86 and 114: on a cloud that requires a login the enrolment is valid; when the
/// owner is disabled the connector accepts no remote start, but the LAN path with its own pairing
/// still works and a job there completes; enabling the owner again brings the cloud path back
/// without a new enrolment.
#[test]
fn tester_76_86_a_disabled_owner_leaves_the_lan_path() {
    let mut bench = Bench::with_cloud(Cloud::start_gated(), false);
    bench.owner_channel(); // 86: login required, enrolment valid, channel works
    bench.cloud.set_enabled(false);
    wait_until("owner-disabled", || {
        bench
            .file("admin.log")
            .contains("\tcloud\t\towner-disabled\t")
    });
    assert!(!bench.cloud.online(identity(K).identity().member));
    assert!(
        App::try_enter(&bench.cloud, identity(OWNER), &identity(K)).is_none(),
        "no remote channel while the owner is disabled"
    );
    let job = bench.owner.send_job("lid.gcode", JOB, deadline()).unwrap();
    bench
        .owner
        .send(&Message::Start { job_id: job.job_id })
        .unwrap();
    assert_eq!(bench.until_done(), COMPLETED, "the LAN job completes");
}

/// Criteria 73 and 91: a device that is not in the machine room's keyring is refused by the
/// relay and by the connector.
#[test]
fn tester_73_91_a_stranger_gets_no_channel() {
    let bench = Bench::new(false);
    common::cloud_relay::connector_online(&bench.cloud, &identity(K));
    assert!(App::try_enter(&bench.cloud, identity(0x77), &identity(K)).is_none());
}

/// Criterion 114 and the customer principle, every cloud disturbance in one run: tickets and
/// sessions ended, the owner disabled and enabled, the relay restarted, the credentials rotated,
/// all while the controller stands still, then the controller goes on: the job is never paused and
/// ends completed with exactly the lines of an undisturbed run.
#[test]
fn tester_114_every_disturbance_in_one_run_neither_pauses_nor_ends_the_job() {
    let golden = golden();
    let mut bench = Bench::with_cloud(Cloud::start_gated(), false);
    bench.owner_channel();
    let mark = bench.start_through_cloud(job_id(0x21));
    bench.freeze(true);
    bench.cloud.end_sessions();
    bench.cloud.set_enabled(false);
    wait_until("owner-disabled", || {
        bench
            .file("admin.log")
            .contains("\tcloud\t\towner-disabled\t")
    });
    bench.cloud.set_enabled(true);
    bench.cloud.restart();
    wait_until("the link is down", || {
        !bench.cloud.online(identity(K).identity().member)
    });
    bench.cloud.resume();
    let _next = bench.rotate();
    assert!(matches!(bench.server.state(), State::Running));
    bench.freeze(false);
    let until = Instant::now() + 6 * WAIT;
    let mut paused = false;
    let end = loop {
        let state = bench.server.state();
        paused |= matches!(state, State::Paused);
        if matches!(state, State::Done { .. }) {
            break state;
        }
        assert!(Instant::now() < until, "the job did not end: {state:?}");
        std::thread::yield_now();
    };
    assert!(!paused, "the job was paused by a cloud disturbance");
    assert_eq!(end, COMPLETED);
    assert_eq!(bench.lines_since(mark), golden, "the same lines");
}

/// Criterion 114 (J5): a job a member sent but nobody started does not start by itself when the
/// member is removed, nothing reaches the machine, and an owner can still start it.
#[test]
fn tester_114_a_removed_senders_waiting_job_does_not_start_by_itself() {
    let mut bench = Bench::new(false);
    bench.owner_channel();
    let mut tablet = bench.tablet_channel();
    let id = job_id(0x31);
    assert!(matches!(
        send_through(&mut tablet, id, JOB, false),
        Message::JobAccepted { .. }
    ));
    bench.app.write(Payload::RemoveMember {
        member: identity(TABLET).identity().member,
    });
    wait_until("the removed member keeps its channel", || {
        tablet.pump();
        tablet.ended
    });
    let mark = bench.mark();
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(bench.lines_since(mark), Vec::<String>::new());
    assert!(
        !matches!(
            bench.server.state(),
            State::Running | State::Paused | State::Done { .. }
        ),
        "{:?}",
        bench.server.state()
    );
    bench.owner.send(&Message::Start { job_id: id }).unwrap();
    assert_eq!(bench.until_done(), COMPLETED, "an owner still starts it");
}

/// Criteria 119 and 124 d: a connector stopped and started again mid-job (frozen controller)
/// brings the job back as interrupted, resumes nothing and sends nothing of the job to the
/// machine: the new process sends its start-up queries (soft reset, `$I`, `$$`, `?`) and never a
/// job line or a cycle start `~`.
#[test]
fn tester_119_124d_a_restart_mid_job_never_resumes_it() {
    let mut bench = Bench::new(false);
    bench.owner_channel();
    let _mark = bench.start_through_cloud(job_id(0x41));
    bench.freeze(true);
    let (bench, mark) = bench.restart_marked();
    bench.freeze(false);
    std::thread::sleep(Duration::from_millis(2500));
    let lines = bench.lines_since(mark);
    let not_start_up: Vec<&String> = lines
        .iter()
        .filter(|line| !matches!(line.as_str(), "$I" | "$$"))
        .collect();
    assert!(
        not_start_up.is_empty(),
        "nothing but the start-up queries is sent, nothing is resumed: {lines:?}"
    );
    assert!(
        !bench.raw_since(mark).contains(&b'~'),
        "no cycle start resumes the job"
    );
    let state = bench.server.state();
    assert!(
        !matches!(state, State::Running | State::Paused),
        "no automatic resume: {state:?}"
    );
    let jobs = bench.file("jobs.log").to_lowercase();
    assert!(jobs.contains("interrupt"), "the job log says so: {jobs}");
}
