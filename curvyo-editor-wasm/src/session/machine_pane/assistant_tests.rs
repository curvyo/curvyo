//! `specs/3q0n` slice 1b at the session: the answers in the record, the proposals as changed
//! rows, the write request of the summary and the member's view (S1b-C5, C6, C10 to C15).
#![allow(clippy::unwrap_used)]

use serde_json::Value;

use super::super::Session;

const ORTUR: &str = include_str!("../../../../tests/fixtures/machine_settings_grbl.txt");
const OWNER: &str = r#"{"owner":true,"state":"Idle"}"#;
const MEMBER: &str = r#"{"owner":false,"state":"Idle"}"#;

fn answer(text: &str) -> String {
    let table = curvyo_connector_core::read_text(text).table;
    let settings = curvyo_connector_core::ControllerSettings::from_table(&table);
    serde_json::json!({ "settings": settings, "table": table }).to_string()
}

fn mill() -> (Session, String) {
    let mut s = Session::new(98_303);
    let id = s
        .duplicate_machine("generic-grbl-router", [4; 16], 1)
        .unwrap();
    (s, id)
}

fn laser() -> (Session, String) {
    let mut s = Session::new(98_304);
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    let id = s.duplicate_machine("generic-laser", [3; 16], 1).unwrap();
    (s, id)
}

fn setup(s: &Session, id: &str) -> Value {
    serde_json::from_str(&s.machine_setup_view_json(id, OWNER)).unwrap()
}

fn rows(v: &Value) -> Vec<(String, String, String)> {
    v["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["key"].as_str().unwrap().to_owned(),
                r["value"].as_str().unwrap().to_owned(),
                r["mark"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// The Ortur's table with motion values a light mill can have (all within its caps).
fn gentle() -> String {
    ORTUR
        .replace("$110=20040.000", "$110=1500.000")
        .replace("$111=20040.000", "$111=1500.000")
        .replace("$120=2000.000", "$120=60.000")
        .replace("$121=1800.000", "$121=60.000")
        .replace("$122=200.000", "$122=30.000")
}

/// "Light mill, belt X and Y, ball screw Z, gantry", limit switches not asked.
const DEMO: &str = r#"{"kind":"mill_light","rigidity":"light","drive_x":"belt","drive_y":"belt","drive_z":"ball_screw","kinematics":"gantry"}"#;

/// S1b-C15 on the simulator's settings model (the virtual GRBL's `defaults.h` table: 500 mm/min,
/// 10 mm/s2, `$11` 0.010): the demo's rows are those that differ from it, the written rows go into
/// the virtual GRBL and a new `$$` returns them. The bytes of the write are slice 1's recording test.
#[test]
fn s1b_c15_the_demo_on_the_simulator_proposes_writes_and_reads_back_the_start_values() {
    use curvyo_connector_core::virtual_grbl::GrblSettings;
    let (mut s, id) = mill();
    let mut grbl = GrblSettings::default();
    assert!(s.machine_settings_take_read(&id, &answer(&grbl.listing().join("\n")), 1));
    assert!(s.machine_setup_answer(&id, DEMO, 2));
    let got = rows(&setup(&s, &id));
    let want = [
        ("$112", "250.000", "plain"),
        ("$120", "20.000", "raise"),
        ("$121", "20.000", "raise"),
        ("$11", "0.005", "plain"),
    ];
    // $110, $111 and $122 already are the start values; $120 and $121 are raised, and marked.
    assert_eq!(got.len(), want.len(), "{got:?}");
    for (g, w) in got.iter().zip(want) {
        assert_eq!((g.0.as_str(), g.1.as_str(), g.2.as_str()), w);
    }
    let request: Value = serde_json::from_str(&s.machine_setup_write_request(&id)).unwrap();
    for r in request["rows"].as_array().unwrap() {
        let n: u16 = r["key"]
            .as_str()
            .unwrap()
            .trim_start_matches('$')
            .parse()
            .unwrap();
        assert_eq!(
            r["base"].as_str().map(str::to_owned),
            Some(format!("{:.3}", grbl.get(n)))
        );
        grbl.set(n, r["value"].as_str().unwrap()).unwrap();
    }
    assert_eq!(request["rows"].as_array().unwrap().len(), 4);
    assert!(s.machine_settings_take_read(&id, &answer(&grbl.listing().join("\n")), 3));
    assert_eq!(grbl.get(112), 250.0);
    assert_eq!(rows(&setup(&s, &id)), []);
    assert_eq!(s.machine_setup_write_request(&id), "{}");
}

#[test]
fn s1b_c10_the_summary_lists_old_and_new_and_write_sends_only_its_rows() {
    let (mut s, id) = mill();
    s.machine_settings_take_read(&id, &answer(&gentle()), 1);
    s.machine_setup_answer(&id, DEMO, 2);
    s.machine_settings_edit(&id, "$300", "5"); // a hand edit outside the summary
    let v = setup(&s, &id);
    let z = v["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "$112")
        .unwrap();
    assert_eq!(
        (
            z["read"].as_str(),
            z["value"].as_str(),
            z["changed"].as_bool()
        ),
        (Some("600.000"), Some("250.000"), Some(true))
    );
    let request: Value = serde_json::from_str(&s.machine_setup_write_request(&id)).unwrap();
    assert!(
        request["rows"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["key"] != "$300")
    );
    // The same rows are the Settings tab's changed rows.
    let settings: Value = serde_json::from_str(&s.machine_settings_view_json(&id, OWNER)).unwrap();
    assert!(settings["footer"]["changed"].as_u64().unwrap() >= 7);
    assert!(v["write"]["enabled"].as_bool().unwrap());
    assert_eq!(v["write_count"], request["rows"].as_array().unwrap().len());
}

#[test]
fn s1b_c05_a_value_the_maker_typed_above_the_cap_stays_as_your_value() {
    let (mut s, id) = mill();
    s.machine_settings_take_read(&id, &answer(&gentle()), 1);
    s.machine_settings_edit(&id, "$111", "9000");
    s.machine_setup_answer(&id, DEMO, 2);
    let v = setup(&s, &id);
    let y = v["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "$111")
        .unwrap();
    assert_eq!(
        (
            y["mark"].as_str(),
            y["value"].as_str(),
            y["editable"].as_bool()
        ),
        (Some("your_value"), Some("9000"), Some(false))
    );
    let request = s.machine_setup_write_request(&id);
    assert!(!request.contains("$111"), "{request}");
}

#[test]
fn s1b_c06_a_proposal_higher_than_the_controllers_value_is_a_marked_changed_row() {
    let (mut s, id) = mill();
    let low = gentle().replace("$112=600.000", "$112=100.000");
    s.machine_settings_take_read(&id, &answer(&low), 1);
    s.machine_setup_answer(&id, DEMO, 2);
    let v = setup(&s, &id);
    let z = v["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "$112")
        .unwrap();
    assert_eq!(
        (z["mark"].as_str(), z["changed"].as_bool()),
        (Some("raise"), Some(true))
    );
}

#[test]
fn s1b_c10_a_row_the_maker_edited_keeps_the_makers_value_when_an_answer_changes() {
    let (mut s, id) = mill();
    s.machine_settings_take_read(&id, &answer(&gentle()), 1);
    s.machine_setup_answer(&id, DEMO, 2);
    s.machine_settings_edit(&id, "$120", "33");
    s.machine_setup_answer(
        &id,
        r#"{"rigidity":"rigid","drive_x":"ball_screw","drive_y":"ball_screw"}"#,
        3,
    );
    let got = rows(&setup(&s, &id));
    let find = |k: &str| got.iter().find(|r| r.0 == k).unwrap().1.clone();
    assert_eq!(find("$120"), "33", "typed by hand");
    assert_eq!(
        find("$121"),
        "50.000",
        "the assistant's row followed the answers"
    );
}

#[test]
fn s1b_c03_skipped_answers_change_nothing_and_unknown_ones_give_the_lowest_class() {
    let (mut s, id) = laser();
    s.machine_settings_take_read(&id, &answer(&gentle()), 1);
    assert_eq!(rows(&setup(&s, &id)), []);
    assert_eq!(s.machine_settings_changed(&id), 0);
    s.machine_setup_answer(
        &id,
        r#"{"kind":"unknown","drive_x":"unknown","drive_y":"unknown","kinematics":"unknown"}"#,
        2,
    );
    let got = rows(&setup(&s, &id));
    assert_eq!(
        got.iter().find(|r| r.0 == "$120").unwrap().1,
        "100.000",
        "the moving bed class"
    );
}

#[test]
fn s1b_c07_homing_feeds_come_only_after_yes_and_never_the_switches() {
    let (mut s, id) = laser();
    s.machine_settings_take_read(&id, &answer(&gentle()), 1);
    s.machine_setup_answer(&id, r#"{"limit_switches":"no","drive_x":"belt"}"#, 2);
    let keys: Vec<String> = rows(&setup(&s, &id)).into_iter().map(|r| r.0).collect();
    assert!(
        keys.iter()
            .all(|k| !["$24", "$25", "$27"].contains(&k.as_str()))
    );
    s.machine_setup_answer(&id, r#"{"limit_switches":"yes"}"#, 3);
    let keys: Vec<String> = rows(&setup(&s, &id)).into_iter().map(|r| r.0).collect();
    assert!(keys.contains(&"$24".to_owned()) && keys.contains(&"$25".to_owned()));
    for forbidden in ["$21", "$22", "$100", "$101", "$130", "$3", "$32"] {
        assert!(!keys.contains(&forbidden.to_owned()), "{forbidden}");
    }
}

#[test]
fn s1b_c13_the_answers_are_in_the_record_and_survive_a_reload() {
    let (mut s, id) = mill();
    assert!(
        !s.machine_setup_answer(&id, r#"{"drive_x":"magic"}"#, 2),
        "a bad word changes nothing"
    );
    assert_eq!(setup(&s, &id)["has_answers"], false);
    s.machine_setup_answer(&id, DEMO, 2);
    assert_eq!(setup(&s, &id)["has_answers"], true);
    let text = s.machine_record_text(&id).unwrap();
    assert!(text.contains("\"shape\"") && text.contains("\"drive_z\": \"ball_screw\""));
    // Record only: the page copy has no `shape`, and the copy still equals the record (no project content).
    let record = s.manufacturing.cnc.find(&id).unwrap();
    let copy = curvyo_cnc_core::CncCopy::of(record);
    assert!(
        !serde_json::to_string(&curvyo_cnc_core::write_copy(&copy))
            .unwrap()
            .contains("shape")
    );
    assert!(!curvyo_cnc_core::differs(&copy, record));
    let read = curvyo_cnc_core::read_record(
        &curvyo_library_core::record_file_name(&id),
        &text,
        curvyo_laser_core::read_fixture_sets,
    )
    .unwrap();
    assert_eq!(read.shape, s.manufacturing.cnc.find(&id).unwrap().shape);
    let (mut s, id) = laser();
    s.machine_setup_answer(&id, r#"{"kind":"diode","kinematics":"corexy"}"#, 2);
    let text = s.machine_record_text(&id).unwrap();
    assert!(text.contains("\"format_version\": 12") && text.contains("\"kinematics\": \"corexy\""));
    let v = setup(&s, &id);
    assert!(
        v["notes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n.as_str().unwrap().contains("CoreXY"))
    );
}

#[test]
fn s1b_c14_a_member_has_no_set_up_tab() {
    let (s, id) = mill();
    let v: Value = serde_json::from_str(&s.machine_setup_view_json(&id, MEMBER)).unwrap();
    assert_eq!(v, serde_json::json!({"available": false}));
}

#[test]
fn s1b_c01_typed_travel_and_spindle_are_asked_only_before_a_read() {
    let (mut s, id) = mill();
    let v = setup(&s, &id);
    let keys: Vec<&str> = v["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["$130", "$131", "$132", "$30", "$31"]);
    assert_eq!(s.machine_settings_edit(&id, "$130", "300"), "{}");
    assert_eq!(setup(&s, &id)["fields"][0]["value"], "300");
    s.machine_settings_take_read(&id, &answer(&gentle()), 1);
    assert_eq!(setup(&s, &id)["fields"], serde_json::json!([]));
    let (s, id) = laser();
    assert_eq!(setup(&s, &id)["fields"].as_array().unwrap().len(), 2);
}

#[test]
fn s1b_c12_the_assistant_makes_no_request_of_its_own() {
    let (mut s, id) = mill();
    s.machine_settings_take_read(&id, &answer(&gentle()), 1);
    // Answering only changes the session's rows: nothing is busy, and the one way out is the
    // write request the panel sends on Write (the recording of slice 1 shows zero bytes before it).
    s.machine_setup_answer(&id, DEMO, 2);
    let settings: Value = serde_json::from_str(&s.machine_settings_view_json(&id, OWNER)).unwrap();
    assert_eq!(settings["bar"]["read"]["busy"], false);
    assert_eq!(settings["bar"]["write"]["busy"], false);
    assert_eq!(setup(&s, &id)["write"]["busy"], false);
}
