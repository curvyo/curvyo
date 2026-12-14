#![allow(clippy::unwrap_used, clippy::too_many_lines, missing_docs)]
//! Acceptance tests of spec `3q0n` slice 4c, own points (S4c-C13), for the CNC family record:
//! the record round trip with and without points, odd names, duplicates, the limit of 100 and a
//! point outside the travel (stored; refusing it is the Go to's job). Written from the
//! specification and ADR sznq before the implementation's tests were read (playbook: tester).

use curvyo_cnc_core::{GENERIC_GRBL_ROUTER, RecordError, read_record, write_record};
use curvyo_library_core::{
    MAX_POINT_NAME_CHARS, MAX_POINTS, MachineMm, ReferencePoint, ReferencePointError,
    ReferencePoints,
};
use serde_json::{Value, json};

const ID: &str = "0b5f6c2e-9d4a-4c1b-8e7f-1a2b3c4d5e6f";

fn profile() -> curvyo_cnc_core::CncProfile {
    let mut p = GENERIC_GRBL_ROUTER.profile();
    ID.clone_into(&mut p.id);
    p.modified = 1_700_000_000_000;
    "My router".clone_into(&mut p.values.name);
    p
}

fn text(p: &curvyo_cnc_core::CncProfile) -> String {
    write_record(p, |_| json!([]))
}

fn read(t: &str) -> Result<curvyo_cnc_core::CncProfile, RecordError> {
    read_record(&format!("{ID}.json"), t, |_| Some(Vec::new()))
}

fn version(t: &str) -> u64 {
    let v: Value = serde_json::from_str(t).unwrap();
    v["format_version"].as_u64().unwrap()
}

fn point(name: &str, x: f64, y: f64, z: Option<f64>) -> ReferencePoint {
    ReferencePoint {
        name: name.to_owned(),
        x: MachineMm(x),
        y: MachineMm(y),
        z: z.map(MachineMm),
    }
}

#[test]
fn s4c_c13_a_record_without_points_is_unchanged_and_with_points_it_round_trips() {
    let mut p = profile();
    let plain = text(&p);
    assert!(!plain.contains("points"), "{plain}");
    let plain_version = version(&plain);
    assert_eq!(read(&plain).unwrap(), p);
    p.points
        .add(point("Tool sensor", -12.5, -30.0, Some(-5.0)))
        .unwrap();
    p.points.add(point("Corner", -1.0, -2.0, None)).unwrap();
    let with = text(&p);
    assert!(version(&with) > plain_version, "points need a record bump");
    let back = read(&with).unwrap();
    assert_eq!(back, p);
    assert_eq!(text(&back), with, "read, write, read is the identity");
    // The point without Z writes no z key.
    let v: Value = serde_json::from_str(&with).unwrap();
    assert!(v["points"][1].get("z").is_none(), "{with}");
    // Removing the last point returns the plain record and its version.
    p.points.remove(0).unwrap();
    p.points.remove(0).unwrap();
    assert_eq!(text(&p), plain);
}

#[test]
fn s4c_c13_names_with_odd_characters_and_duplicates_round_trip() {
    let mut p = profile();
    for name in [
        "Sensör \u{1F6E0}",
        "quote \" and \\ backslash",
        "tab\tinside",
        "  padded  ",
        "日本語の名前",
        "same",
        "same",
    ] {
        let r = p.points.add(point(name, -1.0, -2.0, None));
        // Control characters are refused (a tab is one); everything else is a name.
        if name.contains('\t') {
            assert_eq!(r, Err(ReferencePointError::Name), "{name:?}");
        } else {
            assert_eq!(r, Ok(()), "{name:?}");
        }
    }
    assert_eq!(p.points.all().len(), 6, "duplicates are kept");
    let t = text(&p);
    assert_eq!(read(&t).unwrap(), p);
}

#[test]
fn s4c_c13_the_limits_of_names_and_count_hold() {
    let mut list = ReferencePoints::default();
    assert_eq!(
        list.add(point("", 0.0, 0.0, None)),
        Err(ReferencePointError::Name)
    );
    let long = "x".repeat(MAX_POINT_NAME_CHARS);
    assert_eq!(list.add(point(&long, 0.0, 0.0, None)), Ok(()));
    let too_long = "x".repeat(MAX_POINT_NAME_CHARS + 1);
    assert_eq!(
        list.add(point(&too_long, 0.0, 0.0, None)),
        Err(ReferencePointError::Name)
    );
    // 64 characters are counted as characters, not bytes.
    let wide = "é".repeat(MAX_POINT_NAME_CHARS);
    assert_eq!(list.add(point(&wide, 0.0, 0.0, None)), Ok(()));
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            list.add(point("n", bad, 0.0, None)),
            Err(ReferencePointError::Position)
        );
        assert_eq!(
            list.add(point("n", 0.0, bad, None)),
            Err(ReferencePointError::Position)
        );
        assert_eq!(
            list.add(point("n", 0.0, 0.0, Some(bad))),
            Err(ReferencePointError::Position)
        );
    }
    let mut full = ReferencePoints::default();
    for i in 0..MAX_POINTS {
        full.add(point(&format!("p{i}"), 0.0, 0.0, None)).unwrap();
    }
    assert_eq!(
        full.add(point("one more", 0.0, 0.0, None)),
        Err(ReferencePointError::Full)
    );
    assert_eq!(
        full.rename(MAX_POINTS, "x"),
        Err(ReferencePointError::Missing)
    );
    assert_eq!(full.remove(MAX_POINTS), Err(ReferencePointError::Missing));
    // A damaged record: 101 points, an empty name, a non-finite number are damage, not a crash.
    let mut p = profile();
    p.points.add(point("ok", 1.0, 2.0, None)).unwrap();
    let t = text(&p);
    let mut v: Value = serde_json::from_str(&t).unwrap();
    v["points"] = Value::Array(
        (0..=MAX_POINTS)
            .map(|i| json!({"name": format!("p{i}"), "x": 0, "y": 0}))
            .collect(),
    );
    assert_eq!(read(&v.to_string()), Err(RecordError::Damaged));
    let mut v: Value = serde_json::from_str(&t).unwrap();
    v["points"][0]["name"] = json!("");
    assert_eq!(read(&v.to_string()), Err(RecordError::Damaged));
    let mut v: Value = serde_json::from_str(&t).unwrap();
    v["points"][0]["x"] = json!("far");
    assert_eq!(read(&v.to_string()), Err(RecordError::Damaged));
    let mut v: Value = serde_json::from_str(&t).unwrap();
    v["points"][0]["extra"] = json!(1);
    assert_eq!(read(&v.to_string()), Err(RecordError::Damaged));
}

#[test]
fn s4c_c13_a_point_far_outside_the_travel_is_stored_unchanged() {
    let mut p = profile();
    p.points
        .add(point("Far", -99_999.0, 99_999.0, Some(1234.5)))
        .unwrap();
    let back = read(&text(&p)).unwrap();
    assert_eq!(
        back.points.all()[0],
        point("Far", -99_999.0, 99_999.0, Some(1234.5))
    );
}
