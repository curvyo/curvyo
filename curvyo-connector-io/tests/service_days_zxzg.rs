//! `specs/zxzg-machine-maintenance` slice 2 at the hub and over the wire: a Days task becomes due
//! on the minute tick with a passed-in clock (criteria 20, 26), a units-aware connection and one of
//! slice 1 side by side (criterion 27), and a `service.json` of format 1 that is written as 2 once a
//! Days task is added (criterion 24).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::Instant;

use common::service::{deadline, service};
use curvyo_connector_core::{IntervalCall, Message, Now, Peer, Role, ServiceUnit, UnitEntry};
use curvyo_connector_io::client::Connection;
use curvyo_connector_io::hub::{ControllerChoice, FakeSettings, Hub, HubSettings, wall_now};
use curvyo_connector_io::spki::SpkiHash;

const DAY: i64 = 86_400;

fn hub(dir: &tempfile::TempDir) -> Hub {
    let (hub, _notices) = Hub::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            controller: ControllerChoice::Fake(FakeSettings {
                lines_per_second: 1,
                alarm_at_line: None,
                spindle: false,
            }),
            require_local_start: false,
            connector_name: "Test".into(),
            spki: SpkiHash::of_spki_der(b"test"),
        },
        Instant::now(),
    );
    hub
}

fn days_task(units: bool) -> Message {
    Message::AddServiceTask {
        name: "Check the exhaust".into(),
        interval: IntervalCall::Unit {
            unit: ServiceUnit::Days,
            interval: 30,
        },
        units,
    }
}

fn unit_tasks(message: &Message) -> Vec<UnitEntry> {
    match message {
        Message::ServiceTasks {
            units: true,
            unit_tasks,
            ..
        } => unit_tasks.clone(),
        other => panic!("{other:?}"),
    }
}

fn later(days: i64) -> Now {
    let now = wall_now();
    Now {
        unix_s: now.unix_s + days * DAY,
        text: now.text,
    }
}

#[test]
fn ac20_a_days_task_becomes_due_on_the_tick_and_the_followers_hear_it_once() {
    let dir = tempfile::tempdir().unwrap();
    let hub = hub(&dir);
    let owner = Peer::new("Laptop", Role::Owner);
    let added = unit_tasks(&hub.service_call(days_task(true), &owner, Instant::now()));
    assert_eq!((added[0].counted, added[0].due), (0, false));
    let (_, follower) = hub.subscribe_service();
    hub.service_tick(&later(0));
    assert!(follower.try_recv().is_err(), "nothing changed: no push");
    hub.service_tick(&later(31));
    let pushed = unit_tasks(&follower.try_recv().unwrap());
    assert_eq!((pushed[0].counted, pushed[0].due), (31, true));
    hub.service_tick(&later(31));
    assert!(follower.try_recv().is_err(), "told once");
    // The clock steps back (a Pi before its network time): 0 days, not below.
    hub.service_tick(&later(-3));
    let back = unit_tasks(&follower.try_recv().unwrap());
    assert_eq!((back[0].counted, back[0].due), (0, false));
}

#[test]
fn ac24_a_format_1_file_opens_and_is_written_as_2_after_a_days_task() {
    let dir = tempfile::tempdir().unwrap();
    let v1 = include_str!("../../curvyo-connector-core/tests/fixtures/service/service_v1.json");
    std::fs::write(
        curvyo_connector_io::machine_dir::path_of(dir.path(), "service.json"),
        v1,
    )
    .unwrap();
    {
        let hub = hub(&dir);
        let tasks = unit_tasks(&hub.subscribe_service().0);
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks[1].history.len(), 1, "slice 1's last done");
        let owner = Peer::new("Laptop", Role::Owner);
        hub.service_call(days_task(true), &owner, Instant::now());
    }
    let file = std::fs::read_to_string(curvyo_connector_io::machine_dir::path_of(
        dir.path(),
        "service.json",
    ))
    .unwrap();
    assert!(file.contains("\"format\": 2"), "{file}");
    assert!(file.contains("\"since_s\""), "{file}");
    let hub = hub(&dir);
    let back = unit_tasks(&hub.subscribe_service().0);
    assert_eq!(back.len(), 3);
    assert_eq!(back[2].unit, ServiceUnit::Days);
}

fn ask(connection: &mut Connection, message: &Message) -> Message {
    connection.send(message).unwrap();
    loop {
        let answer = connection.recv_message(deadline()).unwrap();
        if matches!(answer, Message::ServiceTasks { .. } | Message::Error { .. }) {
            return answer;
        }
    }
}

#[test]
fn ac27_an_app_of_slice_1_never_sees_a_days_task_and_a_units_app_sees_all() {
    let s = service();
    let (mut owner, _) = s.setup(20);
    let (_, mut phone) = s.pair(&mut owner, "Phone", Role::Member);
    let first = ask(&mut owner, &days_task(true));
    assert_eq!(unit_tasks(&first).len(), 1);
    let hours = Message::AddServiceTask {
        name: "Clean lens".into(),
        interval: IntervalCall::Tenths(100),
        units: true,
    };
    let both = unit_tasks(&ask(&mut owner, &hours));
    assert_eq!(both[0].unit, ServiceUnit::Days);
    assert_eq!(both[1].unit, ServiceUnit::JobHours);
    // The phone asked without units: the form of slice 1, Job hours only.
    match ask(&mut phone, &Message::GetServiceTasks { units: false }) {
        Message::ServiceTasks {
            units: false,
            tasks,
            unit_tasks,
        } => {
            assert_eq!(tasks.len(), 1);
            assert_eq!(tasks[0].name, "Clean lens");
            assert_eq!(unit_tasks, []);
        }
        other => panic!("{other:?}"),
    }
    // The phone follows in its own form: a Days change reaches it as the Job hours list.
    ask(&mut owner, &days_task(true));
    match ask(&mut phone, &Message::GetServiceTasks { units: false }) {
        Message::ServiceTasks { tasks, .. } => assert_eq!(tasks.len(), 1),
        other => panic!("{other:?}"),
    }
}
