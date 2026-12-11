//! Golden files of the maintenance messages (`specs/zxzg-machine-maintenance` criteria 1, 7, 11),
//! protocol 1, additive.
#![allow(clippy::unwrap_used)]

mod common;

use common::{fixture, job_id};
use curvyo_connector_core::{
    Done, ErrorCode, Message, Mode, Role, RunSeconds, ServiceEntry, admit, decode, encode,
};

fn entry(name: &str, counted_s: u64, due: bool) -> ServiceEntry {
    ServiceEntry {
        task_id: job_id(),
        name: name.into(),
        interval_tenths: 100,
        counted_s,
        since: "2026-12-11T09:00:00Z".into(),
        last_done: None,
        due,
    }
}

fn all() -> Vec<(&'static str, Message)> {
    let mut done = entry("Clean mirrors", 0, false);
    done.last_done = Some(Done {
        at: "2026-12-11T09:00:00Z".into(),
        counted: RunSeconds(37_800),
    });
    vec![
        ("get_service_tasks", Message::GetServiceTasks),
        (
            "add_service_task",
            Message::AddServiceTask {
                name: "Clean lens".into(),
                interval_tenths: 100,
            },
        ),
        (
            "edit_service_task",
            Message::EditServiceTask {
                task_id: job_id(),
                name: "Clean lens".into(),
                interval_tenths: 50,
            },
        ),
        (
            "remove_service_task",
            Message::RemoveServiceTask { task_id: job_id() },
        ),
        (
            "mark_service_done",
            Message::MarkServiceDone { task_id: job_id() },
        ),
        (
            "service_tasks",
            Message::ServiceTasks {
                tasks: vec![entry("Clean lens", 1_080, false), done],
            },
        ),
        (
            "service_tasks_due",
            Message::ServiceTasks {
                tasks: vec![entry("Clean lens", 44_640, true)],
            },
        ),
        (
            "unknown_task",
            Message::Error {
                code: ErrorCode::UnknownTask,
                message: "No task has this id.".into(),
            },
        ),
    ]
}

#[test]
fn every_service_message_matches_its_golden_file_and_round_trips() {
    for (name, message) in all() {
        let golden = fixture(&format!("messages/{name}.json"));
        assert_eq!(encode(&message).unwrap(), golden, "encoding of {name}");
        assert_eq!(decode(&golden).unwrap(), message, "decoding of {name}");
    }
}

#[test]
fn a_member_reads_and_marks_done_but_never_edits_the_tasks() {
    let owner_only = [
        Message::AddServiceTask {
            name: "x".into(),
            interval_tenths: 10,
        },
        Message::EditServiceTask {
            task_id: job_id(),
            name: "x".into(),
            interval_tenths: 10,
        },
        Message::RemoveServiceTask { task_id: job_id() },
    ];
    for message in &owner_only {
        assert_eq!(
            admit(Mode::Configured, Some(Role::Member), message),
            Err(ErrorCode::OwnerRequired)
        );
        assert_eq!(admit(Mode::Configured, Some(Role::Owner), message), Ok(()));
        assert_eq!(admit(Mode::Foreground, Some(Role::Member), message), Ok(()));
        assert_eq!(
            admit(Mode::Maintenance { window_open: true }, None, message),
            Err(ErrorCode::Maintenance)
        );
    }
    for message in [
        Message::GetServiceTasks,
        Message::MarkServiceDone { task_id: job_id() },
    ] {
        assert_eq!(
            admit(Mode::Configured, Some(Role::Member), &message),
            Ok(())
        );
        assert_eq!(
            admit(Mode::Configured, None, &message),
            Err(ErrorCode::PairingRequired)
        );
    }
}
