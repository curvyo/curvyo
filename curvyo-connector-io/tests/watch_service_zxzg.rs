//! `specs/zxzg-machine-maintenance` criteria 1 and 10: the app's watcher asks for the tasks
//! after its first status and reports them, then every change another client makes.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::time::Duration;

use common::WAIT;
use common::service::service;
use curvyo_connector_core::Message;
use curvyo_connector_io::watch::{WatchEvent, watch};

#[test]
fn the_watcher_reports_the_tasks_and_then_every_change() {
    let s = service();
    let (mut owner, token) = s.setup(20);
    let stop = Arc::new(AtomicBool::new(false));
    let (events, seen) = channel();
    let watcher = {
        let (stop, address, spki) = (Arc::clone(&stop), s.address(), s.server.spki());
        std::thread::spawn(move || {
            watch(
                &address,
                spki,
                &token,
                Duration::from_millis(20),
                &stop,
                &|| true,
                |e| {
                    let _ = events.send(e);
                },
            );
        })
    };
    let tasks_seen = |count: usize| loop {
        if let WatchEvent::Service(Message::ServiceTasks { tasks }) =
            seen.recv_timeout(WAIT).unwrap()
        {
            assert_eq!(tasks.len(), count);
            break;
        }
    };
    tasks_seen(0);
    owner
        .send(&Message::AddServiceTask {
            name: "Clean lens".into(),
            interval_tenths: 100,
        })
        .unwrap();
    tasks_seen(1);
    stop.store(true, Ordering::Relaxed);
    watcher.join().unwrap();
}

#[test]
fn a_one_press_call_gets_the_tasks_or_the_code_of_the_refusal() {
    let s = service();
    let (mut owner, _) = s.setup(20);
    let added = owner
        .service_call(&Message::AddServiceTask {
            name: "Clean lens".into(),
            interval_tenths: 100,
        })
        .unwrap();
    assert!(matches!(added, Message::ServiceTasks { ref tasks } if tasks.len() == 1));
    let gone = owner.service_call(&Message::MarkServiceDone {
        task_id: uuid::Uuid::from_u128(5),
    });
    assert_eq!(
        gone,
        Err(curvyo_connector_io::client::ClientError::Protocol(
            "UnknownTask".into()
        ))
    );
}
