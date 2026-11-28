//! Session tests of the Machines tab (ADR 0098 decisions 4 and 5, Frage 434 C).

use super::super::Session;

fn cnc() -> Session {
    let mut s = Session::new(98_101);
    s.add_page_of_kind("curvyo.cnc", None).unwrap();
    s
}

#[test]
fn every_enabled_family_has_a_section_the_pages_family_first() {
    let s = cnc();
    let view = s.machines_view().unwrap();
    let families: Vec<&str> = view.sections.iter().map(|s| s.family).collect();
    assert_eq!(families[0], "cnc");
    assert!(families.contains(&"laser") && families.contains(&"plotter"));
    assert!(view.sections[0].active);
    let builtin = &view.sections[0].rows[0];
    assert!(builtin.builtin);
    assert!(
        builtin
            .fields
            .iter()
            .all(|f| f.kind == super::FieldKind::Text),
        "a built-in shows plain lines"
    );
}

/// Frage 434 C: an edit of a machine a page uses as it was offers Update pages; Update is one
/// step that an undo returns; Keep leaves the page differing.
#[test]
fn an_edit_offers_to_update_the_pages_that_used_the_machine() {
    let mut s = cnc();
    let id = s
        .duplicate_machine("generic-grbl-router", [7; 16], 1)
        .unwrap();
    assert!(s.pick_cnc_profile(&id));
    assert!(s.machines_view().unwrap().follow.is_none());
    assert_eq!(s.set_machine_value(&id, "z_travel_mm", "80", 2), Ok(None));
    let follow = s.machines_view().unwrap().follow.unwrap();
    assert_eq!(follow.pages, 1);
    assert!(
        follow.sentence.starts_with("1 page uses "),
        "{}",
        follow.sentence
    );
    let page = s.active_cnc().unwrap().id;
    assert!(s.page_differs(super::Family::Cnc, page, &id));
    let steps = s.undo_len();
    assert!(s.follow_machine());
    assert_eq!(s.undo_len(), steps + 1, "one step");
    assert!(!s.page_differs(super::Family::Cnc, page, &id));
    assert!(s.machines_view().unwrap().follow.is_none());
    s.undo();
    assert!(
        s.page_differs(super::Family::Cnc, page, &id),
        "undo returns the page"
    );
    assert_eq!(s.set_machine_value(&id, "safe_height_mm", "4", 3), Ok(None));
    s.keep_machine_pages();
    assert!(s.machines_view().unwrap().follow.is_none());
    assert_eq!(
        s.set_machine_value(&id, "z_travel_mm", "0", 4),
        Err("Z travel is 1 to 1,000 mm.".to_owned())
    );
    assert_eq!(
        s.set_machine_value("generic-grbl-router", "z_travel_mm", "80", 5),
        Err(String::new()),
        "a built-in is not edited"
    );
}

#[test]
fn rename_and_delete_work_on_every_family() {
    let mut s = cnc();
    for builtin in [
        "generic-laser",
        "cricut-maker-3",
        "w6-eu7",
        "generic-grbl-router",
    ] {
        let id = s.duplicate_machine(builtin, [9; 16], 1).unwrap();
        assert!(s.rename_machine(&id, "Mine", 2), "{builtin}");
        assert_eq!(
            s.family_of_record(&id),
            s.family_of_record(builtin),
            "{builtin}"
        );
        assert!(s.delete_machine(&id), "{builtin}");
        assert!(s.family_of_record(&id).is_none(), "{builtin}");
        assert!(!s.delete_machine(builtin), "a built-in stays");
    }
}

/// ADR 0098 decision 4: the five built-in ids are distinct.
#[test]
fn the_builtin_ids_are_distinct() {
    let mut ids = vec![
        curvyo_laser_core::GENERIC_LASER_ID,
        curvyo_cutter_core::CRICUT_MAKER_3.id,
        curvyo_cutter_core::GENERIC_HPGL_CUTTER.id,
        curvyo_embroidery_core::W6_EU7.id,
        curvyo_cnc_core::GENERIC_GRBL_ROUTER.id,
    ];
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 5);
}

/// ADR 0098 R2, R3: the Machine group shows "differs" after a kept edit, "missing" once the
/// machine is deleted, and Save as machine puts the copy back into the library.
#[test]
fn the_machine_group_names_the_copys_state_against_the_library() {
    let mut s = cnc();
    let state = |s: &Session| s.machine_picker_view().unwrap()["state"].clone();
    assert_eq!(state(&s), serde_json::Value::Null);
    let id = s
        .duplicate_machine("generic-grbl-router", [3; 16], 1)
        .unwrap();
    assert!(s.pick_output_profile(&id));
    assert_eq!(
        s.set_machine_value(&id, "spindle_max_rpm", "18500", 2),
        Ok(None)
    );
    s.keep_machine_pages();
    assert_eq!(state(&s), "differs");
    assert!(s.reset_output_profile());
    assert_eq!(state(&s), serde_json::Value::Null);
    assert!(s.delete_machine(&id));
    assert_eq!(state(&s), "missing");
    assert!(s.save_output_profile([4; 16], 3).is_some());
    assert_eq!(state(&s), serde_json::Value::Null);
}

/// `0161` criterion 19 in the Machines tab: the connector address is a record field, and Send
/// shows on a page using the record; no Update offer, the copy does not hold it.
#[test]
fn the_connector_address_is_set_in_the_machines_tab() {
    let mut s = cnc();
    let id = s
        .duplicate_machine("generic-grbl-router", [5; 16], 1)
        .unwrap();
    assert!(s.pick_output_profile(&id));
    assert!(s.output_group_view().unwrap().send.is_none());
    assert_eq!(
        s.set_machine_value(&id, "connector", "lab:4242", 2),
        Ok(None)
    );
    assert!(s.machines_view().unwrap().follow.is_none());
    let send = s.output_group_view().unwrap().send.unwrap();
    assert_eq!(send.address, "lab:4242");
}

/// ADR 0098 decision 5: Update pages keeps the numbers an operation without its own settings
/// reads, as a page edit of the defaults does (`0150` fills).
#[test]
fn update_pages_keeps_the_numbers_of_operations_without_settings() {
    let mut s = Session::new(98_102);
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    let id = s.duplicate_machine("generic-laser", [6; 16], 1).unwrap();
    assert!(s.pick_output_profile(&id));
    let page = s.active_page();
    let a = s
        .document
        .create_rect(curvyo_document_core::RectBounds::from_corners(
            curvyo_document_core::Point::new(page.origin.x + 10.0, page.origin.y + 10.0),
            curvyo_document_core::Point::new(page.origin.x + 30.0, page.origin.y + 30.0),
        ));
    s.selection.set(&[a]);
    s.press_operation_kind("cut", false).unwrap();
    let line = |s: &Session| s.operations_view().unwrap().rows[0].numbers.clone();
    let before = line(&s);
    assert!(s.set_machine_value(&id, "default_power", "77", 2).is_ok());
    assert!(s.follow_machine());
    assert_eq!(line(&s), before, "the operation keeps its numbers");
}

/// UX unify 4.3: a matless (HPGL) plotter shows Width, Height and Origin first, its corners
/// the two the plotter knows; an edit is a step that offers to follow the page, whose size
/// then follows. A mat profile has no work area fields (the mat fixes them).
#[test]
fn a_matless_plotter_has_its_work_area_and_origin_in_the_body() {
    let mut s = Session::new(98_102);
    let hpgl = curvyo_cutter_core::GENERIC_HPGL_CUTTER.id;
    s.add_page_of_kind("curvyo.cutter", Some(hpgl)).unwrap();
    let id = s.duplicate_machine(hpgl, [8; 16], 1).unwrap();
    assert!(s.pick_plotter_profile(&id));
    let view = s.machines_view().unwrap();
    let row = view.sections[0].rows.iter().find(|r| r.id == id).unwrap();
    let keys: Vec<&str> = row.fields.iter().map(|f| f.key).collect();
    assert_eq!(&keys[..3], ["width", "height", "origin"], "{keys:?}");
    let origin = &row.fields[2];
    assert_eq!(origin.kind, super::FieldKind::Corner);
    assert_eq!(origin.value, "bottom_left");
    assert_eq!(
        origin.choices.as_deref(),
        Some(&["top_left", "bottom_left"][..])
    );
    let steps = s.undo_len();
    assert_eq!(s.set_machine_value(&id, "width", "500", 2), Ok(None));
    assert_eq!(s.undo_len(), steps + 1, "one step");
    assert!(s.follow_machine());
    let size = s.active_page().size;
    assert!((size.width.as_mm() - 500.0).abs() < 1e-6, "{size:?}");
    assert_eq!(
        s.set_machine_value(&id, "height", "5", 3),
        Err("Height is 10 to 10,000 mm.".to_owned())
    );
    assert_eq!(s.set_machine_value(&id, "origin", "top_left", 4), Ok(None));
    assert!(s.set_machine_value(&id, "origin", "top_right", 5).is_err());
    let cricut = s
        .duplicate_machine(curvyo_cutter_core::CRICUT_MAKER_3.id, [9; 16], 6)
        .unwrap();
    let view = s.machines_view().unwrap();
    let row = view.sections[0]
        .rows
        .iter()
        .find(|r| r.id == cricut)
        .unwrap();
    assert!(
        row.fields
            .iter()
            .all(|f| f.key != "width" && f.key != "origin")
    );
}

/// UX unify 4.5: several edits in a row share one offer; one Update pages takes them all in one
/// step "Update 1 page".
#[test]
fn the_offer_survives_a_second_edit_and_one_update_takes_both() {
    let mut s = cnc();
    let id = s
        .duplicate_machine("generic-grbl-router", [10; 16], 1)
        .unwrap();
    assert!(s.pick_cnc_profile(&id));
    let page = s.active_cnc().unwrap().id;
    assert_eq!(s.set_machine_value(&id, "z_travel_mm", "80", 2), Ok(None));
    assert_eq!(s.set_machine_value(&id, "safe_height_mm", "4", 3), Ok(None));
    let follow = s.machines_view().unwrap().follow.expect("the offer stays");
    assert_eq!(follow.pages, 1);
    let steps = s.undo_len();
    assert!(s.follow_machine());
    assert_eq!(s.undo_len(), steps + 1, "one step");
    assert!(
        !s.page_differs(super::Family::Cnc, page, &id),
        "both edits taken"
    );
}

/// `0161` CN10: the CNC work zero is fixed (stock front-left top), so a CNC body has no Origin.
#[test]
fn a_cnc_body_has_no_origin_corner() {
    let mut s = cnc();
    let id = s
        .duplicate_machine("generic-grbl-router", [11; 16], 1)
        .unwrap();
    let view = s.machines_view().unwrap();
    let row = view.sections[0].rows.iter().find(|r| r.id == id).unwrap();
    assert!(
        row.fields
            .iter()
            .all(|f| f.key != "origin" && f.kind != super::FieldKind::Corner)
    );
}
