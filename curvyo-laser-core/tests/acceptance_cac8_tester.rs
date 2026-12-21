//! Tester's acceptance tests of spec `cac8` slices 1 and 2 at the laser family (criteria 1 to 16 that
//! reach the core): the difference list and its one take (2, 3, 6, 10, 11), the remembered travel as
//! a record-only field (11, and the "never copied to a page" edge), old records loading (11), and the
//! customer's case in laser form. Written from the specification and ADR notes of `cac8` before the
//! implementation's tests were read; the public signatures were read for wiring only.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::too_many_lines,
    clippy::assert_is_empty,
    missing_docs
)]

use curvyo_document_core::DocumentSize;
use curvyo_laser_core::new_profile_id;
use curvyo_laser_core::{
    Amount, FeedRate, MachineProfile, PowerValue, ProfileCopy, ReadField, ReadValues, differences,
    differs, read_record, record_file_name, take_from_machine, write_copy, write_record,
};
use serde_json::Value;

/// A reported set of controller values: nothing answered except what is given.
fn read(
    rapid_x: Option<f64>,
    laser_mode: Option<bool>,
    s_max: Option<u32>,
    travel: Option<[f64; 2]>,
) -> ReadValues {
    ReadValues {
        rapid_x,
        rapid_y: None,
        acceleration_x: None,
        acceleration_y: None,
        laser_mode,
        s_max,
        travel,
    }
}

/// A laser profile with a 400 x 400 mm work area and nothing taken yet.
fn page_400() -> MachineProfile {
    let mut p = MachineProfile::generic_laser();
    p.id = new_profile_id([3; 16]);
    p.work_area = DocumentSize::from_mm(400.0, 400.0);
    p.values.laser_mode = false;
    p.travel_taken = None;
    p
}

fn fields(rows: &[curvyo_laser_core::Difference]) -> Vec<ReadField> {
    rows.iter().map(|r| r.field).collect()
}

fn work_area_row(rows: &[curvyo_laser_core::Difference]) -> Option<curvyo_laser_core::Difference> {
    rows.iter()
        .copied()
        .find(|r| r.field == ReadField::WorkArea)
}

// ---- Criterion 2: a row per field that Take would change; none when nothing would change ----

#[test]
fn cac8_c02_nothing_differs_gives_no_row() {
    let mut p = page_400();
    p.values.rapid_x = Some(FeedRate::new(6000).unwrap());
    p.values.laser_mode = false;
    p.values.max_power = PowerValue::new(255).unwrap();
    p.travel_taken = Some(DocumentSize::from_mm(400.0, 400.0));
    let r = read(Some(6000.0), Some(false), Some(255), Some([400.0, 400.0]));
    assert!(differences(&p, &r).is_empty());
}

#[test]
fn cac8_c02_rate_row_shows_curvyo_and_machine_number() {
    let mut p = page_400();
    p.values.rapid_x = Some(FeedRate::new(6000).unwrap());
    let r = read(Some(5000.0), None, None, None);
    let rows = differences(&p, &r);
    let rate = rows
        .iter()
        .find(|d| d.field == ReadField::RapidX)
        .expect("a RapidX row");
    assert_eq!(rate.curvyo, Amount::Rate(FeedRate::new(6000).unwrap()));
    assert_eq!(rate.machine, Amount::Rate(FeedRate::new(5000).unwrap()));
}

#[test]
fn cac8_c02_rounding_within_whole_numbers_is_no_difference() {
    let mut p = page_400();
    p.values.rapid_x = Some(FeedRate::new(6000).unwrap());
    // 6000.4 rounds to the profile's whole number 6000: Take would change nothing.
    let r = read(Some(6000.4), None, None, None);
    assert!(differences(&p, &r).is_empty());
}

#[test]
fn cac8_c02_laser_mode_difference_is_a_row() {
    let p = page_400();
    let rows = differences(&p, &read(None, Some(true), None, None));
    let mode = rows
        .iter()
        .find(|d| d.field == ReadField::LaserMode)
        .expect("a LaserMode row");
    assert_eq!(mode.curvyo, Amount::Mode(false));
    assert_eq!(mode.machine, Amount::Mode(true));
}

#[test]
fn cac8_c02_take_clears_every_row() {
    let mut p = page_400();
    p.values.laser_mode = false;
    let r = read(Some(5000.0), Some(true), Some(1000), Some([300.0, 400.0]));
    assert!(!differences(&p, &r).is_empty());
    let _ = take_from_machine(&mut p, &r);
    assert!(differences(&p, &r).is_empty(), "after Take no row is left");
}

// ---- Criterion 3: the work area follows the travel unless made smaller on purpose ----

#[test]
fn cac8_c03_customer_case_work_area_row_without_stored_travel() {
    // 400 x 400 page, controller travel 300 x 400, no travel stored yet: one work-area row, no
    // travel row ("Work area 400 × 400 → 300 × 400 mm").
    let p = page_400();
    let rows = differences(&p, &read(None, None, None, Some([300.0, 400.0])));
    let area = work_area_row(&rows).expect("a WorkArea row");
    assert_eq!(
        area.curvyo,
        Amount::Size(DocumentSize::from_mm(400.0, 400.0))
    );
    assert_eq!(
        area.machine,
        Amount::Size(DocumentSize::from_mm(300.0, 400.0))
    );
    assert!(!fields(&rows).contains(&ReadField::TravelX));
    assert!(!fields(&rows).contains(&ReadField::TravelY));
}

#[test]
fn cac8_c03_stored_travel_adds_an_x_travel_row() {
    let mut p = page_400();
    p.travel_taken = Some(DocumentSize::from_mm(400.0, 400.0));
    let rows = differences(&p, &read(None, None, None, Some([300.0, 400.0])));
    let x = rows
        .iter()
        .find(|d| d.field == ReadField::TravelX)
        .expect("a TravelX row once a travel was stored");
    assert_eq!(
        x.curvyo,
        Amount::Length(curvyo_document_core::Length::from_mm(400.0))
    );
    assert_eq!(
        x.machine,
        Amount::Length(curvyo_document_core::Length::from_mm(300.0))
    );
    assert!(
        work_area_row(&rows).is_some(),
        "following area also shows its row"
    );
}

#[test]
fn cac8_c03_own_smaller_area_is_not_offered_when_travel_is_unchanged() {
    // The maker made the area 250 x 250 on purpose after a first Take (travel stored 400 x 400),
    // and the controller's travel is unchanged: no row at all.
    let mut p = page_400();
    p.work_area = DocumentSize::from_mm(250.0, 250.0);
    p.travel_taken = Some(DocumentSize::from_mm(400.0, 400.0));
    let rows = differences(&p, &read(None, None, None, Some([400.0, 400.0])));
    assert!(
        rows.is_empty(),
        "an own area smaller than the travel is never offered"
    );
}

#[test]
fn cac8_c03_own_smaller_area_shows_only_a_travel_that_changed() {
    let mut p = page_400();
    p.work_area = DocumentSize::from_mm(200.0, 200.0);
    p.travel_taken = Some(DocumentSize::from_mm(400.0, 400.0));
    let rows = differences(&p, &read(None, None, None, Some([300.0, 400.0])));
    assert!(
        work_area_row(&rows).is_none(),
        "no work-area row for an own area"
    );
    assert!(rows.iter().any(|d| d.field == ReadField::TravelX));
}

#[test]
fn cac8_c03_larger_than_travel_shows_the_work_area_row() {
    let mut p = page_400();
    p.work_area = DocumentSize::from_mm(500.0, 400.0);
    p.travel_taken = Some(DocumentSize::from_mm(400.0, 400.0));
    let rows = differences(&p, &read(None, None, None, Some([300.0, 400.0])));
    assert!(work_area_row(&rows).is_some());
}

#[test]
fn cac8_c03_first_connect_smaller_area_is_offered_once_to_grow() {
    // No travel stored yet and an area smaller than the controller's travel: counts as following,
    // so the work-area row offers to grow it to the travel.
    let mut p = page_400();
    p.work_area = DocumentSize::from_mm(300.0, 300.0);
    let rows = differences(&p, &read(None, None, None, Some([400.0, 400.0])));
    let area = work_area_row(&rows).expect("offered once");
    assert_eq!(
        area.curvyo,
        Amount::Size(DocumentSize::from_mm(300.0, 300.0))
    );
    assert_eq!(
        area.machine,
        Amount::Size(DocumentSize::from_mm(400.0, 400.0))
    );
}

#[test]
fn cac8_c03_after_typing_the_smaller_area_again_it_is_own_and_not_offered() {
    let mut p = page_400();
    p.work_area = DocumentSize::from_mm(300.0, 300.0);
    let r = read(None, None, None, Some([400.0, 400.0]));
    let _ = take_from_machine(&mut p, &r);
    // The maker types the smaller area again once, after the Take.
    p.work_area = DocumentSize::from_mm(300.0, 300.0);
    assert!(
        differences(&p, &r).is_empty(),
        "own area is not offered again"
    );
}

// ---- Criterion 6: a value outside 1 to 10 000 mm, not finite, or not answered gives no row ----

#[test]
fn cac8_c06_travel_outside_range_or_not_finite_gives_no_work_area_row() {
    let p = page_400();
    for travel in [
        [10_001.0, 400.0],
        [0.5, 400.0],
        [f64::NAN, 400.0],
        [f64::INFINITY, 400.0],
    ] {
        let rows = differences(&p, &read(None, None, None, Some(travel)));
        assert!(
            work_area_row(&rows).is_none(),
            "no row for travel {travel:?}"
        );
    }
}

#[test]
fn cac8_c06_unanswered_travel_gives_no_row() {
    let p = page_400();
    let rows = differences(&p, &read(None, None, None, None));
    assert!(rows.is_empty());
}

// ---- Edge: a controller that sends no settings gives nothing and no error ----

#[test]
fn cac8_edge_controller_without_settings_gives_nothing() {
    let p = page_400();
    let none = read(None, None, None, None);
    let before = p.clone();
    assert!(differences(&p, &none).is_empty());
    let mut q = p.clone();
    let _ = take_from_machine(&mut q, &none);
    assert_eq!(q.work_area, before.work_area);
}

// ---- Criterion 10: the comparison is stateless; a hand edit brings the difference back ----

#[test]
fn cac8_c10_hand_edit_after_take_brings_the_row_back() {
    let mut p = page_400();
    p.values.rapid_x = Some(FeedRate::new(6000).unwrap());
    let r = read(Some(5000.0), None, None, None);
    let _ = take_from_machine(&mut p, &r);
    assert!(differences(&p, &r).is_empty());
    p.values.rapid_x = Some(FeedRate::new(3000).unwrap());
    assert!(
        differences(&p, &r)
            .iter()
            .any(|d| d.field == ReadField::RapidX),
        "a hand edit makes the difference return"
    );
    // And a second call gives the same answer: no memory of a refusal.
    assert_eq!(differences(&p, &r), differences(&p, &r));
}

// ---- Criterion 1 and the edge "Read changes nothing by itself": the comparison borrows the profile ----

#[test]
fn cac8_c01_comparison_leaves_the_profile_as_it_was() {
    let p = page_400();
    let before = p.clone();
    let _ = differences(
        &p,
        &read(Some(5000.0), Some(true), Some(1000), Some([300.0, 400.0])),
    );
    assert_eq!(p, before);
}

// ---- Criterion 11: the remembered travel is a record field, written only when set ----

#[test]
fn cac8_c11_travel_taken_round_trips_in_a_new_record() {
    let mut p = page_400();
    p.travel_taken = Some(DocumentSize::from_mm(300.0, 400.0));
    let text = write_record(&p);
    assert!(
        text.contains("travel_taken_mm"),
        "the field is written when set"
    );
    let back = read_record(&record_file_name(&p.id), &text).expect("the record loads");
    assert_eq!(back.travel_taken, p.travel_taken);
}

#[test]
fn cac8_c11_unset_travel_is_not_written() {
    let p = page_400();
    let text = write_record(&p);
    assert!(!text.contains("travel_taken_mm"), "written only when set");
    let back = read_record(&record_file_name(&p.id), &text).expect("loads");
    assert_eq!(back.travel_taken, None);
}

#[test]
fn cac8_c11_old_laser_record_format_15_loads() {
    let p = page_400();
    let mut v: Value = serde_json::from_str(&write_record(&p)).unwrap();
    v["format_version"] = Value::from(15);
    let text = serde_json::to_string(&v).unwrap();
    let back = read_record(&record_file_name(&p.id), &text).expect("format 15 loads");
    assert_eq!(back.work_area, p.work_area);
    assert_eq!(back.travel_taken, None);
}

// ---- Edge: the remembered travel is never copied to a page and never makes "Differs" appear ----

#[test]
fn cac8_edge_remembered_travel_is_not_copied_to_the_page() {
    let mut p = page_400();
    p.travel_taken = Some(DocumentSize::from_mm(300.0, 400.0));
    let copy = ProfileCopy::of(&p);
    let text = serde_json::to_string(&write_copy(&copy)).unwrap();
    assert!(!text.contains("travel"), "no travel in the page copy");
    assert!(
        !differs(&copy, p.work_area, &p),
        "a remembered travel never makes Differs from profile appear"
    );
}

#[test]
fn cac8_c11_record_format_is_16_when_travel_is_set() {
    let mut p = page_400();
    p.travel_taken = Some(DocumentSize::from_mm(300.0, 400.0));
    let v: Value = serde_json::from_str(&write_record(&p)).unwrap();
    assert_eq!(v["format_version"], 16);
}
