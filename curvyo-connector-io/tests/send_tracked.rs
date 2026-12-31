//! Sending a job and following it by its id: accepted, refused, a connection that dies before the
//! answer (resolved by a fresh status), a transfer cut mid-way (`specs/0125` S11, S19) and the
//! watcher that ends on an idle connector (B5). Waiting is by status, never by sleep.
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant};

use common::{JOB, WAIT, rig, state_of};
use curvyo_connector_core::{
    JobKind, JobShape, MAX_CHUNK_BYTES, Message, Resolution, SendWatch, State,
};

const LASER: JobShape = JobShape::laser(JobKind::Job);
use curvyo_connector_io::client::{CONNECT_TIMEOUT, ClientError, Connection, open_paired};
use curvyo_connector_io::job_send::new_job_id;
use curvyo_connector_io::record::PairingRecord;
use curvyo_connector_io::send_tracked::{
    SendEnd, SharedWatch, observe_shared, send_tracked, send_tracked_open,
};
use curvyo_connector_io::token::Token;
use curvyo_connector_io::watch::{WatchEvent, watch};

type Opened = Result<(Connection, Message), ClientError>;

fn deadline() -> Instant {
    Instant::now() + WAIT
}

fn shared(id: uuid::Uuid) -> SharedWatch {
    Mutex::new(Some(SendWatch::new(id)))
}

fn opener<'a>(address: &'a str, record: &'a PairingRecord) -> impl FnMut() -> Opened + 'a {
    move || open_paired(address, record.spki, &record.token, CONNECT_TIMEOUT)
}

#[test]
fn an_accepted_send_resolves_once_and_the_connector_holds_the_job() {
    let rig = rig(20);
    let record = rig.pair("Laptop");
    let address = rig.address();
    let id = new_job_id().unwrap();
    let watch = shared(id);
    let end = send_tracked(
        &mut opener(&address, &record),
        &watch,
        "page",
        JOB,
        deadline(),
    )
    .unwrap();
    assert_eq!(end, SendEnd::Resolved(Resolution::Accepted));
    assert!(watch.lock().unwrap().is_none(), "taken by the answer");
    let (_, status) = rig.open(&record);
    assert_eq!(state_of(&status), State::Ready);
    assert_eq!(
        observe_shared(
            &watch,
            &Message::JobAccepted {
                warnings: Vec::new(),
                job_id: id,
                position: None
            }
        ),
        None,
        "a replayed answer commits nothing again"
    );
}

#[test]
fn a_second_send_joins_the_list_and_the_held_job_stays() {
    let rig = rig(20);
    let record = rig.pair("Laptop");
    let address = rig.address();
    let first = shared(new_job_id().unwrap());
    send_tracked(
        &mut opener(&address, &record),
        &first,
        "one",
        JOB,
        deadline(),
    )
    .unwrap();
    let second = shared(new_job_id().unwrap());
    let end = send_tracked(
        &mut opener(&address, &record),
        &second,
        "two",
        JOB,
        deadline(),
    )
    .unwrap();
    assert_eq!(end, SendEnd::Resolved(Resolution::Accepted));
    let (connection, status) = rig.open(&record);
    assert_eq!(state_of(&status), State::Ready);
    let Some(Message::JobList { waiting, .. }) = connection.job_list else {
        panic!("a connection starts with the list");
    };
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0].name, "two");
}

#[test]
fn a_connection_that_died_resolves_by_a_fresh_status_accepted_when_the_job_is_held() {
    let rig = rig(20);
    let record = rig.pair("Laptop");
    let address = rig.address();
    let id = new_job_id().unwrap();
    // The connector holds the job; the app never saw the answer.
    let (mut sender, _) = rig.open(&record);
    sender
        .send_job_with_id(id, "page", JOB, deadline())
        .unwrap();
    drop(sender);
    let watch = shared(id);
    let mut dead = true;
    let mut open = || -> Opened {
        let (mut connection, status) =
            open_paired(&address, record.spki, &record.token, CONNECT_TIMEOUT)?;
        if std::mem::take(&mut dead) {
            connection.close();
        }
        Ok((connection, status))
    };
    let (end, connection) =
        send_tracked_open(&mut open, &watch, LASER, ("page", JOB), deadline()).unwrap();
    assert_eq!(end, SendEnd::Resolved(Resolution::Accepted));
    assert!(
        connection.is_none(),
        "an acceptance read from a fresh status hands back no connection: no Start (0134 S2)"
    );
}

#[test]
fn a_connection_that_died_before_anything_arrived_is_not_received() {
    let rig = rig(20);
    let record = rig.pair("Laptop");
    let address = rig.address();
    let watch = shared(new_job_id().unwrap());
    let mut dead = true;
    let mut open = || -> Opened {
        let (mut connection, status) =
            open_paired(&address, record.spki, &record.token, CONNECT_TIMEOUT)?;
        if std::mem::take(&mut dead) {
            connection.close();
        }
        Ok((connection, status))
    };
    let end = send_tracked(&mut open, &watch, "page", JOB, deadline()).unwrap();
    assert_eq!(end, SendEnd::Resolved(Resolution::NotReceived));
}

#[test]
fn a_dead_connector_after_the_cut_leaves_the_send_unresolved_for_the_watcher() {
    let rig = rig(20);
    let record = rig.pair("Laptop");
    let address = rig.address();
    let id = new_job_id().unwrap();
    let watch = shared(id);
    let mut tries = 0;
    let mut open = || -> Opened {
        tries += 1;
        if tries > 1 {
            return Err(ClientError::Unreachable(address.clone()));
        }
        let (mut connection, status) =
            open_paired(&address, record.spki, &record.token, CONNECT_TIMEOUT)?;
        connection.close();
        Ok((connection, status))
    };
    let end = send_tracked(&mut open, &watch, "page", JOB, deadline()).unwrap();
    assert!(matches!(end, SendEnd::Unresolved(_)), "{end:?}");
    // The watcher's later status decides, once.
    let status = Message::Status {
        state: State::Idle,
        job: None,
        position: None,
        alarm: None,
        detail: None,
        pause_pending: false,
        requested_by: None,
        job_name: None,
        sent_by: None,
        homed: false,
        machine_position: None,
        work_offset: None,
        frame_id: None,
        target: None,
        tool_change: None,
        addon_failure: None,
        hook_armed: false,
        stopped_at: None,
        wait: None,
        change: None,
        exit_after_job: false,
        stopped_by: None,
    };
    assert_eq!(
        observe_shared(&watch, &status),
        Some(Resolution::NotReceived)
    );
    assert_eq!(observe_shared(&watch, &status), None);
}

#[test]
fn s19_a_transfer_cut_mid_way_does_not_leave_the_connector_busy() {
    let rig = rig(20);
    let record = rig.pair("Laptop");
    let address = rig.address();
    // The app announces a job of two chunks, sends one and dies.
    let big = "G1 X1 Y1\n".repeat(MAX_CHUNK_BYTES / 9 + 10);
    let (mut cut, _) = rig.open(&record);
    let cut_id = new_job_id().unwrap();
    cut.send(&Message::SubmitJob {
        job_id: cut_id,
        name: "cut".to_owned(),
        kind: JobKind::Job,
        dialect: curvyo_connector_core::Dialect::Gcode,
        mode: Some(curvyo_connector_core::JobMode::Laser),
        bytes: big.len() as u64,
        sha256: "0".repeat(64),
        step_um: None,
        tools: Vec::new(),
        looped: false,
        replaces: None,
    })
    .unwrap();
    cut.send(&Message::JobChunk {
        job_id: cut_id,
        index: 0,
        text: big[..MAX_CHUNK_BYTES].to_owned(),
    })
    .unwrap();
    drop(cut);
    // The retry is accepted, not answered "Connector busy".
    let watch = shared(new_job_id().unwrap());
    let end = send_tracked(
        &mut opener(&address, &record),
        &watch,
        "page",
        JOB,
        deadline(),
    )
    .unwrap();
    assert_eq!(end, SendEnd::Resolved(Resolution::Accepted));
    let (_, status) = rig.open(&record);
    assert_eq!(state_of(&status), State::Ready);
}

#[test]
fn b5_an_idle_watcher_reports_the_loss_once_and_ends() {
    let rig = rig(20);
    let record = rig.pair("Laptop");
    let address = rig.address();
    let stop = AtomicBool::new(false);
    let (events, seen) = mpsc::channel();
    let token = Token::from_hex(&record.token.to_hex()).unwrap();
    let rig_server = rig.server;
    std::thread::scope(|scope| {
        let handle = scope.spawn(|| {
            watch(
                &address,
                record.spki,
                &token,
                Duration::from_millis(20),
                &stop,
                &|| false,
                |event| {
                    let _ = events.send(event);
                },
            );
        });
        // The machines the connection started with (`specs/0177` criterion 22), then its status.
        assert!(matches!(
            seen.recv_timeout(WAIT).unwrap(),
            WatchEvent::Machines(_)
        ));
        assert!(matches!(
            seen.recv_timeout(WAIT).unwrap(),
            WatchEvent::Status(_)
        ));
        // The list the connection started with follows its first status.
        assert!(matches!(
            seen.recv_timeout(WAIT).unwrap(),
            WatchEvent::JobList(_)
        ));
        // Then the maintenance tasks the watcher asked for (`specs/zxzg-machine-maintenance`).
        assert!(matches!(
            seen.recv_timeout(WAIT).unwrap(),
            WatchEvent::Service(_)
        ));
        // Then the add-ons (`specs/qg91-machine-heads` criterion 43).
        assert!(matches!(
            seen.recv_timeout(WAIT).unwrap(),
            WatchEvent::Addons(_)
        ));
        // Then the machine config (`specs/bkdk-canonical-machine-interface` S1b-C3).
        assert!(matches!(
            seen.recv_timeout(WAIT).unwrap(),
            WatchEvent::MachineConfig(_)
        ));
        // Then the tool table (`specs/cac8` slice 4 criterion 22).
        assert!(matches!(
            seen.recv_timeout(WAIT).unwrap(),
            WatchEvent::ToolTable(_)
        ));
        rig_server.shutdown();
        assert!(matches!(seen.recv_timeout(WAIT).unwrap(), WatchEvent::Lost));
        handle.join().unwrap();
    });
}

#[test]
fn the_accepting_connection_comes_back_open_and_a_refusal_hands_back_none() {
    let rig = rig(20);
    let record = rig.pair("Laptop");
    let address = rig.address();
    let id = new_job_id().unwrap();
    let watch = shared(id);
    let (end, connection) = send_tracked_open(
        &mut opener(&address, &record),
        &watch,
        LASER,
        ("page", JOB),
        deadline(),
    )
    .unwrap();
    assert_eq!(end, SendEnd::Resolved(Resolution::Accepted));
    let mut connection = connection.unwrap();
    let answer = connection
        .command(&Message::Start { job_id: id }, State::Ready)
        .unwrap();
    assert!(
        matches!(
            answer,
            Some(Message::Status {
                state: State::Running,
                ..
            })
        ),
        "{answer:?}"
    );
    let refused = shared(new_job_id().unwrap());
    let (end, connection) = send_tracked_open(
        &mut opener(&address, &record),
        &refused,
        LASER,
        ("two", JOB),
        deadline(),
    )
    .unwrap();
    // `specs/0132`: a send behind a running job is listed; its sender does not start it.
    assert_eq!(end, SendEnd::Resolved(Resolution::Accepted));
    assert!(connection.is_none());
}
