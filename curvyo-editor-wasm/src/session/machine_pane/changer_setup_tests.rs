//! `specs/3q0n` slice 9, S9-C22: the changer's answers at the session: checked per field with the
//! words of S9-C1, written once, read back, and replaced by a scenario of slice 7.
#![allow(clippy::unwrap_used)]

use serde_json::{Value, json};

use super::super::Session;

fn mill() -> (Session, String) {
    let mut s = Session::new(98_308);
    let id = s
        .duplicate_machine("generic-grbl-router", [6; 16], 1)
        .unwrap();
    (s, id)
}

fn changer(pockets: &Value) -> Value {
    json!({
        "scenario": "changer", "path": "written", "drawbar": "M8", "dwell": 1.5,
        "safe_z": -5.0, "at": [-288.0, -15.0], "top": -45.0, "pockets": pockets,
    })
}

fn two() -> Value {
    json!([
        {"tool": 1, "at": [-20.0, -20.0], "pick_z": -30.0},
        {"tool": 2, "at": [-20.0, -60.0], "pick_z": -30.0},
    ])
}

fn resolve(s: &Session, id: &str, draft: &Value) -> Value {
    serde_json::from_str(&s.machine_change_resolve_json(id, &draft.to_string())).unwrap()
}

#[test]
fn s9_c22_the_changer_is_written_once_and_reads_back_as_the_draft() {
    let (mut s, id) = mill();
    s.add_cnc_page(Some(&id)).unwrap();
    assert!(s.cnc_profile(&id).unwrap().values.changer.is_none());
    assert_eq!(
        s.machine_change_store(&id, &changer(&two()).to_string(), 2),
        ""
    );
    let stored = s.cnc_profile(&id).unwrap().values.changer.unwrap();
    assert_eq!(stored.pockets.len(), 2);
    assert_eq!(stored.drawbar.dwell.get(), 1.5);
    // The open page follows the machine.
    assert_eq!(
        s.active_cnc().unwrap().copy.values.changer.as_deref(),
        Some(&*stored)
    );
    let view: Value = serde_json::from_str(&s.machine_change_view_json(&id)).unwrap();
    assert_eq!(view["stored"]["scenario"], "changer");
    assert_eq!(view["stored"]["pockets"][1]["tool"], 2);
    assert_eq!(view["stored"]["drawbar"], "M8");
    assert_eq!(view["controller_macro"], false);
}

#[test]
fn s9_c22_the_pockets_carry_the_refusals_of_s9_c1_and_nothing_is_stored() {
    let (mut s, id) = mill();
    let close = json!([
        {"tool": 1, "at": [-20.0, -20.0], "pick_z": -30.0},
        {"tool": 2, "at": [-20.0, -20.5], "pick_z": -30.0},
    ]);
    let out = resolve(&s, &id, &changer(&close));
    assert_eq!(out["error"]["field"], "pockets");
    assert_eq!(
        out["error"]["message"],
        "Pocket 2 is within 1 mm of pocket 1."
    );
    let outside = json!([{"tool": 1, "at": [40.0, -20.0], "pick_z": -30.0}]);
    assert_eq!(
        resolve(&s, &id, &changer(&outside))["error"]["message"],
        "Pocket 1 is outside the travel."
    );
    assert_eq!(
        s.machine_change_store(&id, &changer(&close).to_string(), 2),
        "Pocket 2 is within 1 mm of pocket 1."
    );
    assert!(s.cnc_profile(&id).unwrap().values.changer.is_none());
    // No pocket is no changer, and a position or a height is never guessed.
    assert_eq!(
        s.machine_change_store(&id, &changer(&json!([])).to_string(), 2),
        "Add a pocket first."
    );
    let bare = json!({"scenario": "changer", "pockets": []});
    assert_eq!(
        s.machine_change_store(&id, &bare.to_string(), 2),
        "Not everything answered."
    );
}

#[test]
fn s9_c22_a_scenario_of_slice_7_replaces_a_stored_changer() {
    let (mut s, id) = mill();
    assert_eq!(
        s.machine_change_store(&id, &changer(&two()).to_string(), 2),
        ""
    );
    let manual = json!({"scenario": "manual", "safe_z": -5.0});
    assert_eq!(s.machine_change_store(&id, &manual.to_string(), 3), "");
    let values = s.cnc_profile(&id).unwrap().values;
    assert!(values.changer.is_none());
    assert!(values.change_setup.is_some());
}
