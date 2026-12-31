//! `specs/zxzg-machine-maintenance` criteria 1, 10 and 11 over the wire on a configured
//! connector: an owner changes the tasks, a member only reads and marks done, a second client
//! follows the changes, and a connection that never asked gets no task message.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::service::{Service, deadline, service};
use curvyo_connector_core::{ErrorCode, IntervalCall, Message, Role, ServiceEntry};
use curvyo_connector_io::client::Connection;
use uuid::Uuid;

fn configured() -> (Service, Connection) {
    let s = service();
    let (owner, _) = s.setup(20);
    (s, owner)
}

/// Sends `message` and reads until the answer: the tasks or an error.
fn ask(connection: &mut Connection, message: &Message) -> Message {
    connection.send(message).unwrap();
    next_service(connection)
}

fn next_service(connection: &mut Connection) -> Message {
    loop {
        let message = connection.recv_message(deadline()).unwrap();
        if matches!(
            message,
            Message::ServiceTasks { .. } | Message::Error { .. }
        ) {
            return message;
        }
    }
}

fn tasks_of(message: &Message) -> Vec<ServiceEntry> {
    match message {
        Message::ServiceTasks { tasks, .. } => tasks.clone(),
        other => panic!("{other:?}"),
    }
}

fn add(name: &str, tenths: u32) -> Message {
    Message::AddServiceTask {
        name: name.into(),
        interval: IntervalCall::Tenths(tenths),
        units: false,
    }
}

fn code(answer: &Message) -> Option<ErrorCode> {
    match answer {
        Message::Error { code, .. } => Some(*code),
        _ => None,
    }
}

#[test]
fn ac11_an_owner_adds_edits_and_removes_and_the_admin_log_says_so() {
    let (s, mut owner) = configured();
    let first = tasks_of(&ask(&mut owner, &add("Clean lens", 100)));
    assert_eq!(first.len(), 1);
    let id = first[0].task_id;
    let edit = Message::EditServiceTask {
        task_id: id,
        name: "Wipe lens".into(),
        interval: IntervalCall::Tenths(50),
        units: false,
    };
    let edited = tasks_of(&ask(&mut owner, &edit));
    assert_eq!(
        (edited[0].name.as_str(), edited[0].interval_tenths),
        ("Wipe lens", 50)
    );
    let gone = ask(
        &mut owner,
        &Message::RemoveServiceTask {
            task_id: id,
            units: false,
        },
    );
    assert_eq!(tasks_of(&gone).len(), 0);
    let admin = s.file("admin.log");
    for event in ["service-added", "service-edited", "service-removed"] {
        assert!(admin.contains(&format!("\t{event}\t")), "{event}: {admin}");
    }
}

#[test]
fn ac2_a_task_that_breaks_the_rules_is_refused_and_not_written() {
    let (s, mut owner) = configured();
    assert_eq!(
        code(&ask(&mut owner, &add("", 100))),
        Some(ErrorCode::Malformed)
    );
    assert_eq!(
        code(&ask(&mut owner, &add("x", 0))),
        Some(ErrorCode::Malformed)
    );
    let unknown = Message::MarkServiceDone {
        task_id: Uuid::from_u128(9),
        units: false,
    };
    assert_eq!(
        code(&ask(&mut owner, &unknown)),
        Some(ErrorCode::UnknownTask)
    );
    let tasks = ask(&mut owner, &Message::GetServiceTasks { units: false });
    assert_eq!(tasks_of(&tasks).len(), 0);
    assert!(!curvyo_connector_io::machine_dir::path_of(s.dir.path(), "service.json").exists());
}

#[test]
fn ac11_a_member_sees_the_tasks_and_marks_done_but_may_not_add_edit_or_remove() {
    let (s, mut owner) = configured();
    let id = tasks_of(&ask(&mut owner, &add("Clean lens", 100)))[0].task_id;
    let (_, mut phone) = s.pair(&mut owner, "Phone", Role::Member);
    assert_eq!(
        tasks_of(&ask(&mut phone, &Message::GetServiceTasks { units: false })).len(),
        1
    );
    let refused = [
        add("Mine", 10),
        Message::EditServiceTask {
            task_id: id,
            name: "x".into(),
            interval: IntervalCall::Tenths(10),
            units: false,
        },
        Message::RemoveServiceTask {
            task_id: id,
            units: false,
        },
    ];
    for message in &refused {
        assert_eq!(
            code(&ask(&mut phone, message)),
            Some(ErrorCode::OwnerRequired)
        );
    }
    assert_eq!(
        tasks_of(&ask(&mut phone, &Message::GetServiceTasks { units: false })).len(),
        1
    );
    let done = ask(
        &mut phone,
        &Message::MarkServiceDone {
            task_id: id,
            units: false,
        },
    );
    assert_eq!(tasks_of(&done).len(), 1);
}

#[test]
fn ac10_a_second_client_shows_the_same_tasks_and_hears_of_every_change() {
    let (s, mut owner) = configured();
    ask(&mut owner, &add("Clean lens", 100));
    let (_, mut phone) = s.pair(&mut owner, "Phone", Role::Member);
    assert_eq!(
        tasks_of(&ask(&mut phone, &Message::GetServiceTasks { units: false })).len(),
        1
    );
    ask(&mut owner, &add("Clean mirrors", 500));
    // The phone follows: the push arrives without a question.
    assert_eq!(tasks_of(&next_service(&mut phone)).len(), 2);
}

#[test]
fn a_connection_that_never_asked_gets_no_task_message() {
    let (s, mut owner) = configured();
    let (_, mut phone) = s.pair(&mut owner, "Phone", Role::Member);
    ask(&mut owner, &add("Clean lens", 100));
    let end = std::time::Instant::now() + std::time::Duration::from_millis(400);
    while let Ok(Some(frame)) = phone.try_recv(end) {
        assert!(
            !matches!(
                frame,
                curvyo_connector_io::frames::Frame::Core(Message::ServiceTasks { .. })
            ),
            "{frame:?}"
        );
    }
}

#[test]
fn ac16_a_reset_takes_the_tasks_and_counters_with_it() {
    let (s, mut owner) = configured();
    ask(&mut owner, &add("Clean lens", 100));
    assert!(
        curvyo_connector_io::machine_dir::path_of(s.dir.path(), "service.json").exists() || {
            // The writer thread is ordered, not instant: wait for the file.
            let end = std::time::Instant::now() + common::WAIT;
            while !curvyo_connector_io::machine_dir::path_of(s.dir.path(), "service.json").exists()
                && std::time::Instant::now() < end
            {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            curvyo_connector_io::machine_dir::path_of(s.dir.path(), "service.json").exists()
        }
    );
    let answer = owner
        .request(
            &Message::Reset {
                connector_name: "workshop-laser".into(),
            },
            deadline(),
        )
        .unwrap();
    assert_eq!(answer, Message::ResetDone);
    let Service { server, dir, .. } = s;
    server.wipe().unwrap();
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}
