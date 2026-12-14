//! `specs/3q0n` slice 12 in the Test grid tool and the Power step: Rows None, the clamp line,
//! Place a ramp, the newest ramp of a profile, the two picks and the stored results (S12-C1, C2,
//! C4, C7, C12).
#![allow(clippy::unwrap_used)]

use serde_json::{Value, json};

use super::super::Session;
use super::super::text_tests;
use super::tests::{place_grid, recipe_of};
use curvyo_laser_core::grids::Side;

const OWNER: &str = r#"{"owner":true,"state":"Idle"}"#;

/// A laser page that uses a maker's own machine, with the label fonts loaded.
fn page_of_own_machine() -> (Session, String) {
    let mut s = text_tests::session();
    let id = s.duplicate_machine("generic-laser", [3; 16], 1).unwrap();
    s.add_page_of_kind("curvyo.laser", Some(&id)).unwrap();
    let _ = s.grid_label_font();
    text_tests::load_wanted(&mut s);
    (s, id)
}

fn power_view(s: &mut Session, id: &str) -> Value {
    serde_json::from_str(&s.machine_power_view_json(id, OWNER)).unwrap()
}

fn bar(s: &Session) -> Value {
    serde_json::from_str(&s.test_grid_view_json()).unwrap()
}

#[test]
fn s12_c01_rows_none_is_the_one_axis_ramp_and_the_bar_says_so() {
    let (mut s, _) = page_of_own_machine();
    s.set_tool(super::super::Tool::TestGrid);
    assert!(
        bar(&s).get("ramp").is_none(),
        "an ordinary grid has no ramp key"
    );
    assert_eq!(s.set_test_grid_axis("rows", "none"), Ok(true));
    let v = bar(&s);
    assert_eq!(v["ramp"], true);
    assert_eq!(v["columns"]["param"], "power");
    assert_eq!(v["rows"]["count"], 1);
    // The ramp's one speed is a shared value the bar types like any other.
    assert_eq!(v["shared"][0]["param"], "speed");
    assert_eq!(s.set_test_grid_field("speed", "2500"), Ok(true));
    assert_eq!(bar(&s)["shared"][0]["value"], 2500.0);
    // A real parameter on the rows leaves the ramp.
    assert_eq!(s.set_test_grid_axis("rows", "speed"), Ok(true));
    assert!(bar(&s).get("ramp").is_none());
    assert!(bar(&s)["rows"]["count"].as_u64().unwrap() >= 2);
}

#[test]
fn s12_c01_a_placed_ramp_is_one_row_and_its_bar_edits_it() {
    let (mut s, _) = page_of_own_machine();
    s.set_tool(super::super::Tool::TestGrid);
    s.set_test_grid_axis("rows", "none").unwrap();
    s.set_test_grid_field("columns_count", "8").unwrap();
    let group = place_grid(&mut s);
    let recipe = recipe_of(&s, group).test;
    assert!(recipe.is_ramp());
    assert_eq!(recipe.axis(Side::Columns).count(), 8);
    // The placed grid's own bar: a count of 21 is refused with the ramp's words.
    assert_eq!(
        s.set_test_grid_field("columns_count", "21"),
        Err("Between 3 and 20".to_owned())
    );
    assert_eq!(s.set_test_grid_field("columns_count", "20"), Ok(true));
    assert!(s.document.test_grid(group).is_some());
}

#[test]
fn s12_c02_a_last_power_above_the_limit_is_clamped_and_the_notice_says_why() {
    let (mut s, _) = page_of_own_machine();
    s.set_tool(super::super::Tool::TestGrid);
    s.set_test_grid_axis("rows", "none").unwrap();
    s.set_test_grid_field("columns_max", "60").unwrap();
    assert_eq!(s.set_test_grid_field("columns_max", "120"), Ok(true));
    assert_eq!(bar(&s)["columns"]["max"], 100.0);
    assert_eq!(
        s.test_grid_notice().as_deref(),
        Some("Last power clamped to 100 %, the profile's maximum.")
    );
    // The first above the last is refused and kept in its field.
    s.set_test_grid_field("columns_max", "40").unwrap();
    assert_eq!(
        s.set_test_grid_field("columns_min", "60"),
        Err("The first power is above the last.".to_owned())
    );
    assert_eq!(bar(&s)["invalid"]["field"], "columns_min");
    assert_eq!(s.test_grid_notice(), None);
}

#[test]
fn s12_c01_place_a_ramp_arms_the_tool_and_the_step_names_the_newest_ramp() {
    let (mut s, id) = page_of_own_machine();
    let v = power_view(&mut s, &id);
    assert_eq!(v["ramp"]["line"], "No ramp placed yet.");
    assert_eq!(v["ramp"]["place"]["enabled"], true);
    assert_eq!(v["ramp"]["squares"], json!([]));
    assert_eq!(s.machine_place_ramp(&id), "");
    assert_eq!(s.tool, super::super::Tool::TestGrid);
    let v = bar(&s);
    assert_eq!(v["ramp"], true);
    assert_eq!(v["columns"]["min"], 5.0);
    assert_eq!(v["columns"]["max"], 50.0);
    assert_eq!(v["columns"]["count"], 10);
    let group = place_grid(&mut s);
    let recipe = recipe_of(&s, group);
    let v = power_view(&mut s, &id);
    assert_eq!(
        v["ramp"]["line"],
        format!("Ramp {} · 10 squares, 5 to 50 % at 3,000 mm/min", recipe.id)
    );
    assert_eq!(
        v["ramp"]["squares"],
        json!([5.0, 10.0, 15.0, 20.0, 25.0, 30.0, 35.0, 40.0, 45.0, 50.0])
    );
    assert!(s.active_page_holds_ramp());
}

#[test]
fn s12_c01_place_a_ramp_is_greyed_for_another_machine_and_a_page_that_is_not_a_laser() {
    let (mut s, id) = page_of_own_machine();
    let other = s.duplicate_machine("generic-laser", [4; 16], 2).unwrap();
    let v = power_view(&mut s, &other);
    assert_eq!(v["ramp"]["place"]["enabled"], false);
    assert_eq!(v["ramp"]["place"]["cause"], "The page uses another machine");
    assert_eq!(
        s.machine_place_ramp(&other),
        "The page uses another machine"
    );
    s.add_page_of_kind("drawing", None).unwrap();
    assert_eq!(s.machine_place_ramp(&id), "Not a laser page");
    assert!(!s.active_page_holds_ramp());
}

#[test]
fn s12_c04_the_two_picks_are_stored_with_the_profile_and_read_back_with_the_head_watts() {
    let (mut s, id) = page_of_own_machine();
    s.set_machine_value(&id, "head.0.power", "40", 3)
        .unwrap_or_default();
    for e in [
        json!({"event": "pick_floor", "percent": 12.0}),
        json!({"event": "pick_saturation", "percent": 70.0}),
    ] {
        s.machine_power_event(&id, &e.to_string(), OWNER, 4);
    }
    let v = power_view(&mut s, &id);
    assert_eq!(v["ramp"]["floor"], 12.0);
    assert_eq!(v["ramp"]["saturation"], 70.0);
    let picks = v["ramp"]["picks"].as_str().unwrap();
    assert!(
        picks.starts_with("Marks from 12 % · no darker from 70 %"),
        "{picks}"
    );
    let stored = s
        .manufacturing
        .machine
        .profiles
        .find(&id)
        .unwrap()
        .power_test;
    assert_eq!((stored.floor, stored.saturation), (Some(12.0), Some(70.0)));
    // None and All darker: no square marks, none gets no darker.
    s.machine_power_event(
        &id,
        &json!({"event": "pick_floor", "percent": null}).to_string(),
        OWNER,
        5,
    );
    let v = power_view(&mut s, &id);
    assert_eq!(v["ramp"]["floor"], Value::Null);
    assert_eq!(v["ramp"]["picks"], "No darker from 70 %");
}

#[test]
fn s12_c12_the_stored_results_are_a_readout_of_the_heads_group_for_everyone() {
    let (mut s, id) = page_of_own_machine();
    let heads = |s: &Session| -> Value {
        serde_json::from_str::<Value>(&s.machines_view_json()).unwrap()["sections"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|section| section["rows"].as_array().unwrap().clone())
            .find(|m| m["id"] == id)
            .unwrap()["heads"]
            .clone()
    };
    assert!(
        heads(&s).get("results").is_none(),
        "nothing stored, no line"
    );
    for e in [
        json!({"event": "pick_floor", "percent": 12.0}),
        json!({"event": "pick_saturation", "percent": 70.0}),
        json!({"event": "reading", "step": 0, "text": "2"}),
        json!({"event": "reading", "step": 4, "text": "11"}),
        json!({"event": "reading", "step": 9, "text": "20"}),
        json!({"event": "commit"}),
    ] {
        s.machine_power_event(&id, &e.to_string(), OWNER, 4);
    }
    let line = heads(&s)["results"].as_str().unwrap().to_owned();
    assert!(
        line.starts_with("Marks from 12 % · no darker from 70 % · measured curve, linearity "),
        "{line}"
    );
    // A member sees the same readout and has no step of their own.
    let member = r#"{"owner":false,"state":"Idle"}"#;
    assert_eq!(
        s.machine_power_view_json(&id, member),
        json!({"available": false}).to_string()
    );
}
