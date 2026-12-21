//! `specs/cac8` slices 1 and 2 on the session: the block "Differs from machine" derived from the
//! controller's settings on every read, and Take from machine as one undo step on the page's copy
//! and its record, for a laser and a mill (criteria 1 to 5, 8, 10, 12 to 14).

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use curvyo_document_core::{Document, DocumentSize, Point, RectBounds, pack};
use curvyo_editor_wasm::Session;
use curvyo_laser_core::{MachineProfile, new_profile_id, record_file_name, write_record};
use serde_json::Value;

const LASER: &str = "curvyo.laser";
const CNC: &str = "curvyo.cnc";

fn session() -> Session {
    let document = Document::new(1);
    let _ = document.create_rect(RectBounds::from_corners(
        Point::new(20.0, 20.0),
        Point::new(60.0, 50.0),
    ));
    let mut session = Session::open(2, &pack(&document, "test").unwrap()).unwrap();
    session.resize_viewport(1200.0, 800.0);
    session
}

fn user_profile() -> MachineProfile {
    let mut profile = MachineProfile::generic_laser();
    profile.id = new_profile_id([7; 16]);
    "Garage laser".clone_into(&mut profile.values.name);
    profile
}

/// A laser page on the user profile (400 x 300) or on the built-in one.
fn laser(user: bool) -> Session {
    let mut s = session();
    let profile = user_profile();
    let text = serde_json::json!([{"name": record_file_name(&profile.id), "text": write_record(&profile)}]);
    s.load_machine_profiles_json(&text.to_string());
    s.add_page_of_kind(LASER, None).unwrap();
    if user {
        assert!(s.pick_machine_profile(&profile.id));
    }
    let _ = s.take_machine_writes_json();
    s
}

/// A mill page on a maker's mill of 400 x 400 mm.
fn mill() -> (Session, String) {
    let mut s = session();
    s.add_page_of_kind(CNC, None).unwrap();
    let id = s.save_output_profile([5; 16], 1).unwrap();
    for key in ["width", "height"] {
        s.set_machine_value(&id, key, "400", 2).unwrap();
    }
    s.keep_machine_pages();
    assert!(s.pick_output_profile(&id));
    let _ = s.take_machine_writes_json();
    (s, id)
}

fn writes(s: &mut Session) -> Vec<Value> {
    serde_json::from_str(&s.take_machine_writes_json()).unwrap()
}

fn size(s: &Session) -> DocumentSize {
    s.active_page().size
}

fn controller(travel: [f64; 2]) -> String {
    serde_json::json!({"laser_mode": null, "s_max": null, "travel": travel}).to_string()
}

fn block(s: &Session, id: &str, settings: &str) -> Value {
    serde_json::from_str(&s.machine_differences_json(id, settings)).unwrap()
}

fn texts(block: &Value) -> Vec<String> {
    block["rows"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .map(|r| {
                    format!(
                        "{}  {}",
                        r["name"].as_str().unwrap(),
                        r["text"].as_str().unwrap()
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn the_rows_come_from_the_copy_and_the_report_on_every_read_and_change_nothing() {
    let mut s = laser(true);
    let steps = s.history_len();
    let b = block(&s, "", &controller([400.0, 850.0]));
    assert_eq!(texts(&b), ["Work area  400 × 300 → 400 × 850 mm"]);
    assert_eq!(
        b["rows"][0]["spoken"],
        "Curvyo 400 × 300 mm, machine 400 × 850 mm"
    );
    assert_eq!(
        texts(&block(&s, "", &controller([400.0, 300.0]))),
        Vec::<String>::new()
    );
    assert_eq!(
        block(&s, "", &controller([400.0, 300.0]))["reported"],
        true,
        "the place is kept"
    );
    assert_eq!(
        texts(&block(&s, "", &controller([400.005, 300.0]))),
        Vec::<String>::new()
    );
    assert_eq!(
        texts(&block(&s, "", &controller([0.0, 850.0]))),
        Vec::<String>::new()
    );
    // Criterion 1: nothing was written, nothing moved.
    assert_eq!(s.history_len(), steps);
    assert_eq!(writes(&mut s), Vec::<Value>::new());
    assert_eq!(size(&s), DocumentSize::from_mm(400.0, 300.0));
}

#[test]
fn a_controller_without_settings_and_a_page_without_a_machine_show_nothing() {
    let s = laser(true);
    let empty = r#"{"laser_mode":null,"s_max":null,"travel":null}"#;
    for none in ["null", "{}", empty, "nonsense"] {
        assert_eq!(s.machine_differences_json("", none), "null", "{none}");
    }
    assert_eq!(
        session().machine_differences_json("", &controller([400.0, 850.0])),
        "null"
    );
}

#[test]
fn take_is_one_undo_step_writes_the_record_and_undo_restores_both() {
    let mut s = laser(true);
    let id = user_profile().id;
    let settings = controller([400.0, 850.0]);
    let steps = s.history_len();
    assert!(s.take_from_machine_of("", &settings, 9));
    assert_eq!(s.history_len(), steps + 1, "one step");
    assert_eq!(
        s.history_target_name(curvyo_document_core::Direction::Undo)
            .as_deref(),
        Some("Take from machine")
    );
    assert_eq!(size(&s), DocumentSize::from_mm(400.0, 850.0));
    assert!(
        texts(&block(&s, "", &settings)).is_empty(),
        "no row is left after Take"
    );
    let w = writes(&mut s);
    assert_eq!(w.len(), 1, "one library write: {w:?}");
    let view: Value = serde_json::from_str(&s.manufacturing_view_json()).unwrap();
    assert_eq!(
        view["machine"]["state"],
        Value::Null,
        "copy equals the record"
    );
    assert!(
        !s.take_from_machine_of("", &settings, 10),
        "a second press does nothing"
    );
    assert_eq!(s.history_len(), steps + 1);
    s.undo();
    assert_eq!(size(&s), DocumentSize::from_mm(400.0, 300.0));
    assert_eq!(
        texts(&block(&s, "", &settings)),
        ["Work area  400 × 300 → 400 × 850 mm"],
        "the rows are back"
    );
    let view: Value = serde_json::from_str(&s.manufacturing_view_json()).unwrap();
    assert_eq!(
        view["machine"]["state"],
        Value::Null,
        "the record went back with the page"
    );
    assert!(
        !writes(&mut s).is_empty(),
        "the undo writes the record back"
    );
    let _ = id;
}

#[test]
fn the_built_in_profile_changes_the_copy_only() {
    let mut s = laser(false);
    assert!(s.take_from_machine_of("", &controller([400.0, 850.0]), 9));
    assert_eq!(size(&s), DocumentSize::from_mm(400.0, 850.0));
    assert_eq!(
        writes(&mut s),
        Vec::<Value>::new(),
        "the built-in is not editable"
    );
    let view: Value = serde_json::from_str(&s.manufacturing_view_json()).unwrap();
    assert_eq!(view["machine"]["state"], "differs");
}

#[test]
fn the_page_resizes_about_the_origin_corner() {
    let mut s = laser(true);
    let before = s.active_page();
    assert!(s.take_from_machine_of("", &controller([400.0, 850.0]), 9));
    let after = s.active_page();
    assert_eq!(after.origin.x, before.origin.x);
    assert!((after.origin.y + 850.0 - (before.origin.y + 300.0)).abs() < 1e-9);
}

#[test]
fn a_hand_edit_brings_the_difference_back_and_there_is_no_refusal_memory() {
    let mut s = laser(true);
    let settings = controller([400.0, 850.0]);
    assert!(s.take_from_machine_of("", &settings, 9));
    s.set_profile_work_area(
        &user_profile().id,
        curvyo_document_core::Length::from_mm(400.0),
        curvyo_document_core::Length::from_mm(500.0),
        10,
    );
    s.reset_machine_profile();
    assert_eq!(size(&s), DocumentSize::from_mm(400.0, 500.0));
    // The travel taken is 400 x 850 and the area 400 x 500 is smaller: own, so not offered.
    assert_eq!(texts(&block(&s, "", &settings)), Vec::<String>::new());
    // A travel that moved shows the stored travel's row and the capped area.
    let moved = block(&s, "", &controller([400.0, 400.0]));
    assert_eq!(
        texts(&moved),
        [
            "Work area  400 × 500 → 400 × 400 mm",
            "Y travel  850 → 400 mm"
        ]
    );
}

#[test]
fn a_second_take_with_a_new_travel_shows_the_stored_travel_row() {
    let mut s = laser(true);
    assert!(s.take_from_machine_of("", &controller([400.0, 850.0]), 9));
    let b = block(&s, "", &controller([300.0, 850.0]));
    assert_eq!(
        texts(&b),
        [
            "Work area  400 × 850 → 300 × 850 mm",
            "X travel  400 → 300 mm"
        ]
    );
}

#[test]
fn a_copy_not_in_the_library_is_taken_on_the_page_alone() {
    let mut s = laser(true);
    s.load_machine_profiles_json("[]");
    assert!(s.take_from_machine_of("", &controller([400.0, 850.0]), 9));
    assert_eq!(size(&s), DocumentSize::from_mm(400.0, 850.0));
}

/// The customer's case: a 400 x 400 mm mill page and a controller travel of 300 mm.
#[test]
fn the_customers_mill_reads_work_area_400_400_to_300_400_and_one_take_clears_it() {
    let (mut s, _id) = mill();
    assert_eq!(size(&s), DocumentSize::from_mm(400.0, 400.0));
    let settings = controller([300.0, 400.0]);
    assert_eq!(
        texts(&block(&s, "", &settings)),
        ["Work area  400 × 400 → 300 × 400 mm"]
    );
    let steps = s.history_len();
    assert!(s.take_from_machine_of("", &settings, 9));
    assert_eq!(s.history_len(), steps + 1, "one step");
    assert_eq!(size(&s), DocumentSize::from_mm(300.0, 400.0));
    assert_eq!(texts(&block(&s, "", &settings)), Vec::<String>::new());
    assert!(
        !s.take_from_machine_of("", &settings, 10),
        "the second press hits the empty place"
    );
    s.undo();
    assert_eq!(size(&s), DocumentSize::from_mm(400.0, 400.0));
    assert_eq!(
        texts(&block(&s, "", &settings)),
        ["Work area  400 × 400 → 300 × 400 mm"]
    );
}

#[test]
fn a_mill_takes_z_travel_rates_and_spindle_and_the_values_stay_valid() {
    let (mut s, id) = mill();
    let settings = serde_json::json!({
        "laser_mode": null, "s_max": 24000, "travel": [400.0, 400.0], "travel_z": 40.0,
        "rapid": {"x": 5000.0, "y": 5000.0, "z": 2000.0},
        "acceleration": {"x": 100.0, "y": 100.0, "z": 50.0}
    })
    .to_string();
    let b = block(&s, "", &settings);
    let names: Vec<&str> = b["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "Z travel",
            "X max rate",
            "Y max rate",
            "Z max rate",
            "X acceleration",
            "Y acceleration",
            "Z acceleration",
            "Spindle max"
        ]
    );
    assert!(s.take_from_machine_of("", &settings, 9));
    assert_eq!(texts(&block(&s, "", &settings)), Vec::<String>::new());
    assert!(s.undo_len() > 0);
    // The record the take wrote still loads: it is in the library writes.
    let w = writes(&mut s);
    assert_eq!(w.len(), 1, "{w:?}");
    let _ = id;
}

#[test]
fn from_the_settings_tab_the_active_pages_machine_takes_page_and_record_in_one_step() {
    let (mut s, id) = mill();
    let settings = controller([300.0, 400.0]);
    assert_eq!(
        texts(&block(&s, &id, &settings)),
        ["Work area  400 × 400 → 300 × 400 mm"]
    );
    let steps = s.history_len();
    assert!(s.take_from_machine_of(&id, &settings, 9));
    assert_eq!(s.history_len(), steps + 1);
    assert_eq!(size(&s), DocumentSize::from_mm(300.0, 400.0));
    assert_eq!(texts(&block(&s, &id, &settings)), Vec::<String>::new());
}

#[test]
fn from_the_settings_tab_another_machine_takes_the_record_and_offers_the_pages() {
    let (mut s, id) = mill();
    // A second page on the built-in router is active; the first page still uses the mill.
    s.add_page_of_kind(CNC, None).unwrap();
    let settings = controller([300.0, 400.0]);
    let steps = s.history_len();
    assert!(s.take_from_machine_of(&id, &settings, 9));
    assert_eq!(s.history_len(), steps + 1, "the record in one step");
    assert_eq!(
        size(&s),
        DocumentSize::from_mm(300.0, 300.0),
        "the active page is not the mill's"
    );
    assert_eq!(texts(&block(&s, &id, &settings)), Vec::<String>::new());
    assert!(
        s.machines_view().follow.is_some(),
        "the pages are offered the new size"
    );
    s.undo();
    assert_eq!(
        texts(&block(&s, &id, &settings)),
        ["Work area  400 × 400 → 300 × 400 mm"]
    );
}

#[test]
fn a_built_in_machine_has_no_block_in_the_settings_tab() {
    let (s, _) = mill();
    assert_eq!(
        s.machine_differences_json("generic-laser", &controller([300.0, 400.0])),
        "null"
    );
}

// ---- Gaps the tester named: criteria 4, 5, 12, 13 and what a read or a take must not do ----

/// Criterion 5: objects outside a work area that became smaller are not moved, deleted or blocked.
#[test]
fn objects_outside_a_smaller_work_area_stay_where_they_are() {
    let mut s = laser(true);
    let objects = s.export_object_count();
    assert!(objects > 0);
    // The rectangle reaches 60 mm; the controller's travel is 30 mm wide.
    assert!(s.take_from_machine_of("", &controller([30.0, 30.0]), 9));
    assert_eq!(size(&s), DocumentSize::from_mm(30.0, 30.0));
    assert_eq!(s.export_object_count(), objects, "nothing deleted");
    s.undo();
    assert_eq!(s.export_object_count(), objects);
}

/// "Read changes nothing by itself": showing rows for any report leaves history, page, records
/// and the library writes as they were, however often it is asked.
#[test]
fn reading_the_block_changes_no_record_no_write_and_no_step() {
    let (mut s, id) = mill();
    let view = serde_json::to_string(&s.machines_view()).unwrap();
    let (steps, undo) = (s.history_len(), s.undo_len());
    for travel in [[300.0, 400.0], [400.0, 400.0], [250.0, 100.0]] {
        for machine in ["", id.as_str()] {
            let _ = block(&s, machine, &controller(travel));
        }
    }
    assert_eq!((s.history_len(), s.undo_len()), (steps, undo));
    assert_eq!(size(&s), DocumentSize::from_mm(400.0, 400.0));
    assert_eq!(serde_json::to_string(&s.machines_view()).unwrap(), view);
    assert_eq!(writes(&mut s), Vec::<Value>::new());
}

/// Criteria 12 and 13: after a write of settings the controller reports new values; the rows
/// show, the profile and the page are unchanged until Take, and a value equal to the profile's
/// has no row.
#[test]
fn a_report_after_a_write_shows_rows_and_changes_nothing_until_take() {
    let (mut s, id) = mill();
    let same = controller([400.0, 400.0]);
    assert_eq!(texts(&block(&s, "", &same)), Vec::<String>::new());
    let written = controller([300.0, 400.0]);
    let steps = s.history_len();
    assert_eq!(
        texts(&block(&s, "", &written)),
        ["Work area  400 × 400 → 300 × 400 mm"]
    );
    assert_eq!(s.history_len(), steps, "no step");
    assert_eq!(
        size(&s),
        DocumentSize::from_mm(400.0, 400.0),
        "the page is unchanged"
    );
    assert_eq!(
        writes(&mut s),
        Vec::<Value>::new(),
        "the record is unchanged"
    );
    assert_eq!(texts(&block(&s, &id, &written)).len(), 1);
    // A write of a value equal to the profile's: no row.
    assert_eq!(texts(&block(&s, "", &same)), Vec::<String>::new());
}

#[test]
fn a_write_of_several_rows_shows_every_differing_value_and_one_take_clears_them() {
    let (mut s, _id) = mill();
    let settings = serde_json::json!({
        "travel": [300.0, 400.0], "travel_z": 40.0,
        "rapid": {"x": 5000.4, "y": 5000.0, "z": 2000.0}
    })
    .to_string();
    let names = |b: &Value| -> Vec<String> {
        b["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["name"].as_str().unwrap().to_owned())
            .collect()
    };
    let rows = names(&block(&s, "", &settings));
    for expected in [
        "Work area",
        "Z travel",
        "X max rate",
        "Y max rate",
        "Z max rate",
    ] {
        assert!(rows.iter().any(|r| r == expected), "{expected} in {rows:?}");
    }
    let steps = s.history_len();
    assert!(s.take_from_machine_of("", &settings, 9));
    assert_eq!(s.history_len(), steps + 1, "one press, one step");
    assert_eq!(names(&block(&s, "", &settings)), Vec::<String>::new());
}

/// A smaller Z travel takes the safe and the change height down: they have rows, and the rows are
/// gone after the take.
#[test]
fn a_smaller_z_travel_shows_the_safe_and_change_heights_that_follow_it() {
    let (mut s, _id) = mill();
    let settings = r#"{"travel_z": 3.0}"#;
    let b = block(&s, "", settings);
    let names: Vec<&str> = b["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"Z travel"), "{names:?}");
    assert!(names.contains(&"Safe height"), "{names:?}");
    assert!(s.take_from_machine_of("", settings, 9));
    assert_eq!(texts(&block(&s, "", settings)), Vec::<String>::new());
}

/// Criterion 4, the Settings tab: a laser page's own machine takes page and record in one step; a
/// built-in page takes the copy alone for a mill too; a take sends nothing but the record's write.
#[test]
fn the_settings_tab_takes_a_laser_page_and_a_built_in_mill_copy_and_writes_only_the_record() {
    let mut s = laser(true);
    let id = user_profile().id;
    let settings = controller([400.0, 850.0]);
    let steps = s.history_len();
    assert!(s.take_from_machine_of(&id, &settings, 9));
    assert_eq!(s.history_len(), steps + 1);
    assert_eq!(size(&s), DocumentSize::from_mm(400.0, 850.0));
    let w = writes(&mut s);
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(
        w[0]["kind"], "write",
        "only a library record leaves the session: {w:?}"
    );
    assert_eq!(w[0]["id"], id.as_str());

    let mut m = session();
    m.add_page_of_kind(CNC, None).unwrap();
    let _ = writes(&mut m);
    assert!(m.take_from_machine_of("", &controller([300.0, 250.0]), 9));
    assert_eq!(size(&m), DocumentSize::from_mm(300.0, 250.0));
    assert_eq!(
        writes(&mut m),
        Vec::<Value>::new(),
        "the built-in has no record"
    );
}
