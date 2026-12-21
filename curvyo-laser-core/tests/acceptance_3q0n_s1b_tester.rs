#![allow(clippy::unwrap_used, missing_docs)]
//! `specs/3q0n` slice 1b S1b-C13 for the laser record (format 12): the answers round-trip, a
//! record without answers stays format 11 with no `shape` key, `shape` in format 11 is damaged.
//! Written from the specification (playbook: tester).

use curvyo_laser_core::{MachineProfile, RecordError, read_record, write_record};
use curvyo_library_core::{Answer, Axis, Drive, Kinematics, MachineShape};

const ID: &str = "0b5f6c2e-9d4a-4c1b-8e7f-1a2b3c4d5e6f";

fn user() -> MachineProfile {
    let mut p = MachineProfile::generic_laser();
    ID.clone_into(&mut p.id);
    p
}

fn name() -> String {
    format!("{ID}.json")
}

#[test]
fn s1b_c13_laser_without_answers_is_format_11_without_a_shape_key() {
    let t = write_record(&user());
    assert!(t.starts_with("{\n  \"format_version\": 11,"), "{t}");
    assert!(!t.contains("shape"));
    let back = read_record(&name(), &t).unwrap();
    assert!(back.shape.is_empty());
    assert_eq!(write_record(&back), t);
}

#[test]
fn s1b_c13_laser_answers_round_trip_and_older_formats_refuse_them() {
    let mut p = user();
    p.shape = MachineShape {
        kind: Some(Answer::Unknown),
        rigidity: None,
        drive_x: Some(Answer::Known(Drive::LeadScrew)),
        drive_y: Some(Answer::Unknown),
        drive_z: None,
        kinematics: Some(Answer::Known(Kinematics::MovingBed(Axis::Y))),
        limit_switches: Some(Answer::Known(true)),
    };
    let t = write_record(&p);
    assert!(t.starts_with("{\n  \"format_version\": 12,"), "{t}");
    let back = read_record(&name(), &t).unwrap();
    assert_eq!(back.shape, p.shape);
    assert_eq!(back, p);
    assert_eq!(write_record(&back), t);
    let old = t.replacen("\"format_version\": 12", "\"format_version\": 11", 1);
    assert_eq!(read_record(&name(), &old), Err(RecordError::Damaged));
    assert_eq!(
        read_record(&name(), &t.replace("\"lead_screw\"", "\"warp\"")),
        Err(RecordError::Damaged)
    );
    assert_eq!(
        read_record(
            &name(),
            &t.replacen("\"format_version\": 12", "\"format_version\": 17", 1)
        ),
        Err(RecordError::Newer)
    );
}
