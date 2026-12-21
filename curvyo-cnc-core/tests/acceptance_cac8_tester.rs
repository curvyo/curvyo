//! Tester's acceptance tests of spec `cac8` slices 1 and 2 at the CNC family (criteria 1 to 16 that
//! reach the core): the customer's 400 x 400 mm mill with controller travel 300 mm, the difference
//! list and its one take (2, 3, 6, 10), the remembered travel as a record field (11), old records
//! loading, and the remembered travel never reaching the page copy. Written from the specification
//! and the ADR notes of `cac8` before the implementation's tests were read; public signatures were
//! read for wiring only.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::too_many_lines,
    clippy::assert_is_empty,
    clippy::assigning_clones,
    missing_docs
)]

use curvyo_cnc_core::machine_read::{
    Amount, CncField, CncRead, Difference, differences, take_from_machine,
};
use curvyo_cnc_core::{
    CncCopy, CncProfile, GENERIC_GRBL_ROUTER, RECORD_FORMAT_VERSION, differs, read_record,
    write_copy, write_record,
};
use curvyo_document_core::{DocumentSize, Length};
use serde_json::Value;

/// The generic GRBL router as a page's profile, with a 400 x 400 mm work area and nothing taken.
fn mill_400() -> CncProfile {
    let mut p = GENERIC_GRBL_ROUTER.profile();
    p.id = "0b5f6c2e-9d4a-4c1b-8e7f-1a2b3c4d5e6f".to_owned();
    p.values.work_area = DocumentSize::from_mm(400.0, 400.0);
    p.travel_taken = None;
    p
}

/// What the controller reports: nothing answered except what is given.
fn read(travel: Option<[f64; 2]>, travel_z: Option<f64>) -> CncRead {
    CncRead {
        rapid: [None; 3],
        acceleration: [None; 3],
        s_max: None,
        travel: travel.map(|[w, h]| [Length::from_mm(w), Length::from_mm(h)]),
        travel_z: travel_z.map(Length::from_mm),
    }
}

fn has(rows: &[Difference], field: CncField) -> bool {
    rows.iter().any(|d| d.field == field)
}

// ---- Criterion 2: rows for what Take would change; none when nothing would change ----

#[test]
fn cac8_c02_customer_case_one_row_then_take_clears_it() {
    // The 400 x 400 mm mill, controller travel 300 x 400 mm, nothing stored yet.
    let mut p = mill_400();
    let r = read(Some([300.0, 400.0]), None);
    let rows = differences(&p.values, p.travel_taken, &r);
    assert_eq!(rows.len(), 1, "exactly the work-area row: {rows:?}");
    assert_eq!(rows[0].field, CncField::WorkArea);
    assert_eq!(
        rows[0].curvyo,
        Amount::Size(DocumentSize::from_mm(400.0, 400.0))
    );
    assert_eq!(
        rows[0].machine,
        Amount::Size(DocumentSize::from_mm(300.0, 400.0))
    );

    take_from_machine(&mut p.values, &mut p.travel_taken, &r);
    assert_eq!(p.values.work_area, DocumentSize::from_mm(300.0, 400.0));
    assert!(
        differences(&p.values, p.travel_taken, &r).is_empty(),
        "after Take no row is left"
    );
}

#[test]
fn cac8_c02_z_travel_row_with_curvyo_and_machine_numbers() {
    let mut p = mill_400();
    p.values.z_travel = Length::from_mm(100.0);
    let rows = differences(&p.values, p.travel_taken, &read(None, Some(80.0)));
    let z = rows
        .iter()
        .find(|d| d.field == CncField::TravelZ)
        .expect("a Z travel row");
    assert_eq!(z.curvyo, Amount::Length(Length::from_mm(100.0)));
    assert_eq!(z.machine, Amount::Length(Length::from_mm(80.0)));
}

#[test]
fn cac8_c02_z_travel_within_tolerance_is_no_difference() {
    let mut p = mill_400();
    p.values.z_travel = Length::from_mm(100.0);
    // 0.004 mm is inside the 0.01 mm length tolerance; 0.02 mm is outside it.
    assert!(!has(
        &differences(&p.values, p.travel_taken, &read(None, Some(100.004))),
        CncField::TravelZ
    ));
    assert!(has(
        &differences(&p.values, p.travel_taken, &read(None, Some(100.02))),
        CncField::TravelZ
    ));
}

#[test]
fn cac8_c02_rate_rounding_and_row() {
    let mut p = mill_400();
    let six_thousand = curvyo_cnc_core::FeedMmMin::new(6000.0).unwrap();
    p.values.max_rate[0] = six_thousand;
    let mut r = read(None, None);
    r.rapid[0] = Some(six_thousand); // the whole number the profile holds: no row
    assert!(differences(&p.values, p.travel_taken, &r).is_empty());
    r.rapid[0] = curvyo_cnc_core::FeedMmMin::new(5000.0);
    let rows = differences(&p.values, p.travel_taken, &r);
    assert!(rows.iter().any(|d| matches!(
        d.field,
        CncField::Rate(curvyo_cnc_core::machine_read::Axis::X)
    )));
}

#[test]
fn cac8_c02_spindle_maximum_row() {
    let mut p = mill_400();
    p.values.spindle_min = curvyo_cnc_core::Rpm::new(1_000).unwrap();
    p.values.spindle_max = curvyo_cnc_core::Rpm::new(24_000).unwrap();
    let mut r = read(None, None);
    r.s_max = curvyo_cnc_core::Rpm::new(10_000);
    assert!(has(
        &differences(&p.values, p.travel_taken, &r),
        CncField::SpindleMax
    ));
}

#[test]
fn cac8_c02_nothing_differs_gives_no_row() {
    let mut p = mill_400();
    p.travel_taken = Some(DocumentSize::from_mm(400.0, 400.0));
    let r = read(Some([400.0, 400.0]), None);
    assert!(differences(&p.values, p.travel_taken, &r).is_empty());
}

// ---- Criterion 3: the work area follows the travel unless made smaller on purpose ----

#[test]
fn cac8_c03_following_area_shows_work_area_and_stored_travel_rows() {
    let mut p = mill_400();
    p.travel_taken = Some(DocumentSize::from_mm(400.0, 400.0));
    let rows = differences(&p.values, p.travel_taken, &read(Some([300.0, 400.0]), None));
    assert!(has(&rows, CncField::WorkArea));
    assert!(has(&rows, CncField::TravelX));
    assert!(!has(&rows, CncField::TravelY), "Y did not change");
}

#[test]
fn cac8_c03_own_smaller_area_has_no_work_area_row() {
    let mut p = mill_400();
    p.values.work_area = DocumentSize::from_mm(200.0, 200.0);
    p.travel_taken = Some(DocumentSize::from_mm(400.0, 400.0));
    let rows = differences(&p.values, p.travel_taken, &read(Some([300.0, 400.0]), None));
    assert!(!has(&rows, CncField::WorkArea), "own area is not offered");
    assert!(has(&rows, CncField::TravelX), "the travel itself changed");
}

#[test]
fn cac8_c03_larger_than_travel_shows_the_work_area_row() {
    let mut p = mill_400();
    p.values.work_area = DocumentSize::from_mm(500.0, 400.0);
    p.travel_taken = Some(DocumentSize::from_mm(400.0, 400.0));
    let rows = differences(&p.values, p.travel_taken, &read(Some([300.0, 400.0]), None));
    assert!(has(&rows, CncField::WorkArea));
}

#[test]
fn cac8_c03_first_connect_smaller_area_is_offered_once_to_grow() {
    let mut p = mill_400();
    p.values.work_area = DocumentSize::from_mm(300.0, 300.0);
    let rows = differences(&p.values, p.travel_taken, &read(Some([400.0, 400.0]), None));
    assert!(
        has(&rows, CncField::WorkArea),
        "counts as following, so offered"
    );
}

#[test]
fn cac8_c03_smaller_area_typed_again_after_take_is_own() {
    let mut p = mill_400();
    p.values.work_area = DocumentSize::from_mm(300.0, 300.0);
    let r = read(Some([400.0, 400.0]), None);
    take_from_machine(&mut p.values, &mut p.travel_taken, &r);
    // The maker types the smaller area again once.
    p.values.work_area = DocumentSize::from_mm(300.0, 300.0);
    assert!(
        differences(&p.values, p.travel_taken, &r).is_empty(),
        "an own area is not offered to grow again"
    );
}

// ---- Criterion 6: travel outside 1 to 10 000 mm, not finite, or not answered gives no row ----

#[test]
fn cac8_c06_out_of_range_or_not_finite_travel_gives_no_row() {
    let p = mill_400();
    for travel in [
        [10_001.0, 400.0],
        [0.5, 400.0],
        [f64::NAN, 400.0],
        [f64::INFINITY, 400.0],
    ] {
        let rows = differences(&p.values, p.travel_taken, &read(Some(travel), None));
        assert!(!has(&rows, CncField::WorkArea), "no row for {travel:?}");
    }
}

#[test]
fn cac8_c06_not_finite_z_travel_gives_no_row() {
    let mut p = mill_400();
    p.values.z_travel = Length::from_mm(100.0);
    let rows = differences(&p.values, p.travel_taken, &read(None, Some(f64::NAN)));
    assert!(!has(&rows, CncField::TravelZ));
}

#[test]
fn cac8_c06_unanswered_values_give_no_row() {
    let p = mill_400();
    assert!(differences(&p.values, p.travel_taken, &read(None, None)).is_empty());
}

// ---- Edge: a controller that sends no settings gives nothing and no error ----

#[test]
fn cac8_edge_controller_without_settings_gives_nothing_and_takes_nothing() {
    let p = mill_400();
    let none = read(None, None);
    assert!(differences(&p.values, p.travel_taken, &none).is_empty());
    let mut values = p.values.clone();
    let mut taken = None;
    take_from_machine(&mut values, &mut taken, &none);
    assert_eq!(values.work_area, p.values.work_area);
    assert_eq!(taken, None);
}

// ---- Criterion 10: the comparison is stateless; a hand edit brings the row back ----

#[test]
fn cac8_c10_hand_edit_after_take_brings_the_row_back() {
    let mut p = mill_400();
    let r = read(Some([300.0, 400.0]), None);
    take_from_machine(&mut p.values, &mut p.travel_taken, &r);
    assert!(differences(&p.values, p.travel_taken, &r).is_empty());
    p.values.work_area = DocumentSize::from_mm(350.0, 400.0);
    p.values.work_area = DocumentSize::from_mm(400.0, 400.0);
    p.travel_taken = None;
    assert!(
        has(
            &differences(&p.values, p.travel_taken, &r),
            CncField::WorkArea
        ),
        "after a hand edit the difference returns"
    );
}

// ---- Criterion 1: the comparison borrows and changes nothing ----

#[test]
fn cac8_c01_comparison_changes_nothing() {
    let p = mill_400();
    let before = p.clone();
    let _ = differences(
        &p.values,
        p.travel_taken,
        &read(Some([300.0, 400.0]), Some(80.0)),
    );
    assert_eq!(p, before);
}

// ---- Criterion 11: the remembered travel is a record field, record format 20 ----

#[test]
fn cac8_c11_record_format_is_20() {
    assert_eq!(RECORD_FORMAT_VERSION, 20);
}

fn no_sets(_: &[curvyo_document_core::FixtureSetRecord]) -> Value {
    Value::Array(Vec::new())
}

#[test]
fn cac8_c11_travel_taken_round_trips_in_a_new_record() {
    let mut p = mill_400();
    p.travel_taken = Some(DocumentSize::from_mm(300.0, 400.0));
    let text = write_record(&p, no_sets);
    assert!(text.contains("travel_taken_mm"), "written when set");
    let v: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["format_version"], 20);
    let back = read_record(&format!("{}.json", p.id), &text, |_| Some(Vec::new())).expect("loads");
    assert_eq!(back.travel_taken, p.travel_taken);
}

#[test]
fn cac8_c11_unset_travel_is_not_written() {
    let p = mill_400();
    let text = write_record(&p, no_sets);
    assert!(!text.contains("travel_taken_mm"), "written only when set");
}

#[test]
fn cac8_c11_old_cnc_record_format_19_loads() {
    let p = mill_400();
    let mut v: Value = serde_json::from_str(&write_record(&p, no_sets)).unwrap();
    v["format_version"] = Value::from(19);
    let text = serde_json::to_string(&v).unwrap();
    let back = read_record(&format!("{}.json", p.id), &text, |_| Some(Vec::new()))
        .expect("format 19 loads");
    assert_eq!(back.values.work_area, p.values.work_area);
    assert_eq!(back.travel_taken, None);
}

// ---- Edge: the remembered travel is never copied to a page nor makes "Differs" appear ----

#[test]
fn cac8_edge_remembered_travel_is_not_copied_to_the_page() {
    let mut p = mill_400();
    p.travel_taken = Some(DocumentSize::from_mm(300.0, 400.0));
    let copy = CncCopy::of(&p);
    let text = serde_json::to_string(&write_copy(&copy)).unwrap();
    assert!(
        !text.contains("travel_taken"),
        "no remembered travel in the page copy"
    );
    assert!(
        !differs(&copy, &p),
        "a remembered travel never makes Differs appear"
    );
}
