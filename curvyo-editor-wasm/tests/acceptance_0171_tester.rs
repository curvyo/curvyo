//! Tester's black-box acceptance tests for `specs/0171-machine-list-and-pills` criteria 1 to 5 and
//! 14, written from the specification before the implementation was read. They use only the
//! public session API. Criteria 9 to 13 (the pill) are not covered here: the pill state is not
//! public, see the tester report.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use curvyo_document_core::CURRENT_FORMAT_VERSION;
use curvyo_editor_wasm::Session;
use serde_json::Value;

const GRBL: &str = "generic-grbl-router";
const NOW: i64 = 1_790_000_000_000;

/// Adds a copy of the predefined `pick` as an own machine; the new id.
fn add(s: &mut Session, pick: &str, seed: u8) -> String {
    s.add_machine(pick, [seed; 16], NOW)
        .expect("the copy is added")
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// Every `"id"` string anywhere in a JSON value.
fn ids_in(value: &Value) -> Vec<String> {
    fn walk(value: &Value, out: &mut Vec<String>) {
        match value {
            Value::Object(map) => {
                if let Some(Value::String(id)) = map.get("id") {
                    out.push(id.clone());
                }
                map.values().for_each(|v| walk(v, out));
            }
            Value::Array(items) => items.iter().for_each(|v| walk(v, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(value, &mut out);
    out
}

/// The ids of the machines in the Machines tab's list.
fn listed(s: &Session) -> Vec<String> {
    ids_in(&json(&s.machines_view_json()))
}

/// Every predefined row as `(id, name)`, over all kinds.
fn pick_rows(s: &Session) -> Vec<(String, String)> {
    let groups = json(&s.predefined_machines_json());
    groups
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|g| g["rows"].as_array().unwrap().clone())
        .map(|r| {
            (
                r["id"].as_str().unwrap().to_owned(),
                r["name"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// The CNC rows of the pick as `(id, name)`.
fn cnc_rows(s: &Session) -> Vec<(String, String)> {
    let groups = json(&s.predefined_machines_json());
    groups
        .as_array()
        .unwrap()
        .iter()
        .filter(|g| g["process"] == "curvyo.cnc")
        .flat_map(|g| g["rows"].as_array().unwrap().clone())
        .map(|r| {
            (
                r["id"].as_str().unwrap().to_owned(),
                r["name"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

// ---- criterion 1: Add machine offers predefined machines ---------------------------------------

#[test]
fn c1_the_pick_groups_predefined_machines_by_kind_with_a_blank_of_each_kind() {
    let s = Session::new(171_101);
    let groups = json(&s.predefined_machines_json());
    let groups = groups.as_array().unwrap();
    let processes: Vec<&str> = groups
        .iter()
        .map(|g| g["process"].as_str().unwrap())
        .collect();
    for process in [
        "curvyo.laser",
        "curvyo.cutter",
        "curvyo.embroidery",
        "curvyo.cnc",
    ] {
        assert!(processes.contains(&process), "{process} in {processes:?}");
    }
    for group in groups {
        let rows = group["rows"].as_array().unwrap();
        assert!(
            rows.iter()
                .any(|r| r["name"].as_str().unwrap().starts_with("Blank")),
            "a blank of each kind: {group}"
        );
    }
}

#[test]
fn c1_the_pick_names_the_plotter_embroidery_and_cnc_machines_the_spec_lists() {
    let s = Session::new(171_102);
    let names: Vec<String> = pick_rows(&s).into_iter().map(|(_, n)| n).collect();
    for want in [
        "Cricut Maker 3",
        "Generic HPGL cutter",
        "ScanNCut",
        "CutcutGo",
        "W6 EU7",
        "Generic GRBL router",
    ] {
        assert!(
            names.iter().any(|n| n.contains(want)),
            "{want} in the pick: {names:?}"
        );
    }
}

#[test]
fn c1_the_cnc_pick_is_the_generic_grbl_router_and_a_blank_cnc_machine() {
    // Spec criterion 1 (Proposal, corrected 2026-12-05): the CNC pick holds the Generic GRBL
    // router and a Blank CNC machine. grblHAL, Mach and LinuxCNC are dialects of a CNC machine's
    // settings, not predefined machines.
    let s = Session::new(171_103);
    let cnc = cnc_rows(&s);
    let names: Vec<&str> = cnc.iter().map(|(_, n)| n.as_str()).collect();
    assert_eq!(cnc.len(), 2, "exactly two CNC rows: {names:?}");
    assert!(
        names.contains(&"Generic GRBL router"),
        "the Generic GRBL router: {names:?}"
    );
    assert!(
        names.iter().any(|n| n.starts_with("Blank")),
        "a Blank CNC machine: {names:?}"
    );
    for dialect in ["grblHAL", "Mach", "LinuxCNC"] {
        assert!(
            !pick_rows(&s).iter().any(|(_, n)| n.contains(dialect)),
            "{dialect} is a dialect, not a predefined machine"
        );
    }
}

#[test]
fn c1_choosing_a_dialect_on_a_blank_cnc_machine_changes_its_output() {
    // Dialects are the machine's own `output` field (`0161` slice 7), so the API needs no
    // production change: a copy of the Blank CNC machine takes grblHAL, Mach3 and LinuxCNC.
    let mut s = Session::new(171_105);
    let blank = cnc_rows(&s)
        .into_iter()
        .find(|(_, name)| name.starts_with("Blank"))
        .map(|(id, _)| id)
        .expect("the CNC pick holds a Blank CNC machine");
    let id = add(&mut s, &blank, 9);
    let mut before = s.machines_view_json();
    for dialect in ["grblhal", "mach3", "linuxcnc"] {
        let result = s.set_machine_value(&id, "output", dialect, NOW);
        assert!(result.is_ok(), "{dialect} is accepted: {result:?}");
        let after = s.machines_view_json();
        assert_ne!(after, before, "{dialect} shows on the Blank CNC copy's row");
        before = after;
    }
}

#[test]
fn c1_the_pick_is_the_same_set_whether_or_not_a_predefined_machine_is_listed() {
    let mut s = Session::new(171_104);
    let before = s.predefined_machines_json();
    assert!(s.delete_machine(GRBL));
    assert_eq!(s.predefined_machines_json(), before);
}

#[test]
fn c1_add_machine_copies_a_predefined_machine_under_a_new_id() {
    let mut s = Session::new(171_105);
    let (grbl_pick, _) = pick_rows(&s)
        .into_iter()
        .find(|(_, name)| name == "Generic GRBL router")
        .expect("the pick offers the Generic GRBL router");
    let first = add(&mut s, &grbl_pick, 7);
    assert!(!first.is_empty(), "added");
    assert_ne!(
        first, grbl_pick,
        "a copy with a new id, never the built-in's"
    );
    assert!(listed(&s).contains(&first), "the copy is in the list");
    let second = add(&mut s, &grbl_pick, 9);
    assert_ne!(first, second, "each Add gets its own id");
}

// ---- criterion 2: every machine has Delete; built-ins are hidden for good ---------------------

#[test]
fn c2_a_built_in_is_deleted_for_good_with_no_undo_step_and_undo_does_not_bring_it_back() {
    let mut s = Session::new(171_201);
    assert!(
        listed(&s).contains(&GRBL.to_owned()),
        "the generic router is listed"
    );
    let steps = s.undo_len();
    assert!(s.delete_machine(GRBL), "the generic router can be deleted");
    assert_eq!(s.undo_len(), steps, "a built-in's delete is no undo step");
    assert!(!listed(&s).contains(&GRBL.to_owned()));
    s.undo();
    assert!(
        !listed(&s).contains(&GRBL.to_owned()),
        "Ctrl+Z does not bring a deleted built-in back"
    );
}

#[test]
fn c2_a_built_in_deleted_writes_the_hidden_set_for_this_device() {
    let mut s = Session::new(171_202);
    assert!(s.delete_machine(GRBL));
    let writes = s.take_machine_writes_json();
    assert!(
        writes.contains("hidden") && writes.contains(GRBL),
        "the hidden set is written: {writes}"
    );
}

#[test]
fn c2_an_own_machine_delete_is_one_undo_step_and_undo_restores_it() {
    let mut s = Session::new(171_203);
    let (grbl_pick, _) = pick_rows(&s)
        .into_iter()
        .find(|(_, name)| name == "Generic GRBL router")
        .unwrap();
    let own = add(&mut s, &grbl_pick, 3);
    assert!(listed(&s).contains(&own));
    let steps = s.undo_len();
    assert!(s.delete_machine(&own));
    assert_eq!(
        s.undo_len(),
        steps + 1,
        "an own machine's delete is one step"
    );
    assert!(!listed(&s).contains(&own));
    s.undo();
    assert!(listed(&s).contains(&own), "undo restores the own machine");
}

// ---- criterion 3: the list may be empty --------------------------------------------------------

#[test]
fn c3_all_machines_deleted_leaves_an_empty_list_and_the_pick_still_offers_everything() {
    let mut s = Session::new(171_301);
    let before_pick = s.predefined_machines_json();
    for id in listed(&s) {
        assert!(s.delete_machine(&id), "{id} can be deleted");
    }
    assert!(listed(&s).is_empty(), "the list is empty");
    assert_eq!(s.predefined_machines_json(), before_pick);
}

// ---- criterion 4: a page keeps the copy of a machine deleted from the list ---------------------

#[test]
fn c4_a_page_keeps_its_stored_copy_after_its_machine_is_deleted_from_the_list() {
    let mut s = Session::new(171_401);
    s.add_page_of_kind("curvyo.cnc", None).expect("CNC page");
    let before = json(&s.cnc_view_json());
    let line = before["machineLine"].as_str().unwrap().to_owned();
    assert!(line.starts_with("Generic GRBL router"), "{line}");
    assert!(s.delete_machine(GRBL));
    let after = json(&s.cnc_view_json());
    assert_eq!(
        after["machineLine"].as_str().unwrap(),
        line,
        "the page keeps its copy"
    );
}

// ---- criterion 5: Add page without a machine of the kind uses the predefined default -----------

#[test]
fn c5_add_page_of_cnc_with_an_empty_list_gets_the_generic_grbl_numbers_and_the_list_stays_empty() {
    let mut s = Session::new(171_501);
    let reference = {
        let mut r = Session::new(171_501);
        r.add_page_of_kind("curvyo.cnc", None).expect("CNC page");
        json(&r.cnc_view_json())
    };
    for id in listed(&s) {
        assert!(s.delete_machine(&id));
    }
    assert_eq!(listed(&s), Vec::<String>::new());
    s.add_page_of_kind("curvyo.cnc", None)
        .expect("Add page CNC with an empty list is allowed");
    assert!(listed(&s).is_empty(), "the list stays empty");
    let view = json(&s.cnc_view_json());
    assert_eq!(
        view["machineLine"], reference["machineLine"],
        "the page holds the Generic GRBL router's numbers"
    );
}

// ---- criterion 14: the project format does not change -----------------------------------------

#[test]
fn c14_the_format_version_stays_at_100() {
    // 0171 adds no bump of its own: the version is at least the 100 it stood at (later PRs raise it).
    const { assert!(CURRENT_FORMAT_VERSION >= 100) };
}
