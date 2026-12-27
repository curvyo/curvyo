//! `specs/3q0n` slice 7 Set up steps at the session (S7-C4, S7-C24, S7-C25): the answers are
//! checked per field against the controller's read travel, "I don't know" takes only the safe
//! guesses, the description is written once and the open page follows.
#![allow(clippy::unwrap_used)]

use serde_json::{Value, json};

use super::super::Session;

const ORTUR: &str = include_str!("../../../../tests/fixtures/machine_settings_grbl.txt");
const OWNER: &str = r#"{"owner":true,"state":"Idle"}"#;
const MEMBER: &str = r#"{"owner":false,"state":"Idle"}"#;

fn mill() -> (Session, String) {
    let mut s = Session::new(98_307);
    let id = s
        .duplicate_machine("generic-grbl-router", [5; 16], 1)
        .unwrap();
    (s, id)
}

fn read(s: &mut Session, id: &str) {
    let table = curvyo_connector_core::read_text(ORTUR).table;
    let settings = curvyo_connector_core::ControllerSettings::from_table(&table);
    let answer = json!({ "settings": settings, "table": table }).to_string();
    assert!(s.machine_settings_take_read(id, &answer, 1));
}

fn resolve(s: &Session, id: &str, draft: &Value) -> Value {
    serde_json::from_str(&s.machine_change_resolve_json(id, &draft.to_string())).unwrap()
}

fn sensor() -> Value {
    json!({"scenario": "sensor", "safe_z": -5.0, "at": [-288.0, -15.0], "top": -45.0})
}

#[test]
fn s7_c04_a_position_is_checked_against_the_read_travel_with_the_number() {
    let (mut s, id) = mill();
    // The profile's own box is 300 x 300: -350 is outside it ...
    let draft =
        json!({"scenario": "plate", "safe_z": -5.0, "at": [-350.0, -10.0], "thickness": 10.0});
    let out = resolve(&s, &id, &draft);
    assert_eq!(out["error"]["field"], "at");
    assert_eq!(
        out["error"]["message"],
        "X -350.000 is outside the travel (-300 to 0 mm)."
    );
    // ... and inside the controller's read `$130` of 410.
    read(&mut s, &id);
    assert!(resolve(&s, &id, &draft)["error"].is_null());
    let far =
        json!({"scenario": "plate", "safe_z": -5.0, "at": [-420.0, -10.0], "thickness": 10.0});
    assert_eq!(
        resolve(&s, &id, &far)["error"]["message"],
        "X -420.000 is outside the travel (-410 to 0 mm)."
    );
    let high = json!({"safe_z": 3.0});
    assert_eq!(
        resolve(&s, &id, &high)["error"]["message"],
        "Safe Z 3.000 is above the machine's Z travel (-60 to 0 mm)."
    );
}

#[test]
fn s7_c24_i_dont_know_guesses_only_the_scenario_the_feed_and_the_distance() {
    let (mut s, id) = mill();
    let out = resolve(&s, &id, &json!({"safe_z": -5.0}));
    let d = &out["draft"];
    assert_eq!(d["scenario"], "manual");
    assert_eq!(d["feed"], 50.0);
    // The writer's own bound: safe Z minus (Z minimum plus the thickness).
    assert_eq!(d["max"], 55.0);
    // Never guessed: the safe Z, a position, the thickness.
    let bare = resolve(&s, &id, &json!({"scenario": "plate"}));
    assert!(bare["draft"]["safe_z"].is_null());
    assert!(bare["draft"]["at"].is_null());
    assert!(bare["draft"]["thickness"].is_null());
    assert_eq!(
        s.machine_change_store(&id, &json!({"scenario": "plate"}).to_string(), 2),
        "Not everything answered."
    );
}

#[test]
fn s7_c24_the_description_is_written_once_and_the_open_page_follows() {
    let (mut s, id) = mill();
    s.add_cnc_page(Some(&id)).unwrap();
    assert!(s.active_cnc().unwrap().copy.values.change_setup.is_none());
    assert_eq!(s.machine_change_store(&id, &sensor().to_string(), 2), "");
    let stored = s.cnc_profile(&id).unwrap().values.change_setup.unwrap();
    assert_eq!(stored.safe_z.get(), -5.0);
    assert_eq!(stored.probe_feed.get(), 50.0);
    assert!(stored.change_at.is_none());
    assert_eq!(
        s.active_cnc().unwrap().copy.values.change_setup,
        Some(stored)
    );
    let view: Value = serde_json::from_str(&s.machine_change_view_json(&id)).unwrap();
    assert_eq!(view["stored"]["scenario"], "sensor");
    assert_eq!(view["stored"]["top"], -45.0);
    // A refusal stores nothing.
    let bad = json!({"scenario": "manual", "safe_z": 7.0});
    assert_eq!(
        s.machine_change_store(&id, &bad.to_string(), 3),
        "Safe Z 7.000 is above the machine's Z travel (-60 to 0 mm)."
    );
    assert_eq!(
        s.cnc_profile(&id)
            .unwrap()
            .values
            .change_setup
            .unwrap()
            .safe_z
            .get(),
        -5.0
    );
}

#[test]
fn s7_c25_a_member_has_no_set_up_tab_and_so_no_steps() {
    let (s, id) = mill();
    let view: Value = serde_json::from_str(&s.machine_setup_view_json(&id, MEMBER)).unwrap();
    assert_eq!(view["available"], false);
    let owner: Value = serde_json::from_str(&s.machine_setup_view_json(&id, OWNER)).unwrap();
    assert_eq!(owner["available"], true);
    let steps: Value = serde_json::from_str(&s.machine_change_view_json(&id)).unwrap();
    assert_eq!(steps["available"], true);
}

#[test]
fn s7_c07_a_description_without_a_stock_is_refused_in_the_output_check() {
    let (mut s, id) = mill();
    s.add_cnc_page(Some(&id)).unwrap();
    let on_stock = json!({"scenario": "plate_on_stock", "safe_z": -5.0, "thickness": 10.0});
    assert_eq!(s.machine_change_store(&id, &on_stock.to_string(), 2), "");
    assert_eq!(
        s.cnc_change_refusal().as_deref(),
        Some("Plate on the workpiece needs a stock on this page.")
    );
    assert!(s.cnc_export().is_none());
}

#[test]
fn s7_c21_the_machines_tab_names_the_scenario_or_says_manual_only() {
    let (mut s, id) = mill();
    let plate =
        json!({"scenario": "plate", "safe_z": -5.0, "at": [-100.0, -50.0], "thickness": 10.0});
    assert_eq!(s.machine_change_store(&id, &plate.to_string(), 2), "");
    let line = r#""key":"tool_change","label":"Tool change","value":"Touch plate""#;
    let view = s.machines_view_json();
    assert!(view.contains(line), "{view}");
    assert!(
        !view.contains(r#""key":"probe_plate_mm""#),
        "the probe fields are replaced"
    );
    // A dialect that ignores the description keeps its fields and says so.
    assert!(s.set_machine_value(&id, "output", "mach3", 3).is_ok());
    let view = s.machines_view_json();
    assert!(!view.contains(line));
    assert!(view.contains("Manual only, no live link"), "{view}");
    // LinuxCNC takes jobs from slice 1 of `specs/bkdk`: its own `M6`, no longer "no live link".
    assert!(s.set_machine_value(&id, "output", "linuxcnc", 4).is_ok());
    let view = s.machines_view_json();
    assert!(
        view.contains(
            r#""key":"tool_change","label":"Tool change","value":"Controller does this""#
        ),
        "{view}"
    );
    assert!(!view.contains("Manual only, no live link"), "{view}");
    // Smoothie and Duet take jobs from slice 3 of `specs/bkdk`: the job pauses, he changes the tool
    // (S3j-C14, UX 8.2).
    for (n, key) in ["smoothie", "duet"].into_iter().enumerate() {
        assert!(
            s.set_machine_value(&id, "output", key, 5 + i64::try_from(n).unwrap())
                .is_ok()
        );
        let view = s.machines_view_json();
        assert!(
            view.contains(r#""key":"tool_change","label":"Tool change","value":"Manual""#),
            "{key}: {view}"
        );
        assert!(!view.contains("Manual only, no live link"), "{key}: {view}");
    }
}
