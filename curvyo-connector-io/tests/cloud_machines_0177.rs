//! `specs/0177` criterion 44: two machines through one cloud link. Each is driven by its id, and
//! what fails on one closes neither the channel nor the link.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used)]

mod common;

use common::cloud_bench::Bench;
use common::service::{deadline, fake_config};
use common::state_of;
use curvyo_connector_core::{
    ConfigEdit, ConnectorMachine, ControllerConfig, ErrorCode, JobKind, JobShape, MachineId,
    Message, State, Uuid, job_messages,
};

fn link_lines(bench: &Bench) -> Vec<String> {
    let log = bench.file("admin.log");
    let about = |l: &&str| l.contains("\tcloud\t");
    log.lines().filter(about).map(str::to_owned).collect()
}

fn status_of(bench: &mut Bench, id: MachineId, state: State) {
    bench.app.send_to(id, &Message::GetStatus);
    let is = |m: &Message| matches!(m, Message::Status { .. }) && state_of(m) == state;
    bench.app.next_of(id, is);
}

/// Sends a job of `lines` to `id` through the channel and starts it.
fn run(bench: &mut Bench, id: MachineId, job_id: Uuid, lines: usize) {
    let text = "G1 X1 F600\n".repeat(lines);
    let shape = JobShape::laser(JobKind::Job);
    let (submit, chunks) = job_messages(job_id, shape, None, &[], "job.gcode", &text);
    bench.app.send_to(id, &submit);
    for chunk in &chunks {
        bench.app.send_to(id, chunk);
    }
    bench
        .app
        .next_of(id, |m| matches!(m, Message::JobAccepted { .. }));
    bench.app.send_to(id, &Message::Start { job_id });
}

#[test]
fn c44_two_machines_through_the_cloud_and_an_error_of_one_closes_nothing() {
    let mut bench = Bench::new(false);
    let router = ConnectorMachine {
        name: "Router".into(),
        controller: ControllerConfig::Fake {
            lines_per_second: 100,
            alarm_at_line: Some(3),
            spindle: false,
        },
        ..fake_config(20).machines.remove(0)
    };
    let edits = vec![ConfigEdit::Add { machine: router }];
    let added = bench
        .owner
        .request(&Message::EditConfig { edits }, deadline())
        .unwrap();
    assert!(matches!(added, Message::ConfigApplied { .. }), "{added:?}");
    bench.owner_channel();
    let listed = |m: &Message| matches!(m, Message::Machines { .. });
    if !bench.app.heard.iter().any(|(_, m)| listed(m)) {
        bench.app.wait_for("Machines", listed);
    }
    let list = bench.app.heard.iter().rev().find_map(|(_, m)| match m {
        Message::Machines { machines } => Some(machines.clone()),
        _ => None,
    });
    let [laser, router] = &list.unwrap()[..] else {
        panic!("not two machines");
    };
    let (laser, router) = (laser.id, router.id);
    let links = link_lines(&bench);
    assert_ne!(links, Vec::<String>::new());

    status_of(&mut bench, laser, State::Idle);
    status_of(&mut bench, router, State::Idle);
    // The router fails in its job and refuses the next request: errors of a machine.
    run(&mut bench, router, Uuid::from_u128(7), 50);
    status_of(&mut bench, router, State::Alarm);
    let job_id = Uuid::from_u128(8);
    bench.app.send_to(router, &Message::Start { job_id });
    let refused = bench
        .app
        .next_of(router, |m| matches!(m, Message::Error { .. }));
    assert!(matches!(
        refused,
        Message::Error {
            code: ErrorCode::UnknownJob | ErrorCode::WrongState,
            ..
        }
    ));
    // The same channel drives the laser on: the job's lines reach its controller.
    let mark = bench.mark();
    run(&mut bench, laser, Uuid::from_u128(9), 5);
    bench.app.next_of(laser, |m| {
        matches!(m, Message::Status { .. }) && matches!(state_of(m), State::Done { .. })
    });
    assert!(bench.lines_since(mark).iter().any(|l| l.contains("X1")));
    assert!(!bench.app.ended);
    assert_eq!(link_lines(&bench), links, "the link stayed as it was");
}
