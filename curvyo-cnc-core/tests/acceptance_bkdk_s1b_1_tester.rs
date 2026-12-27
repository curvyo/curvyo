//! Acceptance tests of slice 1b step 1 in the CNC core (specs/bkdk-canonical-machine-interface, S1b-C1;
//! ADR x7wr decision 7): the `spindle` section of the machine config and its lossless pair to and from the
//! CNC profile values. Written from the specification before the implementation was read.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_cnc_core::{
    CncValues, GENERIC_GRBL_ROUTER, OutputFormat, config_from_profile, profile_with_config,
    read_setup,
};
use curvyo_library_core::ProgramLines;
use machine_formats_core::gcode::MachineConfig;
use serde_json::json;

fn base() -> CncValues {
    GENERIC_GRBL_ROUTER.profile().values
}

/// The config of `values`, as the connector would store it: written as JSON and read back.
fn through_json(values: &CncValues) -> MachineConfig {
    let config = config_from_profile(values);
    let text = serde_json::to_string(&config).expect("a config serialises");
    serde_json::from_str(&text).expect("the written config reads back")
}

/// The pair both ways, through the JSON the connector stores, onto the same profile.
fn round_trip(values: &CncValues) -> CncValues {
    profile_with_config(values, &through_json(values))
}

fn setup(scenario: &str, extra: serde_json::Value) -> curvyo_cnc_core::ChangeSetup {
    let mut value = json!({
        "scenario": scenario,
        "safe_z_mm": 5.0,
        "spin_down_s": 3.0,
        "probe_feed_mm_min": 50.0,
        "max_probe_travel_mm": 40.0,
    });
    if let serde_json::Value::Object(map) = extra {
        for (k, v) in map {
            value[k] = v;
        }
    }
    read_setup(&value).expect("a setup of this scenario reads")
}

// S1b-C1: the spindle pair is lossless over the defaults of a CNC profile.
#[test]
fn s1b_c1_the_spindle_pair_is_lossless_for_a_default_profile() {
    let values = base();
    assert_eq!(round_trip(&values), values);
}

// S1b-C1: lossless for every output format the CNC profile holds (what Export job file writes).
#[test]
fn s1b_c1_the_spindle_pair_is_lossless_for_every_output_format() {
    assert_eq!(
        OutputFormat::ALL.len(),
        12,
        "the closed list of twelve dialects"
    );
    for format in OutputFormat::ALL {
        let mut values = base();
        values.output_format = format;
        assert_eq!(round_trip(&values), values, "format {format:?} round-trips");
    }
}

// S1b-C1: header and footer lines are kept as typed, including odd text (never refused, S1b-C4).
#[test]
fn s1b_c1_program_lines_round_trip_exactly_as_typed() {
    let mut values = base();
    values.program = ProgramLines {
        header: vec![
            "G21".to_owned(),
            "(maker's header)".to_owned(),
            "G20 G91 G18 G19 G93".to_owned(),
            "{s_max} {tool} {rpm} {unknown}".to_owned(),
            "Grüße ~ \u{7f}".to_owned(),
        ],
        footer: vec!["M30".to_owned(), String::new()],
    };
    assert_eq!(round_trip(&values), values);
}

// S1b-C1 with ADR x7wr decision 7: an empty header and footer are the same as none.
#[test]
fn edge_empty_program_lines_round_trip_as_empty() {
    let mut values = base();
    values.program = ProgramLines {
        header: Vec::new(),
        footer: Vec::new(),
    };
    assert_eq!(round_trip(&values).program, values.program);
}

// S1b-C1: scenarios A to D (manual, plate, sensor, plate on stock) with their probe fields round-trip.
#[test]
fn s1b_c1_scenarios_a_to_d_round_trip_with_their_fields() {
    let scenarios = [
        setup("manual", json!({})),
        setup(
            "plate",
            json!({
                "change_at_mm": [-20.0, -30.0],
                "at_mm": [-30.0, -40.0],
                "plate_thickness_mm": 12.5,
                "route_mm": [[-20.0, -60.0]],
            }),
        ),
        setup(
            "sensor",
            json!({
                "change_at_mm": [-20.0, -30.0],
                "at_mm": [-30.0, -40.0],
                "sensor_top_z_mm": -45.0,
            }),
        ),
        setup(
            "plate_on_stock",
            json!({
                "change_at_mm": [-20.0, -30.0],
                "at_mm": [-30.0, -40.0],
                "plate_thickness_mm": 12.5,
            }),
        ),
    ];
    for (i, change) in scenarios.into_iter().enumerate() {
        let mut values = base();
        values.change_setup = Some(change);
        assert_eq!(
            round_trip(&values),
            values,
            "scenario index {i} round-trips"
        );
    }
}

// S1b-C1: the changer (pockets with tools, drawbar word and dwell) round-trips.
#[test]
fn s1b_c1_the_changer_round_trips_with_its_pockets_and_drawbar() {
    let text = include_str!("fixtures/cnc_record_format19_changer.json");
    let record: serde_json::Value = serde_json::from_str(text).unwrap();
    assert!(
        record.get("changer").is_some(),
        "the fixture holds a changer"
    );
    let mut values = base();
    values.change_setup = None;
    let changer = curvyo_cnc_core::read_changer(&record["changer"]);
    if let Some(changer) = changer {
        values.changer = Some(Box::new(changer));
    }
    assert!(values.changer.is_some(), "the changer of the record reads");
    assert_eq!(round_trip(&values), values);
}

// S1b-C1: the pair fills the spindle section onto any base: the copy of a profile with no
// description and no program lines takes both from the config.
#[test]
fn s1b_c1_the_config_fills_description_and_program_lines_onto_a_plain_base() {
    let mut values = base();
    values.program = ProgramLines {
        header: vec!["G21".to_owned()],
        footer: vec!["M30".to_owned()],
    };
    values.change_setup = Some(setup("manual", json!({})));
    let plain = base();
    let filled = profile_with_config(&plain, &through_json(&values));
    assert_eq!(filled.program, values.program);
    assert_eq!(filled.change_setup, values.change_setup);
}

// Edge: a config that holds only a laser section does not overwrite the CNC profile's values.
#[test]
fn edge_a_laser_only_config_leaves_the_cnc_values_unchanged() {
    let laser_only: MachineConfig = serde_json::from_str(include_str!(
        "../../curvyo-connector-core/tests/fixtures/machine_config/config_v1_laser_marker.json"
    ))
    .expect("the laser golden reads");
    let mut values = base();
    values.program = ProgramLines {
        header: vec!["G21".to_owned()],
        footer: vec!["M30".to_owned()],
    };
    let before = values.clone();
    assert_eq!(profile_with_config(&values, &laser_only), before);
}

// Edge: the pair is idempotent: a second round trip changes nothing.
#[test]
fn edge_the_pair_is_idempotent() {
    let mut values = base();
    values.change_setup = Some(setup("manual", json!({})));
    let once = round_trip(&values);
    assert_eq!(round_trip(&once), once);
}
