//! Slice 4 fix round 2 (UX 1, S4-C12): Continue job on an interrupted laser row of a controller without a laser restart
//! entry is greyed by the row's own `restart_cause`, not only refused on the press.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use curvyo_connector_core::canonical::Family;
use curvyo_connector_core::{
    Dialect, Entry, Event, Item, JobMode, ListEntry, Machine, Message, Millimetres, Options,
    StopPoint,
};
use uuid::Uuid;

const TEXT: &str = "G21\nG90\nM4 S0\nG1 X1 Y5 F600 S500\nG1 X2 Y5\nM5\n";

#[allow(clippy::unnecessary_wraps)]
fn mm(v: [f64; 3]) -> Option<[Millimetres; 3]> {
    Some(v.map(Millimetres))
}

fn row(family: Family) -> ListEntry {
    let entry = Entry {
        job_id: Uuid::from_u128(9),
        name: "sign.gcode".into(),
        lines: 6,
        bytes: TEXT.len() as u64,
        sha256: {
            use sha2::{Digest, Sha256};
            use std::fmt::Write as _;
            Sha256::digest(TEXT.as_bytes())
                .iter()
                .fold(String::new(), |mut s, b| {
                    let _ = write!(s, "{b:02x}");
                    s
                })
        },
        dialect: Dialect::Gcode,
        mode: Some(JobMode::Laser),
        sent_by: "Phone".into(),
        run_next_by: None,
        map: None,
        change_plan: None,
        run_offset: None,
        turn: None,
        references: Default::default(),
        interrupted_at: Some(5),
        interrupt_cause: None,
        stop: Some(StopPoint {
            machine_position: mm([-100.0, -100.0, 0.0]),
            work_offset: mm([0.0; 3]),
            run_from: 1,
            exact: true,
            length: None,
        }),
    };
    let mut m = Machine::new(Options::default()).of_family(family);
    m.handle(Event::ControllerConnected);
    m.restore(vec![Item {
        entry,
        text: Arc::from(TEXT),
    }]);
    match m.job_list() {
        Message::JobList { waiting, .. } => waiting
            .into_iter()
            .find(|e| e.interrupted_at.is_some())
            .expect("the interrupted row is listed"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_smoothie_laser_row_carries_the_cause_that_greys_continue_job() {
    assert_eq!(
        row(Family::Smoothie).restart_cause.as_deref(),
        Some("Not for laser jobs yet")
    );
}

#[test]
fn a_grbl_laser_row_does_not() {
    assert_ne!(
        row(Family::Grbl).restart_cause.as_deref(),
        Some("Not for laser jobs yet")
    );
}
