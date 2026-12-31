//! `specs/cac8` slice 1 in the CNC core (criteria 2, 3, 6, 11): where a mill profile differs from
//! the controller, what Take from machine does, and the record (format 20) that remembers the
//! travel. `CURVYO_BLESS=1` rewrites the goldens.
#![allow(clippy::unwrap_used, clippy::float_cmp)]

use curvyo_cnc_core::machine_read::{
    Amount, Axis, CncField, CncRead, differences, take_from_machine,
};
use curvyo_cnc_core::{AccelMmS2, FeedMmMin, Rpm};
use curvyo_cnc_core::{CncValues, GENERIC_GRBL_ROUTER, RecordError, read_record, write_record};
use curvyo_document_core::{DocumentSize, Length};
use curvyo_library_core::ProgramLines;

const ID: &str = "0b5f6c2e-9d4a-4c1b-8e7f-1a2b3c4d5e6f";

fn size(w: f64, h: f64) -> DocumentSize {
    DocumentSize::from_mm(w, h)
}

fn mill(w: f64, h: f64) -> CncValues {
    let mut v = GENERIC_GRBL_ROUTER.profile().values;
    v.work_area = size(w, h);
    v
}

fn travel(w: f64, h: f64) -> CncRead {
    CncRead {
        travel: Some([Length::from_mm(w), Length::from_mm(h)]),
        ..CncRead::default()
    }
}

fn fields(v: &CncValues, taken: Option<DocumentSize>, read: &CncRead) -> Vec<CncField> {
    differences(v, taken, read)
        .iter()
        .map(|d| d.field)
        .collect()
}

/// The customer's case: a 400 x 400 mm mill page and a controller travel of 300 mm.
#[test]
fn the_customers_case_reads_work_area_400_400_to_300_400_and_one_take_clears_it() {
    let mut v = mill(400.0, 400.0);
    let mut taken = None;
    let read = travel(300.0, 400.0);
    let rows = differences(&v, taken, &read);
    assert_eq!(rows.len(), 1, "no X travel row without a stored travel");
    assert_eq!(rows[0].field, CncField::WorkArea);
    assert_eq!(rows[0].curvyo, Amount::Size(size(400.0, 400.0)));
    assert_eq!(rows[0].machine, Amount::Size(size(300.0, 400.0)));
    take_from_machine(&mut v, &mut taken, &read);
    assert_eq!(differences(&v, taken, &read), Vec::new());
    assert_eq!(v.work_area, size(300.0, 400.0));
    assert_eq!(taken, Some(size(300.0, 400.0)));
}

#[test]
fn a_following_area_shows_the_travel_row_too_and_an_own_area_does_not() {
    let following = mill(400.0, 400.0);
    let both = fields(&following, Some(size(400.0, 400.0)), &travel(300.0, 400.0));
    assert_eq!(both, [CncField::WorkArea, CncField::TravelX]);
    let own = mill(350.0, 250.0);
    assert_eq!(
        fields(&own, Some(size(400.0, 400.0)), &travel(400.0, 400.0)),
        Vec::new()
    );
    assert_eq!(
        fields(&own, Some(size(400.0, 400.0)), &travel(380.0, 400.0)),
        [CncField::TravelX]
    );
    let mut capped = mill(350.0, 250.0);
    let mut taken = Some(size(400.0, 400.0));
    take_from_machine(&mut capped, &mut taken, &travel(300.0, 400.0));
    assert_eq!(capped.work_area, size(300.0, 250.0));
}

/// Criterion 6: outside 10 to 5,000 mm for a mill, not finite or not answered: no row, no change.
#[test]
fn an_unusable_travel_gives_no_row() {
    let v = mill(400.0, 400.0);
    for bad in [
        [9.99, 400.0],
        [400.0, 5000.01],
        [f64::NAN, 400.0],
        [400.0, f64::INFINITY],
    ] {
        assert!(
            fields(&v, None, &travel(bad[0], bad[1])).is_empty(),
            "{bad:?}"
        );
    }
    assert_eq!(fields(&v, None, &CncRead::default()), Vec::new());
}

#[test]
fn z_travel_takes_its_safe_and_change_heights_down_and_still_writes_and_reads() {
    let mut v = mill(300.0, 300.0);
    v.z_travel = Length::from_mm(60.0);
    v.safe_height = Length::from_mm(30.0);
    v.change.change_height = Length::from_mm(50.0);
    let mut taken = None;
    let read = CncRead {
        travel_z: Some(Length::from_mm(8.0)),
        ..CncRead::default()
    };
    let rows = differences(&v, taken, &read);
    assert_eq!(
        rows.iter().map(|d| d.field).collect::<Vec<_>>(),
        [
            CncField::TravelZ,
            CncField::SafeHeight,
            CncField::ChangeHeight
        ],
        "the heights a take lowers have rows"
    );
    assert_eq!(rows[0].machine, Amount::Length(Length::from_mm(8.0)));
    assert_eq!(rows[1].curvyo, Amount::Length(Length::from_mm(30.0)));
    assert_eq!(rows[1].machine, Amount::Length(Length::from_mm(8.0)));
    assert_eq!(rows[2].curvyo, Amount::Length(Length::from_mm(50.0)));
    assert_eq!(rows[2].machine, Amount::Length(Length::from_mm(8.0)));
    take_from_machine(&mut v, &mut taken, &read);
    assert!(v.safe_height.as_mm() <= 8.0);
    assert!(v.is_valid(), "the values stay valid");
    assert_eq!(differences(&v, taken, &read), Vec::new());
    // The record that is written from them still loads.
    let mut profile = GENERIC_GRBL_ROUTER.profile();
    ID.clone_into(&mut profile.id);
    profile.values = v;
    profile.travel_taken = taken;
    let text = write_record(&profile, |_| serde_json::json!([]));
    assert!(read_record(&format!("{ID}.json"), &text, |_| Some(Vec::new())).is_ok());
}

#[test]
fn a_z_travel_outside_one_to_a_thousand_mm_is_skipped() {
    let v = mill(300.0, 300.0);
    for z in [0.5, 1000.5, f64::NAN] {
        let read = CncRead {
            travel_z: Some(Length::from_mm(z)),
            ..CncRead::default()
        };
        assert_eq!(fields(&v, None, &read), Vec::new(), "{z}");
    }
}

#[test]
fn rates_accelerations_and_spindle_show_what_a_take_would_change_and_clear_after() {
    let mut v = mill(300.0, 300.0);
    let read = CncRead {
        rapid: [
            FeedMmMin::new(5000.0),
            FeedMmMin::new(0.0),
            FeedMmMin::new(2000.0),
        ],
        acceleration: [AccelMmS2::new(100.0), None, AccelMmS2::new(20000.0)],
        s_max: Rpm::new(24000),
        ..CncRead::default()
    };
    let got = fields(&v, None, &read);
    assert!(got.contains(&CncField::Rate(Axis::X)));
    assert!(!got.contains(&CncField::Rate(Axis::Y)), "0 is out of range");
    assert!(got.contains(&CncField::Rate(Axis::Z)));
    assert!(got.contains(&CncField::Acceleration(Axis::X)));
    assert!(
        !got.contains(&CncField::Acceleration(Axis::Y)),
        "not answered"
    );
    assert!(
        !got.contains(&CncField::Acceleration(Axis::Z)),
        "20,000 is out of range"
    );
    assert!(got.contains(&CncField::SpindleMax));
    let mut taken = None;
    take_from_machine(&mut v, &mut taken, &read);
    assert_eq!(differences(&v, taken, &read), Vec::new());
    assert_eq!(v.max_rate[0].get(), 5000.0);
}

#[test]
fn a_spindle_maximum_below_the_minimum_is_skipped() {
    let mut v = mill(300.0, 300.0);
    v.spindle_min = Rpm::new(8000).unwrap();
    let read = CncRead {
        s_max: Rpm::new(5000),
        ..CncRead::default()
    };
    assert_eq!(fields(&v, None, &read), Vec::new());
}

#[test]
fn lengths_differ_above_a_hundredth_of_a_millimetre() {
    let v = mill(300.0, 300.0);
    assert_eq!(fields(&v, None, &travel(300.01, 300.0)), Vec::new());
    assert_eq!(
        fields(&v, None, &travel(300.02, 300.0)),
        [CncField::WorkArea]
    );
}

fn json_golden(name: &str, text: &str) {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("CURVYO_BLESS").is_some() {
        std::fs::write(&path, text).unwrap();
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "{name}");
}

fn sets(_: &[curvyo_document_core::FixtureSetRecord]) -> serde_json::Value {
    serde_json::json!([])
}

#[allow(clippy::unnecessary_wraps, reason = "the shape of `ReadSets`")]
fn no_sets(_: serde_json::Value) -> Option<Vec<curvyo_document_core::FixtureSetRecord>> {
    Some(Vec::new())
}

fn user() -> curvyo_cnc_core::CncProfile {
    let mut profile = GENERIC_GRBL_ROUTER.profile();
    ID.clone_into(&mut profile.id);
    profile.modified = 1_700_000_000_000;
    "My router".clone_into(&mut profile.values.name);
    profile
}

/// Criterion 11: a record with a travel taken is format 20 and round-trips; the golden is the text.
#[test]
fn a_record_with_a_travel_taken_is_format_20_and_round_trips() {
    let mut profile = user();
    profile.travel_taken = Some(size(300.0, 400.0));
    let text = write_record(&profile, sets);
    json_golden("cnc_record_travel_taken.json", &text);
    assert!(text.contains("\"format_version\": 20"));
    let read = read_record(&format!("{ID}.json"), &text, no_sets).unwrap();
    assert_eq!(read, profile);
    assert_eq!(write_record(&read, sets), text);
}

/// Criterion 11: an older record loads without a travel and is written back at its old format.
#[test]
fn an_older_record_loads_and_keeps_its_format() {
    let old = include_str!("fixtures/cnc_record_program_lines.json");
    let profile = read_record(&record_name(old), old, no_sets).unwrap();
    assert_eq!(profile.travel_taken, None);
    assert_eq!(
        profile.values.program,
        ProgramLines {
            header: profile.values.program.header.clone(),
            footer: profile.values.program.footer.clone(),
        }
    );
    let rewritten = write_record(&profile, sets);
    assert!(
        rewritten.contains("\"format_version\": 16"),
        "not raised to 20"
    );
    // A record without a travel taken never writes the key.
    assert!(!write_record(&user(), sets).contains("travel_taken_mm"));
}

fn record_name(text: &str) -> String {
    let value: serde_json::Value = serde_json::from_str(text).unwrap();
    format!("{}.json", value["id"].as_str().unwrap())
}

#[test]
fn a_travel_taken_below_format_20_or_out_of_range_is_damaged() {
    let mut profile = user();
    profile.travel_taken = Some(size(300.0, 400.0));
    let text = write_record(&profile, sets);
    let name = format!("{ID}.json");
    let older = text.replacen("\"format_version\": 20", "\"format_version\": 19", 1);
    assert_eq!(
        read_record(&name, &older, no_sets),
        Err(RecordError::Damaged)
    );
    // Damage the value inside `travel_taken_mm`, not the work area that holds the same number.
    let at = text.find("travel_taken_mm").unwrap();
    let (head, tail) = text.split_at(at);
    let wild = format!("{head}{}", tail.replacen("300.0", "9.0", 1));
    assert_ne!(wild, text);
    assert_eq!(
        read_record(&name, &wild, no_sets),
        Err(RecordError::Damaged)
    );
    let newer = text.replacen("\"format_version\": 20", "\"format_version\": 23", 1);
    assert_eq!(read_record(&name, &newer, no_sets), Err(RecordError::Newer));
}

/// Criterion 11: the last format 19 record (a changer) loads without a travel and stays format 19.
#[test]
fn a_format_19_record_loads_and_stays_format_19() {
    let mut profile = user();
    profile.values.changer = Some(Box::new(crate::changer_3q0n_s9::changer(2)));
    let text = write_record(&profile, sets);
    json_golden("cnc_record_format19_changer.json", &text);
    assert!(text.contains("\"format_version\": 19"));
    let read = read_record(&format!("{ID}.json"), &text, no_sets).unwrap();
    assert_eq!(read.travel_taken, None);
    assert_eq!(write_record(&read, sets), text);
}

/// Slice 4 criterion 41: a record with a tool table copy is format 21 and round-trips; the golden
/// is the text.
#[test]
fn a_record_with_a_tool_table_is_format_21_and_round_trips() {
    let mut profile = user();
    profile.tool_table = Some(serde_json::json!({
        "format": 1,
        "tools": [{ "number": 7, "tool_id": "builtin-flat-3", "name": "Flat 3 mm", "length_mm": 38.0 }]
    }));
    let text = write_record(&profile, sets);
    json_golden("cnc_record_tool_table.json", &text);
    assert!(text.contains("\"format_version\": 21"));
    let read = read_record(&format!("{ID}.json"), &text, no_sets).unwrap();
    assert_eq!(read, profile);
    assert_eq!(write_record(&read, sets), text);
}

/// Criterion 5 at the core: a take of a travel writes the work area and the travel taken, nothing
/// else of the values.
#[test]
fn a_take_of_a_travel_changes_only_the_work_area_and_the_travel_taken() {
    let mut v = mill(400.0, 400.0);
    let mut taken = None;
    let mut expected = v.clone();
    take_from_machine(&mut v, &mut taken, &travel(300.0, 400.0));
    expected.work_area = size(300.0, 400.0);
    assert_eq!(v, expected);
    assert_eq!(taken, Some(size(300.0, 400.0)));
}
