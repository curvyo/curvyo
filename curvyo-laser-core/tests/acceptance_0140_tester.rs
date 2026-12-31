//! Tester acceptance cases for `specs/0140-laser-positioning` criteria 9, 11, 12 and 15 at the
//! pure level: the page's own points (work coordinates, 100 at most, names), the profile point
//! converted to the job file's coordinates by the work offset, the notice for an unknown offset,
//! a deleted point reading as missing, and the page-data round trip. Written from the
//! specification before the implementation was read.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    missing_docs
)]

use curvyo_laser_core::job::{
    PAGE_POINTS_FIELD, PagePoints, PointList, PointUm, Start, StartPoint, checked_name, page_link,
    profile_link, register_key, resolve_start_point, work_offset_notice, work_point_of,
};
use curvyo_library_core::{MachineMm, ReferencePoint, ReferencePoints};
use serde_json::{Map, Value, json};

fn um(x_mm: i64, y_mm: i64) -> PointUm {
    PointUm::new(x_mm * 1000, y_mm * 1000)
}

fn profile(points: &[(&str, f64, f64)]) -> ReferencePoints {
    let list: Vec<ReferencePoint> = points
        .iter()
        .map(|(name, x, y)| ReferencePoint {
            name: (*name).to_owned(),
            x: MachineMm(*x),
            y: MachineMm(*y),
            z: None,
        })
        .collect();
    ReferencePoints::read(list).expect("valid profile points")
}

#[test]
fn c9_a_page_point_is_named_and_kept_in_work_coordinates() {
    let points = PagePoints::default()
        .added("Sheet corner", um(12, 7))
        .unwrap();
    assert_eq!(points.all().len(), 1);
    assert_eq!(points.all()[0].name, "Sheet corner");
    assert_eq!(points.all()[0].at, um(12, 7));
}

#[test]
fn c9_page_points_hold_100_at_most() {
    let mut points = PagePoints::default();
    for i in 0..100 {
        points = points.added(&format!("P{i}"), um(i, 0)).unwrap();
    }
    assert!(points.full());
    assert!(points.added("one too many", um(0, 0)).is_err());
}

#[test]
fn c9_a_name_is_trimmed_and_limited_to_64_characters() {
    assert_eq!(checked_name("  Jig  ").unwrap(), "Jig");
    assert!(checked_name("   ").is_err(), "an empty name is refused");
    assert!(checked_name(&"x".repeat(64)).is_ok());
    assert!(checked_name(&"x".repeat(65)).is_err());
    assert!(
        checked_name("bad\u{0007}bell").is_err(),
        "control characters are refused"
    );
}

#[test]
fn c9_rename_move_and_remove_on_a_page_list() {
    let points = PagePoints::default()
        .added("A", um(1, 1))
        .unwrap()
        .added("B", um(2, 2))
        .unwrap();
    let renamed = points.renamed(0, "Renamed").unwrap();
    assert_eq!(renamed.all()[0].name, "Renamed");
    let moved = renamed.moved(1, um(9, 9)).unwrap();
    assert_eq!(moved.all()[1].at, um(9, 9));
    let removed = moved.removed(0).unwrap();
    assert_eq!(removed.all().len(), 1);
    assert_eq!(removed.all()[0].name, "B");
    assert!(removed.removed(4).is_err());
}

#[test]
fn c15_page_points_round_trip_through_the_page_data() {
    let points = PagePoints::default()
        .added("Corner", um(3, 4))
        .unwrap()
        .added("Jig", um(-2, 5))
        .unwrap();
    let value = points.value().expect("a non-empty list is stored");
    let mut page: Map<String, Value> = Map::new();
    page.insert(register_key(PAGE_POINTS_FIELD), value);
    let back = PagePoints::read(&page);
    assert_eq!(back, points);
}

#[test]
fn c15_an_empty_page_stores_no_points_and_a_page_without_them_opens_empty() {
    assert!(PagePoints::default().value().is_none());
    let back = PagePoints::read(&Map::new());
    assert_eq!(back, PagePoints::default());
}

#[test]
fn c11_a_stored_point_that_was_deleted_reads_as_missing() {
    let page = PagePoints::default().added("Gone", um(5, 5)).unwrap();
    let link = page_link(&page, 0).expect("the link of the point");
    assert_eq!(
        resolve_start_point(&link, &page, &ReferencePoints::default(), um(0, 0)),
        StartPoint::At(um(5, 5))
    );
    let after = page.removed(0).unwrap();
    assert_eq!(
        resolve_start_point(&link, &after, &ReferencePoints::default(), um(0, 0)),
        StartPoint::Missing
    );
}

#[test]
fn c11_the_start_values_are_the_four_old_ones_plus_stored_point() {
    // Stored point is the new value of criterion 11; the others keep their names.
    let all = [
        Start::MachineOrigin,
        Start::HeadPosition,
        Start::HomeThenOrigin,
        Start::UserOrigin,
        Start::StoredPoint,
    ];
    assert_eq!(all.len(), 5);
    assert_eq!(Start::default(), Start::MachineOrigin);
}

#[test]
fn c12_a_profile_point_becomes_machine_minus_the_work_offset() {
    // job = machine - WCO: machine (100, 50) mm with WCO (10, 20) mm is job (90, 30) mm.
    let wco = um(10, 20);
    assert_eq!(
        work_point_of(MachineMm(100.0), MachineMm(50.0), wco),
        um(90, 30)
    );
}

#[test]
fn c12_a_profile_point_resolves_through_the_offset() {
    let profile_points = profile(&[("Jig", 100.0, 50.0)]);
    let link = profile_link(&profile_points, 0).expect("the link");
    assert_eq!(link.list, PointList::Profile);
    assert_eq!(
        resolve_start_point(&link, &PagePoints::default(), &profile_points, um(10, 20)),
        StartPoint::At(um(90, 30))
    );
}

#[test]
fn c12_a_page_point_is_used_as_it_is_whatever_the_offset() {
    let page = PagePoints::default().added("Corner", um(12, 7)).unwrap();
    let link = page_link(&page, 0).expect("the link");
    assert_eq!(link.list, PointList::Page);
    assert_eq!(
        resolve_start_point(&link, &page, &ReferencePoints::default(), um(10, 20)),
        StartPoint::At(um(12, 7))
    );
}

#[test]
fn c12_an_unknown_work_offset_gives_the_notice_for_profile_points_only() {
    assert_eq!(
        work_offset_notice(PointList::Profile, false),
        Some("Work offset unknown, taken as 0.")
    );
    assert_eq!(work_offset_notice(PointList::Profile, true), None);
    assert_eq!(work_offset_notice(PointList::Page, false), None);
}

#[test]
fn c12_unknown_offset_taken_as_zero_puts_the_profile_point_at_its_machine_place() {
    let profile_points = profile(&[("Jig", 100.0, 50.0)]);
    let link = profile_link(&profile_points, 0).unwrap();
    assert_eq!(
        resolve_start_point(&link, &PagePoints::default(), &profile_points, um(0, 0)),
        StartPoint::At(um(100, 50))
    );
}

#[test]
fn c11_a_profile_point_deleted_from_the_profile_reads_as_missing() {
    let profile_points = profile(&[("Jig", 100.0, 50.0)]);
    let link = profile_link(&profile_points, 0).unwrap();
    let empty = ReferencePoints::default();
    assert_eq!(
        resolve_start_point(&link, &PagePoints::default(), &empty, um(0, 0)),
        StartPoint::Missing
    );
}

#[test]
fn c15_page_points_json_is_a_list_of_name_and_position() {
    let page = PagePoints::default().added("Corner", um(3, 4)).unwrap();
    let value = page.value().unwrap();
    assert_eq!(value[0]["name"], json!("Corner"));
    assert!(
        value[0]["at_um"].is_array(),
        "the position is written as at_um: {value}"
    );
}
