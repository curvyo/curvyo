//! `specs/0169` criteria 3, 19, 24 (part 1): the owner's `Shutdown`, `require_home` and the log
//! level through a running service with the fake controller. Waiting is by status or channel,
//! never by sleep.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::mpsc::Receiver;

use common::service::{CTL, Service, code_of, deadline, fake_config, service};
use common::{JOB, wait_for, wait_state};
use curvyo_connector_core::{ErrorCode, JobResult, LogLevel, Message, Role, State};
use curvyo_connector_io::client::Connection;
use curvyo_connector_io::hub::ExitReason;

fn configured(lines_per_second: u32) -> (Service, Connection, Receiver<ExitReason>) {
    let s = service();
    let exits = s.server.take_exits().unwrap();
    let (owner, _) = s.setup(lines_per_second);
    (s, owner, exits)
}

fn shutdown(stop_running: bool) -> Message {
    Message::Shutdown { stop_running }
}

#[test]
fn an_idle_connector_answers_shutting_down_and_asks_for_the_exit() {
    let (s, mut owner, exits) = configured(20);
    let answer = owner.request(&shutdown(false), deadline()).unwrap();
    assert_eq!(answer, Message::ShuttingDown);
    assert_eq!(
        exits.recv_timeout(common::WAIT).unwrap(),
        ExitReason::Shutdown { by: CTL.into() }
    );
    let admin = s.file("admin.log");
    assert!(
        admin.contains(&format!("\tshutdown\t{CTL}\t\t\n")),
        "{admin}"
    );
}

#[test]
fn a_member_a_stranger_and_maintenance_mode_cannot_shut_down() {
    let s = service();
    let exits = s.server.take_exits().unwrap();
    // Maintenance mode: the access table answers.
    let mut stranger = s.insecure();
    let answer = stranger.request(&shutdown(true), deadline()).unwrap();
    assert_eq!(code_of(&answer), Some(ErrorCode::Maintenance));
    let (mut owner, _) = s.setup(20);
    let mut stranger = s.insecure();
    let answer = stranger.request(&shutdown(true), deadline()).unwrap();
    assert_eq!(code_of(&answer), Some(ErrorCode::PairingRequired));
    let (_, mut phone) = s.pair(&mut owner, "Phone", Role::Member);
    let answer = phone.request(&shutdown(true), deadline()).unwrap();
    assert_eq!(code_of(&answer), Some(ErrorCode::OwnerRequired));
    assert!(exits.try_recv().is_err(), "nothing asked for an exit");
    assert!(!s.file("admin.log").contains("shutdown"));
}

#[test]
fn a_running_job_is_not_stopped_unless_the_owner_says_so() {
    // One line a second: the job runs for the whole test.
    let (s, mut owner, exits) = configured(1);
    let job = owner.send_job("long.gcode", JOB, deadline()).unwrap();
    owner.send(&Message::Start { job_id: job.job_id }).unwrap();
    wait_state(&mut owner, State::Running);

    let answer = owner.request(&shutdown(false), deadline()).unwrap();
    assert_eq!(code_of(&answer), Some(ErrorCode::WrongState), "{answer:?}");
    assert!(exits.try_recv().is_err(), "no exit was asked for");
    assert!(s.server.take_exits().is_none());
    // The job still runs: a later status says so.
    owner.send(&Message::GetStatus).unwrap();
    wait_state(&mut owner, State::Running);
    assert!(!s.file("admin.log").contains("shutdown"));

    let answer = owner.request(&shutdown(true), deadline()).unwrap();
    assert_eq!(answer, Message::ShuttingDown);
    assert_eq!(
        exits.recv_timeout(common::WAIT).unwrap(),
        ExitReason::Shutdown { by: CTL.into() }
    );
    // The exit path of the program stops the job as on SIGTERM, then the list keeps it (0132).
    assert!(s.server.stop_for_exit().is_some());
    s.server.await_exit_stop();
}

#[test]
fn require_home_refuses_start_until_home_and_leaves_home_alone() {
    let (s, mut owner, _exits) = configured(5000);
    let mut config = fake_config(5000);
    config.machines[0].require_home = true;
    let answer = s.apply(&mut owner, config);
    assert_eq!(
        answer,
        Message::ConfigApplied {
            token: None,
            added: Vec::new(),
        }
    );
    let job = owner.send_job("sign.gcode", JOB, deadline()).unwrap();
    wait_state(&mut owner, State::Ready);

    let refused = owner
        .request(&Message::Start { job_id: job.job_id }, deadline())
        .unwrap();
    assert_eq!(
        code_of(&refused),
        Some(ErrorCode::HomeRequired),
        "{refused:?}"
    );
    assert!(
        matches!(&refused, Message::Error { message, .. } if message == "Home the machine first")
    );
    assert!(
        s.file("jobs.log").is_empty(),
        "no job line, nothing was sent to the controller"
    );

    owner.send(&Message::Home).unwrap();
    wait_state(&mut owner, State::Homing);
    let ready = wait_state(&mut owner, State::Ready);
    assert!(
        matches!(ready, Message::Status { homed: true, .. }),
        "{ready:?}"
    );
    owner.send(&Message::Start { job_id: job.job_id }).unwrap();
    wait_state(
        &mut owner,
        State::Done {
            result: JobResult::Completed,
        },
    );
}

#[test]
fn a_changed_require_home_counts_at_once_and_the_key_off_starts_as_today() {
    let (s, mut owner, _exits) = configured(5000);
    let job = owner.send_job("a.gcode", JOB, deadline()).unwrap();
    wait_state(&mut owner, State::Ready);
    // Off: Start works without Home.
    owner.send(&Message::Start { job_id: job.job_id }).unwrap();
    wait_for(&mut owner, |m| {
        matches!(
            m,
            Message::Status {
                state: State::Done { .. },
                ..
            }
        )
    });
    let mut config = fake_config(5000);
    config.machines[0].require_home = true;
    assert_eq!(
        s.apply(&mut owner, config),
        Message::ConfigApplied {
            token: None,
            added: Vec::new(),
        }
    );
    let admin = s.file("admin.log");
    assert!(admin.contains("\tconfig-changed\t"), "{admin}");
    assert!(admin.contains("require_home"), "{admin}");
    let again = owner.send_job("b.gcode", JOB, deadline()).unwrap();
    wait_state(&mut owner, State::Ready);
    let refused = owner
        .request(
            &Message::Start {
                job_id: again.job_id,
            },
            deadline(),
        )
        .unwrap();
    assert_eq!(code_of(&refused), Some(ErrorCode::HomeRequired));
}

#[test]
fn the_log_level_filters_the_journal_and_debug_adds_the_connections() {
    let s = service();
    let mut config = fake_config(5000);
    let (mut owner, _) = {
        let mut c = s.insecure();
        let Message::ConfigApplied {
            token: Some(token), ..
        } = s.apply(&mut c, config.clone())
        else {
            panic!("not configured");
        };
        (c, token)
    };
    // Info (today's output): "Home sent by" is there, no connection lines.
    owner.send(&Message::Home).unwrap();
    let seen = s.notice_until(|l| l == format!("Home sent by {CTL}"));
    assert!(
        seen.iter().all(|l| !l.starts_with("Connection from")),
        "{seen:?}"
    );
    wait_state(&mut owner, State::Homing);
    wait_state(&mut owner, State::Idle);

    config.log_level = LogLevel::Debug;
    assert_eq!(
        s.apply(&mut owner, config.clone()),
        Message::ConfigApplied {
            token: None,
            added: Vec::new(),
        }
    );
    let mut other = s.insecure();
    drop(other.request(&Message::GetStatus, deadline()));
    other.close();
    let seen = s.notice_until(|l| l.starts_with("Connection from") && l.contains("closed"));
    assert!(
        seen.iter().any(|l| l.contains("opened")) && !seen.iter().any(|l| l.contains("token")),
        "{seen:?}"
    );

    // Error: the info line "Home sent by" is dropped; a refused setup (warn) is dropped too.
    config.log_level = LogLevel::Error;
    assert_eq!(
        s.apply(&mut owner, config),
        Message::ConfigApplied {
            token: None,
            added: Vec::new(),
        }
    );
    let _ = s.notices.try_iter().count();
    owner.send(&Message::Home).unwrap();
    wait_state(&mut owner, State::Homing);
    wait_state(&mut owner, State::Idle);
    assert_eq!(
        s.notices.try_iter().collect::<Vec<_>>(),
        Vec::<String>::new()
    );
}
