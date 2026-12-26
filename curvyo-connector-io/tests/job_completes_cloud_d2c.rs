//! `specs/yccg-cloud` "a started job completes", the cloud rows that need stage d2c's owner
//! binding (plan D2b.5's rest; criteria 76, 80, 114 cloud rows, 124 a; ADR m3wr J3, J4, J6, J8,
//! J9, J12): a job started through a Noise channel on the virtual GRBL runs to its end, with the
//! lines of the undisturbed LAN run, while a ticket expires, the sessions end and the owner's
//! account is disabled on the cloud, while the credentials rotate and the room moves to the next
//! identity, while the relay's channel rate refuses the app, and after a first termination signal.
//! Nothing of these pauses or ends the job, and nothing resumes one.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::{Duration, Instant};

use common::cloud_bench::{Bench, COMPLETED, JOB, K, OWNER, golden, job_id};
use common::cloud_relay::{App, Cloud, connector_online_member, identity};
use common::service::deadline;
use common::{WAIT, state_of};
use curvyo_connector_core::cloud::CloudState;
use curvyo_connector_core::{ErrorCode, JobKind, JobShape, Message, State, job_messages};
use curvyo_sync_core::{CHANNEL_OPENS_PER_MINUTE, ChannelReason};

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let until = Instant::now() + WAIT;
    while !done() {
        assert!(Instant::now() < until, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The connector's status as `app` reads it through its channel.
fn status_through(app: &mut App) -> Message {
    app.inbox.clear();
    app.send(&Message::GetStatus);
    app.wait_for("Status", |m| matches!(m, Message::Status { .. }))
}

/// Criteria 76 and 114 (cloud rows: ticket expiry, session expiry, owner disabled), J3, J4, J6:
/// on a cloud that asks for a login, an expired ticket and a ticket of an ended session are
/// refused while the app's admitted connection keeps its channel; the operator disabling the
/// owner's account closes the room's connections and puts the connector in `owner-disabled`;
/// the job started through the cloud completes with the golden lines.
#[test]
fn cloud_114_ticket_and_session_expiry_and_a_disabled_owner_leave_the_job_running() {
    let golden = golden();
    let mut bench = Bench::with_cloud(Cloud::start_gated(), false);
    bench.owner_channel();
    let mark = bench.start_through_cloud(job_id(0x11));
    let expired = bench.cloud.ticket(Duration::ZERO);
    assert!(
        App::enter_with_ticket(
            &bench.cloud,
            identity(OWNER),
            identity(K).identity(),
            expired
        )
        .is_none(),
        "an expired ticket is refused"
    );
    let unredeemed = bench.cloud.ticket(Duration::from_secs(60));
    bench.cloud.end_sessions();
    assert!(
        App::enter_with_ticket(
            &bench.cloud,
            identity(OWNER),
            identity(K).identity(),
            unredeemed
        )
        .is_none(),
        "the ended session's ticket is refused"
    );
    assert_eq!(
        state_of(&status_through(&mut bench.app)),
        State::Running,
        "the admitted app keeps its channel"
    );
    bench.cloud.set_enabled(false);
    wait_until("the connector never says owner-disabled", || {
        bench
            .file("admin.log")
            .contains("\tcloud\t\towner-disabled\t")
    });
    assert!(!bench.cloud.online(identity(K).identity().member));
    assert!(matches!(bench.server.state(), State::Running));
    let cloud = bench.owner.request(&Message::GetCloud, deadline()).unwrap();
    assert!(
        matches!(
            cloud,
            Message::Cloud {
                state: CloudState::OwnerDisabled,
                ..
            }
        ),
        "{cloud:?}"
    );
    assert_eq!(bench.until_done(), COMPLETED, "the job completes");
    assert_eq!(bench.lines_since(mark), golden, "the same lines");
}

/// Criteria 80 (v) and 114 (rotation), J12: Rotate credentials on the LAN while a job runs
/// through the cloud, and the owner's app moving the room to the next identity, end the channels
/// and the link, never the job; the job completes with the golden lines and the owner's app sees
/// its end under the new identity.
#[test]
fn cloud_114_a_rotation_and_the_switch_over_mid_job_leave_the_job_running() {
    let golden = golden();
    let mut bench = Bench::new(false);
    bench.owner_channel();
    let mark = bench.start_through_cloud(job_id(0x12));
    let next = bench.rotate();
    assert!(matches!(bench.server.state(), State::Running));
    bench.move_room(next);
    connector_online_member(&bench.cloud, next.member);
    assert_eq!(bench.until_done(), COMPLETED, "the job completes");
    assert_eq!(bench.lines_since(mark), golden, "the same lines");
    let mut app = App::enter_identity(&bench.cloud, identity(OWNER), next).expect("admitted");
    app.open("Marc's browser");
    app.wait_for("Authenticated", |m| {
        matches!(m, Message::Authenticated { .. })
    });
    assert_eq!(state_of(&status_through(&mut app)), COMPLETED);
}

/// Criterion 114 (rate limits), J8: an app that opens channels faster than the relay's rate
/// (`CHANNEL_OPENS_PER_MINUTE`) gets its next channel ended `rate`; its connection, the
/// connector's link and the job go on, and the job completes with the golden lines.
#[test]
fn cloud_114_the_relays_channel_rate_leaves_the_job_running() {
    let golden = golden();
    let mut bench = Bench::new(false);
    bench.owner_channel();
    let mark = bench.start_through_cloud(job_id(0x13));
    // The first channel is one of the minute's opens.
    for _ in 1..CHANNEL_OPENS_PER_MINUTE {
        bench.app.close_channel();
        bench.app.open("Marc's browser");
    }
    bench.app.close_channel();
    bench.app.open("Marc's browser");
    let until = Instant::now() + WAIT;
    while !bench.app.ended {
        assert!(
            Instant::now() < until,
            "the channel past the rate was taken"
        );
        bench.app.pump();
    }
    assert_eq!(bench.app.ended_for, Some(ChannelReason::Rate));
    assert!(bench.cloud.online(identity(K).identity().member));
    assert!(matches!(bench.server.state(), State::Running));
    assert_eq!(bench.until_done(), COMPLETED, "the job completes");
    assert_eq!(bench.lines_since(mark), golden, "the same lines");
}

/// Criterion 124 a and 114 (first signal), J9: a first termination signal while a job started
/// through the cloud runs lets it finish: the cloud link and the channel stay, the status says
/// the connector exits after the job, a new job through the channel is refused, and the job
/// completes with the golden lines.
#[test]
fn cloud_124_a_first_signal_lets_the_job_through_the_cloud_finish() {
    let golden = golden();
    let mut bench = Bench::new(false);
    bench.owner_channel();
    let mark = bench.start_through_cloud(job_id(0x14));
    assert!(
        bench.server.exit_after_job().is_some(),
        "the job finishes first"
    );
    assert!(bench.cloud.online(identity(K).identity().member));
    bench.app.send(&Message::GetStatus);
    let status = bench.app.wait_for("the exit after the job", |m| {
        matches!(
            m,
            Message::Status {
                exit_after_job: true,
                ..
            }
        )
    });
    assert_eq!(state_of(&status), State::Running, "{status:?}");
    let (submit, _) = job_messages(
        job_id(0x15),
        JobShape::laser(JobKind::Job),
        None,
        &[],
        "lid.gcode",
        JOB,
    );
    bench.app.send(&submit);
    let refused = bench.app.wait_for("the refusal", |m| {
        matches!(m, Message::Error { .. } | Message::JobAccepted { .. })
    });
    assert!(
        matches!(
            refused,
            Message::Error {
                code: ErrorCode::WrongState,
                ..
            }
        ),
        "no new job before the exit: {refused:?}"
    );
    assert_eq!(bench.until_done(), COMPLETED, "the job completes");
    assert_eq!(bench.lines_since(mark), golden, "the same lines");
}
