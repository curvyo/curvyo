//! Golden files of the maintenance messages and of `service.json`
//! (`specs/zxzg-machine-maintenance` criteria 1, 7, 11, 24, 27), protocol 1, additive.
#![allow(clippy::unwrap_used)]

mod common;

use common::{fixture, job_id};
use curvyo_connector_core::{
    Done, DoneEntry, ErrorCode, IntervalCall, Message, Mode, Role, RunSeconds, ServiceEntry,
    ServiceList, ServiceUnit, StoredService, UnitEntry, admit, decode, encode, legacy_form,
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

fn legacy(tasks: Vec<ServiceEntry>) -> Message {
    Message::ServiceTasks {
        units: false,
        tasks,
        unit_tasks: Vec::new(),
    }
}

/// One task per unit (slices 2 and 3), a history, a Days task that is due and a Cut metres task
/// whose last job could not be measured.
fn units_form() -> Message {
    let history = vec![
        DoneEntry {
            at: "2026-12-10T09:00:00Z".into(),
            counted: 44_640,
            interval: 100,
        },
        DoneEntry {
            at: "2026-12-01T09:00:00Z".into(),
            counted: 36_000,
            interval: 50,
        },
    ];
    Message::ServiceTasks {
        units: true,
        tasks: Vec::new(),
        unit_tasks: vec![
            UnitEntry {
                task_id: job_id(),
                name: "Clean lens".into(),
                unit: ServiceUnit::JobHours,
                interval: 100,
                counted: 1_080,
                since: "2026-12-10T09:00:00Z".into(),
                history,
                due: false,
                unmeasured: false,
            },
            UnitEntry {
                task_id: job_id(),
                name: "Check the exhaust".into(),
                unit: ServiceUnit::Days,
                interval: 30,
                counted: 31,
                since: "2026-11-09T09:00:00Z".into(),
                history: Vec::new(),
                due: true,
                unmeasured: false,
            },
            UnitEntry {
                task_id: job_id(),
                name: "Check collet and spindle".into(),
                unit: ServiceUnit::SpindleHours,
                interval: 1_000,
                counted: 360,
                since: "2026-12-10T09:00:00Z".into(),
                history: Vec::new(),
                due: false,
                unmeasured: false,
            },
            UnitEntry {
                task_id: job_id(),
                name: "Replace the blade".into(),
                unit: ServiceUnit::CutMetres,
                interval: 100,
                counted: 101_200,
                since: "2026-12-10T09:00:00Z".into(),
                history: vec![DoneEntry {
                    at: "2026-12-10T09:00:00Z".into(),
                    counted: 100_400,
                    interval: 100,
                }],
                due: true,
                unmeasured: true,
            },
        ],
    }
}

fn all() -> Vec<(&'static str, Message)> {
    let mut done = entry("Clean mirrors", 0, false);
    done.last_done = Some(Done {
        at: "2026-12-11T09:00:00Z".into(),
        counted: RunSeconds(37_800),
    });
    vec![
        (
            "get_service_tasks",
            Message::GetServiceTasks { units: false },
        ),
        (
            "add_service_task",
            Message::AddServiceTask {
                name: "Clean lens".into(),
                interval: IntervalCall::Tenths(100),
                units: false,
            },
        ),
        (
            "edit_service_task",
            Message::EditServiceTask {
                task_id: job_id(),
                name: "Clean lens".into(),
                interval: IntervalCall::Tenths(50),
                units: false,
            },
        ),
        (
            "remove_service_task",
            Message::RemoveServiceTask {
                task_id: job_id(),
                units: false,
            },
        ),
        (
            "mark_service_done",
            Message::MarkServiceDone {
                task_id: job_id(),
                units: false,
            },
        ),
        (
            "service_tasks",
            legacy(vec![entry("Clean lens", 1_080, false), done]),
        ),
        (
            "service_tasks_due",
            legacy(vec![entry("Clean lens", 44_640, true)]),
        ),
        (
            "get_service_tasks_units",
            Message::GetServiceTasks { units: true },
        ),
        (
            "add_service_task_days",
            Message::AddServiceTask {
                name: "Check the exhaust".into(),
                interval: IntervalCall::Unit {
                    unit: ServiceUnit::Days,
                    interval: 30,
                },
                units: true,
            },
        ),
        ("service_tasks_units", units_form()),
        ("service_tasks_legacy_filtered", legacy_form(units_form())),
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
            interval: IntervalCall::Tenths(10),
            units: false,
        },
        Message::EditServiceTask {
            task_id: job_id(),
            name: "x".into(),
            interval: IntervalCall::Unit {
                unit: ServiceUnit::Days,
                interval: 3,
            },
            units: true,
        },
        Message::RemoveServiceTask {
            task_id: job_id(),
            units: true,
        },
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
        Message::GetServiceTasks { units: true },
        Message::MarkServiceDone {
            task_id: job_id(),
            units: true,
        },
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

fn restored(file: &str) -> ServiceList {
    let golden = fixture(&format!("service/{file}"));
    ServiceList::restore(StoredService::from_json(golden.as_bytes()).unwrap()).unwrap()
}

#[test]
fn ac24_service_json_of_format_1_reads_back_and_writes_the_same_bytes() {
    let golden = fixture("service/service_v1.json");
    let list = restored("service_v1.json");
    assert_eq!(list.tasks().len(), 2);
    // Slice 1's last done is the one entry of the history.
    assert_eq!(
        list.tasks()[1].history,
        [DoneEntry {
            at: "2026-12-11T10:30:00Z".into(),
            counted: 37_800,
            interval: 500,
        }]
    );
    assert_eq!(list.needed_format(), 1);
    assert_eq!(
        serde_json::to_string_pretty(&list.stored()).unwrap(),
        golden
    );
}

#[test]
fn ac24_service_json_of_format_2_round_trips() {
    let golden = fixture("service/service_v2.json");
    let list = restored("service_v2.json");
    assert_eq!(list.needed_format(), 2);
    assert_eq!(list.tasks()[0].history.len(), 3);
    assert_eq!(list.tasks()[1].unit(), ServiceUnit::Days);
    assert_eq!(list.tasks()[2].unit(), ServiceUnit::SpindleHours);
    assert_eq!(list.tasks()[3].unit(), ServiceUnit::CutMetres);
    assert!(list.tasks()[3].measure.unmeasured());
    assert_eq!(
        serde_json::to_string_pretty(&list.stored()).unwrap(),
        golden
    );
}

#[test]
fn ac24_a_format_1_file_with_a_days_task_added_is_written_as_2() {
    let mut list = restored("service_v1.json");
    let now = curvyo_connector_core::Now {
        unix_s: 1_796_979_600,
        text: "2026-12-11T09:00:00Z".into(),
    };
    list.add(
        "00000000-0000-4000-8000-000000000003".parse().unwrap(),
        "Check the exhaust",
        ServiceUnit::Days,
        30,
        &now,
    )
    .unwrap();
    assert_eq!(
        serde_json::to_string_pretty(&list.stored()).unwrap(),
        fixture("service/service_v1_then_days.json")
    );
}

/// The message enum of slice 1, as a connector of that build decodes the frames.
#[derive(Debug, PartialEq, serde::Deserialize)]
#[serde(tag = "type")]
enum Slice1 {
    GetServiceTasks,
    AddServiceTask {
        name: String,
        interval_tenths: u32,
    },
    EditServiceTask {
        task_id: curvyo_connector_core::Uuid,
        name: String,
        interval_tenths: u32,
    },
    MarkServiceDone {
        task_id: curvyo_connector_core::Uuid,
    },
}

#[test]
fn ac27_a_connector_of_slice_1_ignores_the_units_flag_and_refuses_a_days_task() {
    let read = |message: &Message| serde_json::from_str::<Slice1>(&encode(message).unwrap());
    assert_eq!(
        read(&Message::GetServiceTasks { units: true }).unwrap(),
        Slice1::GetServiceTasks
    );
    let hours = Message::AddServiceTask {
        name: "Clean lens".into(),
        interval: IntervalCall::Tenths(100),
        units: true,
    };
    assert_eq!(
        read(&hours).unwrap(),
        Slice1::AddServiceTask {
            name: "Clean lens".into(),
            interval_tenths: 100
        }
    );
    let done = Message::MarkServiceDone {
        task_id: job_id(),
        units: true,
    };
    assert_eq!(
        read(&done).unwrap(),
        Slice1::MarkServiceDone { task_id: job_id() }
    );
    // A Days task carries no `interval_tenths`: an older connector cannot read it as hours.
    let days = |interval| IntervalCall::Unit {
        unit: ServiceUnit::Days,
        interval,
    };
    let add = Message::AddServiceTask {
        name: "Check the exhaust".into(),
        interval: days(30),
        units: true,
    };
    let edit = Message::EditServiceTask {
        task_id: job_id(),
        name: "Check the exhaust".into(),
        interval: days(30),
        units: true,
    };
    assert!(read(&add).is_err());
    assert!(read(&edit).is_err());
}

#[test]
fn a_malformed_service_frame_is_malformed_not_unknown() {
    for frame in [
        r#"{"type":"GetServiceTasks","extra":1}"#,
        r#"{"type":"AddServiceTask","name":"x"}"#,
        r#"{"type":"AddServiceTask","name":"x","unit":"days"}"#,
        r#"{"type":"AddServiceTask","name":"x","interval_tenths":1,"unit":"days","interval":1}"#,
        r#"{"type":"EditServiceTask","task_id":"x"}"#,
        r#"{"type":"RemoveServiceTask"}"#,
        r#"{"type":"MarkServiceDone","task_id":7}"#,
        r#"{"type":"ServiceTasks","tasks":3}"#,
    ] {
        match decode(frame) {
            Err(curvyo_connector_core::CodecError::Malformed(_)) => {}
            Ok(m) if frame.contains("extra") => {
                assert_eq!(m, Message::GetServiceTasks { units: false });
            }
            other => panic!("{frame}: {other:?}"),
        }
    }
}
