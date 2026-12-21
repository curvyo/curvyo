//! `specs/cac8` slice 1, criteria 2, 3 and 6: where the laser profile differs from the
//! controller, and what Take from machine does to the work area and the remembered travel.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use curvyo_document_core::DocumentSize;
use curvyo_laser_core::{
    Amount, MachineProfile, ReadField, ReadValues, differences, take_from_machine,
};

fn size(w: f64, h: f64) -> DocumentSize {
    DocumentSize::from_mm(w, h)
}

fn travel(w: f64, h: f64) -> ReadValues {
    ReadValues {
        travel: Some([w, h]),
        ..ReadValues::default()
    }
}

fn profile(w: f64, h: f64, taken: Option<[f64; 2]>) -> MachineProfile {
    let mut p = MachineProfile::generic_laser();
    p.work_area = size(w, h);
    p.travel_taken = taken.map(|[x, y]| size(x, y));
    p
}

fn fields(p: &MachineProfile, read: &ReadValues) -> Vec<ReadField> {
    differences(p, read).iter().map(|d| d.field).collect()
}

/// The customer's case on the laser: a 400 x 400 page and a travel of 300 x 400, no travel taken
/// yet: one work-area row and no travel row; one Take clears it.
#[test]
fn the_first_take_shows_the_work_area_and_no_travel_row() {
    let mut p = profile(400.0, 400.0, None);
    let read = travel(300.0, 400.0);
    let rows = differences(&p, &read);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].field, ReadField::WorkArea);
    assert_eq!(rows[0].curvyo, Amount::Size(size(400.0, 400.0)));
    assert_eq!(rows[0].machine, Amount::Size(size(300.0, 400.0)));
    take_from_machine(&mut p, &read);
    assert!(
        differences(&p, &read).is_empty(),
        "no row is left after Take"
    );
    assert_eq!(p.travel_taken, Some(size(300.0, 400.0)));
    assert_eq!(p.work_area, size(300.0, 400.0));
}

#[test]
fn a_following_area_and_a_changed_travel_show_the_area_and_the_travel() {
    let p = profile(400.0, 400.0, Some([400.0, 400.0]));
    let rows = differences(&p, &travel(300.0, 400.0));
    assert_eq!(
        rows.iter().map(|d| d.field).collect::<Vec<_>>(),
        [ReadField::WorkArea, ReadField::TravelX]
    );
    assert_eq!(rows[1].curvyo, Amount::Length(size(400.0, 0.0).width));
    assert_eq!(rows[1].machine, Amount::Length(size(300.0, 0.0).width));
}

#[test]
fn an_area_made_smaller_on_purpose_is_never_offered_again() {
    let p = profile(350.0, 250.0, Some([400.0, 400.0]));
    assert_eq!(fields(&p, &travel(400.0, 400.0)), Vec::new());
    // The travel itself moved, still above the area: a travel row, no work-area row.
    assert_eq!(fields(&p, &travel(380.0, 400.0)), [ReadField::TravelX]);
}

#[test]
fn an_own_area_larger_than_the_travel_is_capped_per_side() {
    let mut p = profile(350.0, 250.0, Some([400.0, 400.0]));
    let read = travel(300.0, 400.0);
    let rows = differences(&p, &read);
    assert_eq!(rows[0].field, ReadField::WorkArea);
    assert_eq!(rows[0].machine, Amount::Size(size(300.0, 250.0)));
    take_from_machine(&mut p, &read);
    assert_eq!(p.work_area, size(300.0, 250.0));
    assert_eq!(differences(&p, &read), Vec::new());
    assert!(
        !p.read_from_machine.contains(&ReadField::WorkArea),
        "an own area is not marked as read from the machine"
    );
}

/// The stated consequence: no travel stored and a smaller area counts as following.
#[test]
fn without_a_stored_travel_a_smaller_area_is_offered_to_grow_once() {
    let mut p = profile(300.0, 300.0, None);
    let read = travel(400.0, 400.0);
    assert_eq!(fields(&p, &read), [ReadField::WorkArea]);
    take_from_machine(&mut p, &read);
    // The maker types the smaller area again: now it is own and not offered again.
    p.work_area = size(300.0, 300.0);
    assert_eq!(differences(&p, &read), Vec::new());
}

#[test]
fn lengths_differ_above_a_hundredth_of_a_millimetre() {
    let p = profile(400.0, 300.0, None);
    assert_eq!(fields(&p, &travel(400.01, 300.0)), Vec::new());
    assert_eq!(fields(&p, &travel(400.0, 299.99)), Vec::new());
    assert_eq!(fields(&p, &travel(400.011, 300.0)), [ReadField::WorkArea]);
    assert_eq!(fields(&p, &travel(400.0, 300.05)), [ReadField::WorkArea]);
}

/// Criterion 6: a travel outside 1 to 10,000 mm, not finite, or not reported gives no row.
#[test]
fn an_unusable_travel_gives_no_row_and_no_change() {
    let p = profile(400.0, 300.0, Some([400.0, 300.0]));
    for bad in [
        [0.99, 300.0],
        [400.0, 10_000.01],
        [0.0, 300.0],
        [-400.0, 850.0],
        [f64::NAN, 850.0],
        [400.0, f64::INFINITY],
    ] {
        assert_eq!(fields(&p, &travel(bad[0], bad[1])), Vec::new(), "{bad:?}");
    }
    assert_eq!(fields(&p, &ReadValues::default()), Vec::new());
    let mut q = p.clone();
    take_from_machine(&mut q, &travel(0.0, 300.0));
    assert_eq!(q, p);
}

#[test]
fn rates_accelerations_power_and_mode_show_what_a_take_would_change() {
    let mut p = MachineProfile::generic_laser();
    let read = ReadValues {
        rapid_x: Some(20040.4),
        rapid_y: Some(p.values.rapid_y_or_max().get().into()),
        acceleration_x: Some(1500.0),
        acceleration_y: Some(5.0),
        laser_mode: Some(!p.values.laser_mode),
        s_max: Some(800),
        ..ReadValues::default()
    };
    let got = fields(&p, &read);
    assert!(got.contains(&ReadField::RapidX));
    assert!(
        !got.contains(&ReadField::RapidY),
        "equal to the effective value"
    );
    assert!(got.contains(&ReadField::AccelerationX));
    assert!(
        !got.contains(&ReadField::AccelerationY),
        "out of range: skipped"
    );
    assert!(got.contains(&ReadField::LaserMode));
    assert!(got.contains(&ReadField::MaxPower));
    take_from_machine(&mut p, &read);
    assert!(
        differences(&p, &read).is_empty(),
        "20040.4 rounds to the stored 20040"
    );
}

#[test]
fn rows_come_in_the_order_of_the_block() {
    let p = profile(400.0, 400.0, Some([400.0, 400.0]));
    let read = ReadValues {
        rapid_x: Some(1234.0),
        acceleration_x: Some(321.0),
        laser_mode: Some(!p.values.laser_mode),
        s_max: Some(77),
        travel: Some([300.0, 300.0]),
        ..ReadValues::default()
    };
    assert_eq!(
        fields(&p, &read),
        [
            ReadField::WorkArea,
            ReadField::TravelX,
            ReadField::TravelY,
            ReadField::RapidX,
            ReadField::AccelerationX,
            ReadField::MaxPower,
            ReadField::LaserMode
        ]
    );
}

#[test]
fn a_take_marks_the_read_fields_and_the_travel_is_never_a_mark() {
    let mut p = profile(400.0, 400.0, None);
    take_from_machine(&mut p, &travel(300.0, 400.0));
    assert!(p.read_from_machine.contains(&ReadField::WorkArea));
    assert!(ReadField::parse("travel_x").is_none());
    assert!(ReadField::parse("work_area").is_some());
}

// Record format 16 (criterion 11): the travel last taken, record-only.
mod record {
    use curvyo_document_core::DocumentSize;
    use curvyo_laser_core::{
        MachineProfile, ProfileCopy, RecordError, read_record, record_file_name, write_copy,
        write_record,
    };

    const ID: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";
    const GOLDEN: &str = include_str!("fixtures/machine_profiles/format16_travel_taken.json");
    const OLD: &str = include_str!("fixtures/machine_profiles/format15_power_test.json");

    fn with_travel() -> MachineProfile {
        let mut p = MachineProfile::generic_laser();
        ID.clone_into(&mut p.id);
        "Ortur LM3".clone_into(&mut p.values.name);
        p.travel_taken = Some(DocumentSize::from_mm(300.0, 400.0));
        p
    }

    #[test]
    fn the_golden_format_16_record_round_trips() {
        let text = write_record(&with_travel());
        if std::env::var_os("CURVYO_BLESS").is_some() {
            std::fs::write(
                format!(
                    "{}/tests/fixtures/machine_profiles/format16_travel_taken.json",
                    env!("CARGO_MANIFEST_DIR")
                ),
                &text,
            )
            .unwrap();
        }
        assert_eq!(GOLDEN, text);
        assert!(GOLDEN.starts_with("{\n  \"format_version\": 16,"));
        let read = read_record(&record_file_name(ID), GOLDEN).unwrap();
        assert_eq!(read, with_travel());
        assert_eq!(write_record(&read), GOLDEN);
    }

    #[test]
    fn a_format_15_record_loads_without_a_travel_and_stays_15() {
        let read = read_record(&record_file_name(ID), OLD).unwrap();
        assert_eq!(read.travel_taken, None);
        assert_eq!(write_record(&read), OLD);
        let text = write_record(&MachineProfile::generic_laser());
        assert!(!text.contains("travel_taken_mm"));
    }

    #[test]
    fn a_travel_taken_below_16_or_out_of_range_is_damaged_and_never_on_a_page() {
        let name = record_file_name(ID);
        let older = GOLDEN.replacen("\"format_version\": 16", "\"format_version\": 15", 1);
        assert_eq!(read_record(&name, &older), Err(RecordError::Damaged));
        // Damage the value inside `travel_taken_mm`, not the work area that holds the same number.
        let at = GOLDEN.find("travel_taken_mm").unwrap();
        let (head, tail) = GOLDEN.split_at(at);
        let wild = format!("{head}{}", tail.replacen("300.0", "0.5", 1));
        assert_ne!(wild, GOLDEN);
        assert_eq!(read_record(&name, &wild), Err(RecordError::Damaged));
        let newer = GOLDEN.replacen("\"format_version\": 16", "\"format_version\": 17", 1);
        assert_eq!(read_record(&name, &newer), Err(RecordError::Newer));
        let copy = write_copy(&ProfileCopy::of(&with_travel()));
        assert!(!format!("{copy:?}").contains("travel"));
    }
}

/// Criterion 5 at the core: a take of a travel writes the work area, the travel taken and the mark
/// of the work area, and nothing else of the profile.
#[test]
fn a_take_of_a_travel_changes_only_the_size_the_travel_taken_and_its_mark() {
    let mut p = profile(400.0, 400.0, None);
    let before = p.clone();
    take_from_machine(&mut p, &travel(300.0, 400.0));
    let mut expected = before;
    expected.work_area = size(300.0, 400.0);
    expected.travel_taken = Some(size(300.0, 400.0));
    expected.read_from_machine.insert(ReadField::WorkArea);
    assert_eq!(p, expected);
}
