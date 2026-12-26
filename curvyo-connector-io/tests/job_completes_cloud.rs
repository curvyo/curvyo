//! `specs/yccg-cloud` "a started job completes", the cloud half (plan D2b.5; criteria 68, 72,
//! 82, 88, 93, 113 cloud, 114 cloud rows, 116; ADR m3wr J0, J2, J5): a connector run as a service
//! with its grbl-serial controller on the virtual GRBL and an in-process relay as its cloud. A job
//! started through a Noise channel runs to its end through a lost cloud link and a relay restart
//! with the same lines the undisturbed LAN run sent; the owner reaches the connector again after
//! the restart without enrolling.
//!
//! Stage d2c adds the keyring rows (criteria 74, 75): a removal an owner hands the connector on
//! the LAN while the cloud withholds it ends the member's channel, and a cloud serving an older
//! keyring than `cloud/keyring.bin` holds is refused.
//!
//! The bench (`tests/common/cloud_bench.rs`) holds the enrolled state as a fixture.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::{Duration, Instant};

use common::cloud_bench::{
    Bench, COMPLETED, JOB, K, MID_JOB, OWNER, TABLET, cfg_for, golden, job_id, send_through,
};
use common::cloud_relay::{App, Cloud, ROOM, identity};
use common::service::deadline;
use common::{WAIT, line_of, state_of, wait_for};
use curvyo_connector_core::{JobKind, JobShape, Message, RejectReason, Role, State, job_messages};
use curvyo_connector_io::cloud::{CloudLink, LinkState, files};
use curvyo_connector_io::server::RunningServer;
use curvyo_crypto_core::keyring::{Payload, Role as RoomRole};

/// Criterion 68 (plan D2b.1): with the cloud unreachable the connector keeps dialling and the
/// local network works as before: a LAN job completes.
#[test]
fn cloud_68_the_lan_is_unchanged_while_the_cloud_is_unreachable() {
    let mut bench = Bench::new(true);
    let job = bench.owner.send_job("lid.gcode", JOB, deadline()).unwrap();
    bench
        .owner
        .send(&Message::Start { job_id: job.job_id })
        .unwrap();
    assert_eq!(bench.until_done(), COMPLETED);
    assert!(
        bench.file("admin.log").contains("\tcloud\t\tconnecting\t"),
        "{}",
        bench.file("admin.log")
    );
}

/// Criteria 82 and 114 (cloud rows: link cut, relay restart 1012) and 116, J2: a job sent and
/// started through the cloud runs on while the relay restarts and the link is lost, and the
/// machine receives the LAN golden's lines; after the restart the owner's app reaches the
/// connector again without enrolling and sees the job's end.
#[test]
fn cloud_82_114_116_a_job_started_through_the_cloud_completes_through_a_relay_restart() {
    let golden = golden();
    let mut bench = Bench::new(false);
    bench.owner_channel();
    let id = job_id(1);
    assert!(matches!(
        send_through(&mut bench.app, id, JOB, false),
        Message::JobAccepted { .. }
    ));
    let mark = bench.mark();
    bench.app.send(&Message::Start { job_id: id });
    wait_for(&mut bench.owner, |s| {
        state_of(s) == State::Running && line_of(s) >= MID_JOB
    });
    bench.freeze(true);
    bench.cloud.restart();
    let until = Instant::now() + WAIT;
    while bench.cloud.online(identity(K).identity().member) {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(matches!(bench.server.state(), State::Running));
    bench.cloud.resume();
    bench.freeze(false);
    assert_eq!(bench.until_done(), COMPLETED, "the job completes");
    assert_eq!(bench.lines_since(mark), golden, "the same lines");
    // 116: the same enrolment, a fresh channel.
    bench.app = App::enter(&bench.cloud, identity(OWNER), &identity(K));
    bench.owner_channel();
    bench.app.send(&Message::GetStatus);
    let status = bench
        .app
        .wait_for("Status", |m| matches!(m, Message::Status { .. }));
    assert_eq!(state_of(&status), COMPLETED);
}

/// Criterion 113 (cloud, connector side), J0: through the channel a transfer cut at half its
/// chunks and a job with one byte changed are refused, Start finds no job, nothing reaches the
/// machine.
#[test]
fn cloud_113_a_cut_transfer_and_a_changed_byte_are_refused_through_the_channel() {
    let mut bench = Bench::new(false);
    bench.owner_channel();
    let mark = bench.mark();
    let id = job_id(2);
    let (submit, chunks) = job_messages(
        id,
        JobShape::laser(JobKind::Job),
        None,
        &[],
        "lid.gcode",
        JOB,
    );
    bench.app.send(&submit);
    for chunk in chunks.iter().take(chunks.len() / 2) {
        bench.app.send(chunk);
    }
    // The channel ends as the app's link would: the half-received job is dropped.
    bench.app = App::enter(&bench.cloud, identity(OWNER), &identity(K));
    bench.owner_channel();
    bench.app.send(&Message::Start { job_id: id });
    bench.app.wait_for("the refusal of Start", |m| {
        matches!(m, Message::Error { .. })
    });
    let flipped = JOB.replacen("G1", "G2", 1);
    let id = job_id(3);
    let (submit, _) = job_messages(
        id,
        JobShape::laser(JobKind::Job),
        None,
        &[],
        "lid.gcode",
        JOB,
    );
    let (_, chunks) = job_messages(
        id,
        JobShape::laser(JobKind::Job),
        None,
        &[],
        "lid.gcode",
        &flipped,
    );
    bench.app.send(&submit);
    for chunk in &chunks {
        bench.app.send(chunk);
    }
    let answer = bench.app.wait_for(
        "the refusal",
        |m| matches!(m, Message::JobRejected { job_id, .. } if *job_id == id),
    );
    assert!(matches!(
        answer,
        Message::JobRejected {
            reason: RejectReason::HashMismatch,
            ..
        }
    ));
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        bench.lines_since(mark),
        Vec::<String>::new(),
        "nothing reached the machine"
    );
}

/// Criterion 88 (connector): Stop as a priority record overtakes a flood of 500 frames the app
/// queued before it: the connector writes the stop to the machine before the app has read 20
/// answers to the flood (the machine stands still, so nothing but the Stop writes a reset).
#[test]
fn cloud_88_stop_overtakes_a_flood() {
    let mut bench = Bench::new(false);
    bench.owner_channel();
    let id = job_id(4);
    send_through(&mut bench.app, id, JOB, false);
    bench.app.send(&Message::Start { job_id: id });
    wait_for(&mut bench.owner, |s| {
        state_of(s) == State::Running && line_of(s) >= MID_JOB
    });
    bench.freeze(true);
    let mark = bench.mark();
    for _ in 0..500 {
        bench.app.send(&Message::ListPorts);
    }
    bench.app.send_priority(&Message::Stop);
    let stopped = |bench: &Bench| {
        bench.pty.received.lock().unwrap()[mark..]
            .iter()
            .any(|b| matches!(b, b'!' | 0x18))
    };
    let mut answers = 0;
    let until = Instant::now() + WAIT;
    while !stopped(&bench) {
        assert!(Instant::now() < until, "Stop never reached the machine");
        bench.app.pump();
        answers += bench
            .app
            .inbox
            .drain(..)
            .filter(|m| matches!(m, Message::Ports { .. }))
            .count();
    }
    assert!(
        answers < 20,
        "{answers} answers before the Stop reached the machine"
    );
    bench.freeze(false);
    let until = Instant::now() + WAIT;
    while !bench.file("jobs.log").contains("\tStopped\t") {
        assert!(Instant::now() < until, "{}", bench.file("jobs.log"));
        std::thread::yield_now();
    }
}

/// Review M2 (adrs.md §d.2.3, security document E11): a priority record that is neither Stop nor
/// Pause ends the channel `protocol`; it is not handed on (no answer reaches the app) and the
/// running job completes.
#[test]
fn cloud_m2_a_priority_record_that_is_not_stop_or_pause_ends_the_channel_protocol() {
    let mut bench = Bench::new(false);
    bench.owner_channel();
    let id = job_id(5);
    send_through(&mut bench.app, id, JOB, false);
    bench.app.send(&Message::Start { job_id: id });
    wait_for(&mut bench.owner, |s| {
        state_of(s) == State::Running && line_of(s) >= MID_JOB
    });
    bench.app.inbox.clear();
    bench.app.send_priority(&Message::ListPorts);
    let until = Instant::now() + WAIT;
    while !bench.app.ended {
        assert!(Instant::now() < until, "the channel stayed open");
        bench.app.pump();
    }
    assert_eq!(
        bench.app.ended_for,
        Some(curvyo_sync_core::ChannelReason::Protocol)
    );
    assert!(
        !bench
            .app
            .inbox
            .iter()
            .any(|m| matches!(m, Message::Ports { .. })),
        "the record was not handed on"
    );
    assert_eq!(bench.until_done(), COMPLETED, "the job completes");
}

/// Criteria 72 (replay) and 93 (connector side), J5: a replayed announcement of a job that ran is
/// `Busy`; `jobs.log` names the member behind a job through the cloud; a member removed from the
/// room loses its channel and the job it sent completes.
#[test]
fn cloud_72_93_j5_replay_is_busy_the_log_names_the_member_and_removal_leaves_the_job() {
    let mut bench = Bench::new(false);
    bench.owner_channel();
    bench.app.add(&identity(TABLET), RoomRole::Member);
    // The relay reads the owner's entry on its own connection: the tablet enters once it did.
    let until = Instant::now() + WAIT;
    let mut tablet = loop {
        if let Some(app) = App::try_enter(&bench.cloud, identity(TABLET), &identity(K)) {
            break app;
        }
        assert!(Instant::now() < until, "the tablet is never admitted");
    };
    tablet.open("Tablet");
    tablet.wait_for("Authenticated", |m| {
        matches!(
            m,
            Message::Authenticated {
                role: Role::Member,
                ..
            }
        )
    });
    let id = job_id(5);
    assert!(matches!(
        send_through(&mut tablet, id, JOB, false),
        Message::JobAccepted { .. }
    ));
    bench.app.send(&Message::Start { job_id: id });
    wait_for(&mut bench.owner, |s| state_of(s) == State::Running);
    bench.app.write(Payload::RemoveMember {
        member: identity(TABLET).identity().member,
    });
    let until = Instant::now() + Duration::from_secs(60);
    while !tablet.ended {
        assert!(
            Instant::now() < until,
            "the removed member keeps its channel"
        );
        tablet.pump();
    }
    assert_eq!(bench.until_done(), COMPLETED);
    let answer = send_through(&mut bench.app, id, JOB, false);
    assert!(matches!(
        answer,
        Message::JobRejected {
            reason: RejectReason::Busy,
            ..
        }
    ));
    // The owner's app started it: the line names the starting member.
    let member = curvyo_connector_io::hex::encode(&identity(OWNER).identity().member.0[..4]);
    let log = bench.file("jobs.log");
    assert!(
        log.lines().any(|l| l.contains("\tCompleted\tTablet (")
            && l.ends_with(&format!("\tvia=cloud member={member}"))),
        "{log}"
    );
}

/// Criteria 74 and 75 (task D2c.3, withholding cloud): the cloud never forwards the owner's
/// removal of the tablet; the owner hands it to the connector on the LAN (`KeyringEntries`), the
/// connector appends it to `keyring.bin` and the tablet's channel ends at once.
#[test]
fn cloud_75_a_removal_the_cloud_withholds_reaches_the_connector_on_the_lan() {
    let mut bench = Bench::new(false);
    bench.owner_channel();
    let mut tablet = bench.tablet_channel();
    let until = Instant::now() + WAIT;
    while bench.keyring_records() < 2 {
        assert!(
            Instant::now() < until,
            "keyring.bin never holds the AddMember"
        );
        std::thread::yield_now();
    }
    let removal = bench.app.sign_only(Payload::RemoveMember {
        member: identity(TABLET).identity().member,
    });
    bench
        .owner
        .send(&Message::KeyringEntries {
            entries: vec![curvyo_connector_io::hex::encode(&removal.encode().unwrap())],
        })
        .unwrap();
    let until = Instant::now() + WAIT;
    while !tablet.ended {
        assert!(
            Instant::now() < until,
            "the removed member keeps its channel"
        );
        tablet.pump();
    }
    assert_eq!(bench.keyring_records(), 3);
    let answer = bench.owner.request(&Message::GetCloud, deadline()).unwrap();
    assert!(
        matches!(answer, Message::Cloud { state: curvyo_connector_core::cloud::CloudState::Linked, ref room_short, .. } if room_short.as_deref() == Some("c0c0c0c0")),
        "{answer:?}"
    );
}

/// Criterion 75 (rollback): the connector restarted against a cloud that serves only the
/// genesis, while `keyring.bin` also holds the tablet's `AddMember`, takes no channel and says so.
#[test]
fn cloud_75_a_cloud_serving_an_older_keyring_is_refused() {
    let mut bench = Bench::new(false);
    bench.owner_channel();
    let _tablet = bench.tablet_channel();
    let until = Instant::now() + WAIT;
    while bench.keyring_records() < 2 {
        assert!(
            Instant::now() < until,
            "keyring.bin never holds the AddMember"
        );
        std::thread::yield_now();
    }
    let state = bench.dir.path().join("state");
    let Bench { server, cloud, .. } = bench;
    server.shutdown();
    drop(cloud);
    let older = Cloud::start();
    let _owner = App::found(&older, identity(OWNER), &identity(K));
    files::store(
        &state,
        &CloudLink {
            url: older.url.clone(),
            room: ROOM,
            genesis: common::cloud_relay::genesis(&identity(OWNER), &identity(K))
                .try_hash()
                .unwrap()
                .0,
            state: LinkState::Linked,
        },
    )
    .unwrap();
    let again = RunningServer::start_service(&cfg_for(&state)).unwrap();
    let notices = again.take_notices().unwrap();
    let until = Instant::now() + WAIT;
    loop {
        let line = notices
            .recv_timeout(until.saturating_duration_since(Instant::now()))
            .expect("a rollback line");
        if line == curvyo_connector_io::cloud::ROLLBACK_TEXT {
            break;
        }
    }
    again.shutdown();
}

/// Review S6 (2026-12-24): an enrolment that never reached its room (nothing in `keyring.bin`,
/// as after the 30 s `Enrolled` answer and a restart) against a cloud that serves another room's
/// root is reported and `cloud/` is removed; the link does not dial again.
#[test]
fn cloud_s6_a_room_mismatch_before_the_first_admission_removes_the_enrolment() {
    let bench = Bench::new(false);
    let state = bench.dir.path().join("state");
    let Bench { server, cloud, .. } = bench;
    server.shutdown();
    let _ = std::fs::remove_file(state.join("cloud/keyring.bin"));
    files::store(
        &state,
        &CloudLink {
            url: cloud.url.clone(),
            room: ROOM,
            genesis: [0x5e; 32],
            state: LinkState::Linked,
        },
    )
    .unwrap();
    let again = RunningServer::start_service(&cfg_for(&state)).unwrap();
    let notices = again.take_notices().unwrap();
    let until = Instant::now() + WAIT;
    loop {
        let line = notices
            .recv_timeout(until.saturating_duration_since(Instant::now()))
            .expect("the abandoned line");
        if line == curvyo_connector_io::cloud::ABANDONED_TEXT {
            break;
        }
    }
    let until = Instant::now() + WAIT;
    while state.join("cloud").exists() {
        assert!(Instant::now() < until, "cloud/ stays");
        std::thread::yield_now();
    }
    let admin = std::fs::read_to_string(state.join("admin.log")).unwrap();
    assert!(
        admin
            .lines()
            .any(|l| l.contains("\tenrol-failed\t") && l.contains("reason=mismatch")),
        "{admin}"
    );
    again.shutdown();
}
