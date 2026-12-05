//! Deleted built-in machines and Add machine's predefined pick (`specs/0171` criteria 1 to 5).

use curvyo_document_core::{Point, RectBounds};

use super::super::Session;
use super::Family;

fn rows(s: &Session, family: Family) -> Vec<String> {
    s.machine_rows(family).into_iter().map(|r| r.name).collect()
}

fn ids(s: &Session, family: Family) -> Vec<String> {
    s.machine_rows(family).into_iter().map(|r| r.id).collect()
}

fn hidden_writes(s: &mut Session) -> Vec<String> {
    let writes: Vec<serde_json::Value> =
        serde_json::from_str(&s.take_machine_writes_json()).unwrap();
    writes
        .into_iter()
        .filter(|w| w["kind"] == "hidden")
        .map(|w| w["text"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn every_built_in_can_be_deleted_for_good_without_an_undo_step_and_the_list_may_be_empty() {
    let mut s = Session::new(171_101);
    let steps = s.undo_len();
    for family in Family::ALL {
        for id in ids(&s, family) {
            assert!(s.delete_machine(&id), "{id}");
        }
        assert!(rows(&s, family).is_empty(), "{family:?} list is empty");
    }
    assert_eq!(s.undo_len(), steps, "a hide is no step");
    let last = hidden_writes(&mut s).pop().expect("the set is written");
    // A new session reads the set back: nothing of it is listed.
    let mut next = Session::new(171_102);
    next.load_hidden_machines(&last);
    for family in Family::ALL {
        assert!(rows(&next, family).is_empty(), "{family:?} after a restart");
    }
}

#[test]
fn a_damaged_or_newer_hidden_file_hides_nothing_and_a_newer_one_is_never_written() {
    let mut s = Session::new(171_103);
    s.load_hidden_machines("{");
    s.load_hidden_machines(r#"{"format_version":2,"hidden":["generic-grbl-router"]}"#);
    assert_eq!(rows(&s, Family::Cnc), ["Generic GRBL router"]);
    assert!(s.delete_machine("generic-grbl-router"));
    assert!(
        hidden_writes(&mut s).is_empty(),
        "never written over a newer file"
    );
}

#[test]
fn add_machine_copies_a_predefined_machine_with_a_new_id_even_when_it_is_listed() {
    let mut s = Session::new(171_104);
    let first = s.add_machine("generic-grbl-router", [1; 16], 5).unwrap();
    assert_ne!(first, "generic-grbl-router");
    assert!(s.delete_machine("generic-grbl-router"));
    let second = s.add_machine("generic-grbl-router", [2; 16], 6).unwrap();
    let names = rows(&s, Family::Cnc);
    assert!(
        names.contains(&"Generic GRBL router".to_owned()),
        "{names:?}"
    );
    assert!(
        names.contains(&"Generic GRBL router 2".to_owned()),
        "{names:?}"
    );
    assert!(ids(&s, Family::Cnc).contains(&second));
    let blank = s.add_machine("blank-embroidery", [3; 16], 7).unwrap();
    assert_eq!(s.record_name(&blank).as_deref(), Some("Embroidery machine"));
    assert!(s.add_machine("nope", [4; 16], 8).is_none());
}

#[test]
fn the_pick_lists_every_predefined_machine_grouped_by_kind_with_a_blank_each() {
    let s = Session::new(171_105);
    let groups: Vec<serde_json::Value> =
        serde_json::from_str(&s.predefined_machines_json()).unwrap();
    let words: Vec<&str> = groups.iter().map(|g| g["word"].as_str().unwrap()).collect();
    assert_eq!(words, ["Laser", "Plotter", "Embroidery", "CNC"]);
    for group in &groups {
        let rows = group["rows"].as_array().unwrap();
        let last = rows.last().unwrap();
        assert_eq!(last["detail"], "Default numbers");
        assert!(last["name"].as_str().unwrap().starts_with("Blank "));
    }
    let id = |family: usize| groups[family]["rows"][0]["id"].as_str().unwrap().to_owned();
    // Deleting a built-in does not change the pick.
    let mut s = s;
    assert!(s.delete_machine(&id(3)));
    let again: Vec<serde_json::Value> =
        serde_json::from_str(&s.predefined_machines_json()).unwrap();
    assert_eq!(again, groups);
}

fn rect(s: &mut Session) -> curvyo_document_core::NodeId {
    let origin = s.active_page().origin;
    s.recording_unguarded(|this| {
        this.document.create_rect(RectBounds::from_corners(
            Point::new(origin.x + 20.0, origin.y + 20.0),
            Point::new(origin.x + 60.0, origin.y + 50.0),
        ))
    })
}

#[test]
fn a_page_keeps_its_copy_and_its_output_when_its_machine_is_deleted() {
    let mut s = Session::new(171_106);
    s.add_page_of_kind("curvyo.cnc", None).unwrap();
    let item = rect(&mut s);
    s.selection.set(&[item]);
    s.press_operation_kind("profile_outside", true).unwrap();
    let before = s.cnc_export().expect("exports").bytes;
    assert!(s.delete_machine("generic-grbl-router"));
    assert_eq!(s.cnc_export().expect("still exports").bytes, before);
    let picker = s.machine_picker_view().unwrap();
    assert_eq!(picker["state"], "missing", "Not in your machines");
    assert_eq!(picker["name"], "Generic GRBL router");
    assert_eq!(picker["profiles"], serde_json::json!([]));
}

#[test]
fn add_page_without_a_machine_of_its_kind_uses_the_predefined_default_and_keeps_the_list_empty() {
    let mut s = Session::new(171_107);
    for family in Family::ALL {
        for id in ids(&s, family) {
            s.delete_machine(&id);
        }
    }
    for (family, process, name) in [
        (Family::Laser, "curvyo.laser", "Generic laser"),
        (
            Family::Plotter,
            curvyo_cutter_core::PROCESS_ID,
            "Cricut Maker 3",
        ),
        (
            Family::Embroidery,
            curvyo_embroidery_core::PROCESS_ID,
            "W6 EU7",
        ),
        (
            Family::Cnc,
            curvyo_cnc_core::PROCESS_ID,
            "Generic GRBL router",
        ),
    ] {
        // The Add page group sends an empty machine when the kind's list is empty.
        s.add_page_of_kind(process, Some("")).unwrap();
        let picker = s.machine_picker_view().unwrap();
        assert_eq!(picker["name"], name, "{process}");
        assert_eq!(picker["state"], "missing", "{process}");
        assert!(
            rows(&s, family).is_empty(),
            "{process}: the list stays empty"
        );
    }
}
