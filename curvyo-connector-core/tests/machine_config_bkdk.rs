//! The connector's machine config (`specs/bkdk-canonical-machine-interface` S1b-C2, S1b-C4,
//! S1b-C6, `adrs.md` C16 and C18): raw JSON read with the path of a refusal, the rules that need
//! the machine, the bytes of the stored file and what a newer file does to a canonical job.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{fixture, sha256_hex};
use curvyo_connector_core::canonical::{CanonicalFacts, Family};
use curvyo_connector_core::machine_config::{Known, check, file_text, load, read};
use curvyo_connector_core::{
    Dialect, Event, JobKind, JobMode, Machine, Message, Options, Peer, RejectReason, Role,
    TravelBox,
};
use serde_json::{Value, json};

/// The full config of the formats crate's golden (`config_v1.json`), as JSON.
fn full() -> Value {
    let text = include_str!("../../machine-formats-core/tests/fixtures/config/config_v1.json");
    serde_json::from_str(text).unwrap()
}

fn refusal(value: &Value) -> String {
    read(value).unwrap_err().0
}

/// A GRBL machine with the travel of `$130` 400, `$131` 300 and a Z of 60: `[-400, 0]`, `[-300, 0]`, `[-60, 0]`.
fn travel() -> TravelBox {
    TravelBox::new([400.0, 300.0], [false, false]).with_z(60.0)
}

fn keys() -> Vec<String> {
    ["mill-grbl", "mill-grblhal", "laser-grbl", "laser-grblhal"]
        .map(String::from)
        .to_vec()
}

fn known<'a>(travel: Option<&'a TravelBox>, keys: Option<&'a [String]>) -> Known<'a> {
    Known {
        travel,
        dialect_keys: keys,
        controller: "GRBL",
    }
}

fn checked(value: &Value, travel: Option<&TravelBox>) -> Result<(), String> {
    let config = read(value).map_err(|e| e.0)?;
    check(&config, &known(travel, None)).map_err(|e| e.0)
}

#[test]
fn s1b_c06_a_newer_format_is_refused_with_the_numbers_and_before_any_field() {
    let mut value = full();
    value["format"] = json!(3);
    value["spindle"]["surprise"] = json!(1);
    assert_eq!(
        refusal(&value),
        "format: 3 was written by a newer version (this one reads 1 to 2)"
    );
    value["format"] = json!(0);
    assert!(refusal(&value).starts_with("format: 0 is no format"));
}

#[test]
fn s1b_c06_an_unknown_field_is_refused_with_its_path_and_never_dropped() {
    let mut value = full();
    value["spindle"]["changer"]["drawbar_wrd"] = json!("M8");
    assert_eq!(refusal(&value), "unknown field spindle.changer.drawbar_wrd");
    let mut top = full();
    top["extra"] = json!(true);
    assert_eq!(refusal(&top), "unknown field extra");
}

#[test]
fn s1b_c04_a_number_out_of_its_range_names_the_field_and_the_range() {
    let mut value = full();
    value["spindle"]["change"]["spin_down_s"] = json!(100_000.0);
    let text = refusal(&value);
    assert!(text.starts_with("spindle.change.spin_down_s: "), "{text}");
    assert!(text.contains("100000"), "{text}");
}

#[test]
fn s1b_c04_a_line_break_in_a_program_line_is_refused_with_its_path() {
    let mut value = full();
    value["spindle"]["header"] = json!(["G21", "G0 X1\nG1 X2"]);
    let text = refusal(&value);
    assert!(text.starts_with("spindle.header[1]"), "{text}");
}

#[test]
fn s1b_c04_a_config_that_is_no_object_is_refused() {
    assert!(refusal(&json!([1])).starts_with("config: "));
}

#[test]
fn s1b_c04_a_doubtful_line_is_stored_as_typed() {
    let mut value = full();
    value["spindle"]["header"] = json!(["G21 {no_such_name}", "G20 G91 G18", "é"]);
    value["spindle"]["footer"] = json!(["x".repeat(300)]);
    assert_eq!(checked(&value, Some(&travel())), Ok(()));
}

#[test]
fn s1b_c04_a_position_outside_the_travel_is_refused_with_axis_and_range() {
    let mut value = full();
    value["spindle"]["change"]["change_at_mm"] = json!([900.0, -30.0]);
    assert_eq!(
        checked(&value, Some(&travel())),
        Err("spindle.change.change_at_mm.x: 900 is outside the travel (X -400 to 0)".to_owned())
    );
    value["spindle"]["change"]["change_at_mm"] = json!([-20.0, 5.0]);
    assert_eq!(
        checked(&value, Some(&travel())),
        Err("spindle.change.change_at_mm.y: 5 is outside the travel (Y -300 to 0)".to_owned())
    );
}

#[test]
fn s1b_c04_a_plate_a_sensor_and_a_pocket_outside_the_travel_are_refused() {
    let mut value = full();
    value["spindle"]["change"]["measure"] =
        json!({"plate": {"at_mm": [-20.0, -500.0], "thickness_mm": 10.0}});
    let text = checked(&value, Some(&travel())).unwrap_err();
    assert!(
        text.starts_with("spindle.change.measure.plate.at_mm.y: -500 is outside"),
        "{text}"
    );
    let mut value = full();
    value["spindle"]["changer"]["sensor"]["at_mm"] = json!([-30.0, 1.0]);
    let text = checked(&value, Some(&travel())).unwrap_err();
    assert!(
        text.starts_with("spindle.changer.sensor.at_mm.y: 1 is outside"),
        "{text}"
    );
    let mut value = full();
    value["spindle"]["changer"]["pockets"][1]["at_mm"] = json!([-401.0, -20.0]);
    let text = checked(&value, Some(&travel())).unwrap_err();
    assert!(
        text.starts_with("spindle.changer.pockets.1.at_mm.x: -401 is outside"),
        "{text}"
    );
}

#[test]
fn s1b_c04_a_position_on_the_edge_is_inside() {
    let mut value = full();
    value["spindle"]["change"]["change_at_mm"] = json!([-400.0, 0.0]);
    assert_eq!(checked(&value, Some(&travel())), Ok(()));
}

#[test]
fn s1b_c04_the_safe_z_is_checked_against_the_z_travel_above_and_below() {
    let mut value = full();
    value["spindle"]["change"]["safe_z_mm"] = json!(5.0);
    assert_eq!(
        checked(&value, Some(&travel())),
        Err("spindle.change.safe_z_mm: 5 is above the Z travel (Z -60 to 0)".to_owned())
    );
    value["spindle"]["change"]["safe_z_mm"] = json!(-70.0);
    assert_eq!(
        checked(&value, Some(&travel())),
        Err("spindle.change.safe_z_mm: -70 is below the Z travel (Z -60 to 0)".to_owned())
    );
    let mut changer = full();
    changer["spindle"]["changer"]["safe_z_mm"] = json!(1.0);
    let text = checked(&changer, Some(&travel())).unwrap_err();
    assert!(
        text.starts_with("spindle.changer.safe_z_mm: 1 is above the Z travel"),
        "{text}"
    );
}

#[test]
fn s1b_c04_where_the_connector_knows_no_travel_no_position_is_checked() {
    let mut value = full();
    value["spindle"]["change"]["change_at_mm"] = json!([900.0, 900.0]);
    value["spindle"]["change"]["safe_z_mm"] = json!(500.0);
    assert_eq!(checked(&value, None), Ok(()));
    // A travel without a Z knows no Z limit.
    let flat = TravelBox::new([400.0, 300.0], [false, false]);
    value["spindle"]["change"]["change_at_mm"] = json!([-20.0, -30.0]);
    assert_eq!(checked(&value, Some(&flat)), Ok(()));
}

#[test]
fn s1b_c04_a_pocket_within_1_mm_of_another_is_refused_wherever_the_travel_is_unknown() {
    let mut value = full();
    value["spindle"]["changer"]["pockets"][1]["at_mm"] = json!([-100.5, -20.0]);
    assert_eq!(
        checked(&value, None),
        Err("spindle.changer.pockets.1: within 1 mm of pocket 0".to_owned())
    );
    // 1 mm apart is not within 1 mm.
    value["spindle"]["changer"]["pockets"][1]["at_mm"] = json!([-101.0, -20.0]);
    assert_eq!(checked(&value, None), Ok(()));
}

#[test]
fn s1b_c04_a_dialect_key_the_controller_does_not_take_is_refused() {
    let mut value = full();
    value["spindle"]["dialect"] = json!("mill-linuxcnc");
    let config = read(&value).unwrap();
    let keys = keys();
    assert_eq!(
        check(&config, &known(None, Some(&keys))).unwrap_err().0,
        "spindle.dialect: mill-linuxcnc is not for a GRBL controller"
    );
    let mut laser = full();
    laser["laser"]["dialect"] = json!("laser-grbl");
    let some_keys = vec!["mill-grblhal".to_owned()];
    let config = read(&laser).unwrap();
    assert!(
        check(&config, &known(None, Some(&some_keys)))
            .unwrap_err()
            .0
            .starts_with("laser.dialect: laser-grbl is not for a GRBL controller")
    );
    // A connector that names no keys checks none.
    assert_eq!(check(&config, &known(None, None)), Ok(()));
}

#[test]
fn s1b_c02_the_file_is_the_pretty_json_and_a_newline_and_the_base_is_its_sha256() {
    let config = read(&full()).unwrap();
    let (text, held) = file_text(&config).unwrap();
    let golden = include_str!("../../machine-formats-core/tests/fixtures/config/config_v1.json");
    assert_eq!(text, golden);
    assert!(text.ends_with("}\n"));
    assert_eq!(held.base, sha256_hex(&text));
    assert_eq!(held.value, full());
    assert_eq!(held.newer, None);
    // What was written reads back as the same file and the same base after a restart.
    let again = load(text.as_bytes()).unwrap();
    assert_eq!(
        (again.base, again.value, again.newer),
        (held.base, held.value, None)
    );
}

#[test]
fn s1b_c06_a_file_of_a_newer_format_is_held_as_it_is_and_its_base_is_of_its_bytes() {
    let bytes = "{\"format\":3,\"outputs\":[1]}";
    let held = load(bytes.as_bytes()).unwrap();
    assert_eq!(held.newer, Some(3));
    assert_eq!(held.base, sha256_hex(bytes));
    assert_eq!(held.value, json!({"format": 3, "outputs": [1]}));
}

#[test]
fn s1b_c02_a_file_that_cannot_be_read_is_reported_with_its_cause() {
    assert!(load(b"{not json").is_err());
    assert!(load(b"[1]").is_err());
    assert!(
        load(b"{\"format\":0}")
            .unwrap_err()
            .to_string()
            .contains("format: 0")
    );
    // a field this release does not know may be a newer connector's: held as it is, never moved
    // aside (architect should 10)
    let held = load(b"{\"format\":1,\"spindle\":{\"dialect\":\"mill-grbl\",\"typo\":1}}").unwrap();
    assert!(held.unreadable);
    assert_eq!(held.newer, None);
}

fn machine() -> Machine {
    let mut m = Machine::new(Options::default()).speaking(Dialect::Gcode, Some(JobMode::Spindle));
    m.handle(Event::ControllerConnected);
    m.handle(Event::ControllerFacts(CanonicalFacts {
        family: Family::Grbl,
        s_max: Some(1000),
    }));
    m
}

fn upload(m: &mut Machine, dialect: Dialect, text: &str) -> Vec<Message> {
    let owner = Peer::new("Laptop", Role::Owner);
    let announce = Message::SubmitJob {
        job_id: common::job_id(),
        name: "job".to_owned(),
        kind: JobKind::Job,
        dialect,
        mode: (dialect == Dialect::Gcode).then_some(JobMode::Spindle),
        bytes: text.len() as u64,
        sha256: sha256_hex(text),
        step_um: None,
        tools: Vec::new(),
    };
    let mut out = m.handle(Event::Message(announce, owner.clone())).messages;
    out.extend(
        m.handle(Event::Message(common::chunk(0, text), owner))
            .messages,
    );
    out
}

#[test]
fn s1b_c06_while_the_stored_config_is_newer_a_canonical_job_is_refused_and_dialect_text_is_taken() {
    let ngc = fixture("canonical/hello_mill.ngc");
    let mut m = machine();
    assert!(
        upload(&mut m, Dialect::Rs274ngc, &ngc)
            .iter()
            .any(|x| matches!(x, Message::JobAccepted { .. }))
    );
    let mut m = machine();
    m.set_config_newer(true);
    let told = upload(&mut m, Dialect::Rs274ngc, &ngc);
    let detail = told.iter().find_map(|x| match x {
        Message::JobRejected { reason, detail, .. } => Some((*reason, detail.clone().unwrap())),
        _ => None,
    });
    let (reason, detail) = detail.expect("a refusal");
    assert_eq!(reason, RejectReason::NotCanonical);
    assert_eq!(detail.text, "This machine's config needs a newer connector");
    // The same machine takes dialect text.
    let told = upload(&mut m, Dialect::Gcode, "G21\nG0 X1 Y1\n");
    assert!(
        told.iter()
            .any(|x| matches!(x, Message::JobAccepted { .. })),
        "{told:?}"
    );
    // The machine is told when the file is readable again.
    let mut m = machine();
    m.set_config_newer(true);
    m.set_config_newer(false);
    assert!(
        upload(&mut m, Dialect::Rs274ngc, &ngc)
            .iter()
            .any(|x| matches!(x, Message::JobAccepted { .. }))
    );
}

/// S2-C2: a format-2 config reads, and a rule of the output list is refused with its dotted path
/// and nothing else in front of it.
#[test]
fn s2_c02_a_format_2_config_reads_and_a_broken_list_rule_names_its_path() {
    let text = include_str!("../../machine-formats-core/tests/fixtures/config/config_v2.json");
    let mut value: Value = serde_json::from_str(text).unwrap();
    assert_eq!(read(&value).unwrap().outputs.len(), 4);
    value["outputs"][2]["output"] = json!(1);
    assert_eq!(refusal(&value), "outputs[2].output: 1 is also outputs[0]");
    value["outputs"][2]["output"] = json!(3);
    value["laser"]["air"]["output"]["output"] = json!(9);
    assert_eq!(refusal(&value), "laser.air.output: 9 is no output");
    value["format"] = json!(3);
    assert!(refusal(&value).starts_with("format: 3 was written by a newer version"));
}
