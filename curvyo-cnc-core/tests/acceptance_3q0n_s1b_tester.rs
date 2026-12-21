#![allow(clippy::unwrap_used, missing_docs)]
//! `specs/3q0n` slice 1b S1b-C13 for the CNC record (format 15): the answers round-trip, a record
//! without answers is still written as format 14 with no `shape` key, and `shape` below 15 is
//! damaged. Written from the specification (playbook: tester).

use curvyo_cnc_core::{
    CncProfile, GENERIC_GRBL_ROUTER, RECORD_FORMAT_VERSION, RecordError, read_record, write_record,
};
use curvyo_library_core::{Answer, Drive, Kinematics, MachineShape};

const ID: &str = "0b5f6c2e-9d4a-4c1b-8e7f-1a2b3c4d5e6f";

fn user() -> CncProfile {
    let mut p = GENERIC_GRBL_ROUTER.profile();
    ID.clone_into(&mut p.id);
    p.modified = 1_700_000_000_000;
    "My router".clone_into(&mut p.values.name);
    p
}

fn name() -> String {
    format!("{ID}.json")
}

fn text(p: &CncProfile) -> String {
    write_record(p, |_| serde_json::json!([]))
}

fn read(t: &str) -> Result<CncProfile, RecordError> {
    read_record(&name(), t, |_| Some(Vec::new()))
}

#[test]
fn s1b_c13_cnc_without_answers_is_format_14_without_a_shape_key() {
    let t = text(&user());
    assert!(t.contains("\"format_version\": 14"), "{t}");
    assert!(!t.contains("shape"));
    assert_eq!(RECORD_FORMAT_VERSION, 20);
    let back = read(&t).unwrap();
    assert!(back.shape.is_empty());
    assert_eq!(text(&back), t);
}

#[test]
fn s1b_c13_cnc_answers_round_trip_in_every_spelling() {
    let mut p = user();
    p.shape = MachineShape {
        kind: Some(Answer::Unknown),
        rigidity: Some(Answer::Unknown),
        drive_x: Some(Answer::Known(Drive::Belt)),
        drive_y: Some(Answer::Known(Drive::Rack)),
        drive_z: Some(Answer::Known(Drive::BallScrew)),
        kinematics: Some(Answer::Known(Kinematics::CoreXy)),
        limit_switches: Some(Answer::Known(false)),
    };
    let t = text(&p);
    assert!(
        t.contains("\"format_version\": 15") && t.contains("\"shape\""),
        "{t}"
    );
    let back = read(&t).unwrap();
    assert_eq!(back.shape, p.shape);
    assert_eq!(back, p);
    assert_eq!(text(&back), t);
    // the same answers in a format 14 record are damaged (older build never wrote them)
    let old = t.replace("\"format_version\": 15", "\"format_version\": 14");
    assert_eq!(read(&old), Err(RecordError::Damaged));
    // an unknown answer word is damage, not a silent default
    assert_eq!(
        read(&t.replace("\"belt\"", "\"warp\"")),
        Err(RecordError::Damaged)
    );
    // a build that does not know format 18 skips it as newer
    assert_eq!(
        read(&t.replace("\"format_version\": 15", "\"format_version\": 21")),
        Err(RecordError::Newer)
    );
    // only "unknown" answers still make a record with answers (the maker said it)
    let mut u = user();
    assert!(u.shape.set("kind", "unknown"));
    assert!(text(&u).contains("\"format_version\": 15"));
    assert_eq!(read(&text(&u)).unwrap().shape, u.shape);
}
