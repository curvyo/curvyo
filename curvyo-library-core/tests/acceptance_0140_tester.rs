//! Tester acceptance cases for `specs/0140-laser-positioning` criterion 9 (the profile's
//! reference points: name, X and Y in mm, optional Z, 100 at most), written from the
//! specification before the implementation was read.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    missing_docs
)]

use curvyo_library_core::{
    MachineMm, ReferencePoint, ReferencePointError as PointError, ReferencePoints,
};

fn point(name: &str, x: f64, y: f64) -> ReferencePoint {
    ReferencePoint {
        name: name.to_owned(),
        x: MachineMm(x),
        y: MachineMm(y),
        z: None,
    }
}

#[test]
fn c9_a_point_has_name_x_and_y_in_machine_mm() {
    let mut list = ReferencePoints::default();
    list.add(point("Jig corner", 12.5, -3.25)).unwrap();
    let saved = &list.all()[0];
    assert_eq!(saved.name, "Jig corner");
    assert_eq!(saved.x.0, 12.5);
    assert_eq!(saved.y.0, -3.25);
    assert!(saved.z.is_none());
}

#[test]
fn c9_z_is_optional_and_absent_z_is_not_written() {
    let plain = point("Plain", 1.0, 2.0);
    let value = serde_json::to_value(&plain).unwrap();
    assert!(
        value.get("z").is_none(),
        "a point without Z writes no z key: {value}"
    );

    let mut with_z = point("Mill", 1.0, 2.0);
    with_z.z = Some(MachineMm(-5.0));
    let mut list = ReferencePoints::default();
    list.add(with_z.clone()).unwrap();
    assert_eq!(list.all()[0].z, Some(MachineMm(-5.0)));
}

#[test]
fn c9_the_list_holds_100_points_and_refuses_the_101st() {
    let mut list = ReferencePoints::default();
    for i in 0..100 {
        list.add(point(&format!("P{i}"), f64::from(i), 0.0))
            .unwrap();
    }
    assert_eq!(list.all().len(), 100);
    assert_eq!(
        list.add(point("one too many", 0.0, 0.0)),
        Err(PointError::Full)
    );
    assert_eq!(list.all().len(), 100);
}

#[test]
fn c9_a_stored_list_of_101_points_is_damaged() {
    let points: Vec<ReferencePoint> = (0..101)
        .map(|i| point(&format!("P{i}"), 0.0, 0.0))
        .collect();
    assert!(ReferencePoints::read(points).is_none());
}

#[test]
fn c9_a_stored_list_of_100_points_opens() {
    let points: Vec<ReferencePoint> = (0..100)
        .map(|i| point(&format!("P{i}"), 0.0, 0.0))
        .collect();
    let list = ReferencePoints::read(points).expect("100 points are allowed");
    assert_eq!(list.all().len(), 100);
}

#[test]
fn c9_names_are_1_to_64_characters() {
    let mut list = ReferencePoints::default();
    assert_eq!(list.add(point("", 0.0, 0.0)), Err(PointError::Name));
    assert!(list.add(point(&"a".repeat(64), 0.0, 0.0)).is_ok());
    assert_eq!(
        list.add(point(&"a".repeat(65), 0.0, 0.0)),
        Err(PointError::Name)
    );
    assert_eq!(list.all().len(), 1);
}

#[test]
fn c9_a_name_is_counted_in_characters_not_bytes() {
    // 64 umlauts are 128 bytes but 64 characters: allowed.
    let mut list = ReferencePoints::default();
    assert!(list.add(point(&"ä".repeat(64), 0.0, 0.0)).is_ok());
    assert_eq!(
        list.add(point(&"ä".repeat(65), 0.0, 0.0)),
        Err(PointError::Name)
    );
}

#[test]
fn c9_a_position_that_is_not_a_number_is_refused() {
    let mut list = ReferencePoints::default();
    assert_eq!(
        list.add(point("bad", f64::NAN, 0.0)),
        Err(PointError::Position)
    );
    assert_eq!(
        list.add(point("bad", 0.0, f64::INFINITY)),
        Err(PointError::Position)
    );
    assert!(list.is_empty());
}

#[test]
fn c9_rename_delete_and_set_from_here_keep_the_other_points() {
    let mut list = ReferencePoints::default();
    list.add(point("A", 1.0, 1.0)).unwrap();
    list.add(point("B", 2.0, 2.0)).unwrap();
    list.rename(0, "Renamed").unwrap();
    assert_eq!(list.all()[0].name, "Renamed");
    assert_eq!(list.all()[0].x.0, 1.0);
    list.reposition(1, (MachineMm(7.0), MachineMm(8.0), None))
        .unwrap();
    assert_eq!(list.all()[1].x.0, 7.0);
    assert_eq!(list.all()[1].y.0, 8.0);
    list.remove(0).unwrap();
    assert_eq!(list.all().len(), 1);
    assert_eq!(list.all()[0].name, "B");
    assert_eq!(list.remove(5), Err(PointError::Missing));
}

#[test]
fn c9_the_list_round_trips_through_json() {
    let mut list = ReferencePoints::default();
    list.add(point("A", 1.5, 2.5)).unwrap();
    let text = serde_json::to_string(&list).unwrap();
    let back: ReferencePoints = serde_json::from_str(&text).unwrap();
    assert_eq!(back, list);
}
