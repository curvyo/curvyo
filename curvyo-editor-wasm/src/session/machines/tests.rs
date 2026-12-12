//! Session tests of the Machines tab (ADR 0098 decisions 4 and 5, Frage 434 C).

use super::super::Session;

fn cnc() -> Session {
    let mut s = Session::new(98_101);
    s.add_page_of_kind("curvyo.cnc", None).unwrap();
    s
}

/// Customer revision 2026-11-28: on a Drawing page the Machines tab is there with every enabled
/// family, none unfolded, and its edits work as on an output page.
#[test]
fn a_drawing_page_has_the_machines_tab_with_every_family() {
    let mut s = Session::new(98_100);
    assert!(s.press_panel_tab("machines"));
    let view = s.machines_view();
    let families: Vec<&str> = view.sections.iter().map(|s| s.family).collect();
    for family in ["laser", "plotter", "embroidery", "cnc"] {
        assert!(families.contains(&family), "{family} in {families:?}");
    }
    assert!(view.sections.iter().all(|s| !s.active));
    let id = s
        .duplicate_machine(curvyo_cnc_core::DEFAULT_BUILTIN.id, [4; 16], 1)
        .unwrap();
    assert_eq!(s.set_machine_value(&id, "z_travel_mm", "80", 2), Ok(None));
    assert_eq!(
        s.manufacturing
            .cnc
            .find(&id)
            .unwrap()
            .values
            .z_travel
            .as_mm(),
        80.0
    );
}

#[test]
fn every_enabled_family_has_a_section_the_pages_family_first() {
    let s = cnc();
    let view = s.machines_view();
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
    assert!(s.machines_view().follow.is_none());
    assert_eq!(s.set_machine_value(&id, "z_travel_mm", "80", 2), Ok(None));
    let follow = s.machines_view().follow.unwrap();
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
    assert!(s.machines_view().follow.is_none());
    s.undo();
    assert!(
        s.page_differs(super::Family::Cnc, page, &id),
        "undo returns the page"
    );
    assert_eq!(s.set_machine_value(&id, "safe_height_mm", "4", 3), Ok(None));
    s.keep_machine_pages();
    assert!(s.machines_view().follow.is_none());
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
        // `specs/0171` criterion 2: a built-in is deleted for good, once.
        assert!(s.delete_machine(builtin), "{builtin}");
        assert!(s.family_of_record(builtin).is_none(), "{builtin}");
        assert!(!s.delete_machine(builtin), "{builtin}: gone");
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
    assert!(s.machines_view().follow.is_none());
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

/// UX unify 4.3 with the lead decision of 2026-11-28: a plotter's body has its Origin (the two
/// corners the plotter knows) and its named work areas; adding, renaming, resizing and deleting
/// an area is one undo step each, and the page follows its own area on Update pages.
#[test]
fn a_plotter_edits_its_work_areas_in_the_machines_tab_one_step_each() {
    let mut s = Session::new(98_102);
    let hpgl = curvyo_cutter_core::GENERIC_HPGL_CUTTER.id;
    s.add_page_of_kind("curvyo.cutter", Some(hpgl)).unwrap();
    let id = s.duplicate_machine(hpgl, [8; 16], 1).unwrap();
    assert!(s.pick_plotter_profile(&id));
    let row = |s: &Session| {
        s.machines_view().sections[0]
            .rows
            .iter()
            .find(|r| r.id == id)
            .unwrap()
            .clone()
    };
    let origin = &row(&s).fields[0];
    assert_eq!(origin.kind, super::FieldKind::Corner);
    assert_eq!(origin.value, "bottom_left");
    assert_eq!(
        origin.choices.as_deref(),
        Some(&["top_left", "bottom_left"][..])
    );
    let areas = |s: &Session| row(s).work_areas.unwrap();
    assert_eq!(areas(&s).len(), 1);
    assert_eq!(areas(&s)[0].width, "600");
    let steps = s.undo_len();
    assert_eq!(s.set_machine_value(&id, "area.0.width", "500", 2), Ok(None));
    assert_eq!(s.undo_len(), steps + 1, "one step");
    assert!(s.follow_machine());
    let size = s.active_page().size;
    assert!((size.width.as_mm() - 500.0).abs() < 1e-6, "{size:?}");
    assert_eq!(
        s.set_machine_value(&id, "area.0.height", "5", 3),
        Err("Height is 10 to 10,000 mm.".to_owned())
    );
    assert_eq!(
        s.set_machine_value(&id, "area.0.delete", "", 3),
        Err("A machine keeps at least one work area.".to_owned())
    );
    let steps = s.undo_len();
    assert_eq!(s.set_machine_value(&id, "area_add", "", 4), Ok(None));
    assert_eq!(s.set_machine_value(&id, "area.1.name", "Roll", 5), Ok(None));
    assert_eq!(s.undo_len(), steps + 2, "add and rename, one step each");
    let names: Vec<String> = areas(&s).iter().map(|a| a.name.clone()).collect();
    assert_eq!(names, ["Work area", "Roll"]);
    assert_eq!(areas(&s)[1].width, "500", "a copy of the last area");
    assert_eq!(
        s.set_machine_value(&id, "area.1.name", " ", 6),
        Err("A name is 1 to 60 characters.".to_owned())
    );
    assert_eq!(s.set_machine_value(&id, "area.0.delete", "", 7), Ok(None));
    assert_eq!(areas(&s).len(), 1);
    s.undo();
    assert_eq!(areas(&s).len(), 2, "undo brings the area back");
    assert_eq!(s.set_machine_value(&id, "origin", "top_left", 8), Ok(None));
    assert!(s.set_machine_value(&id, "origin", "top_right", 9).is_err());
    assert_eq!(
        s.set_machine_value(&id, "width", "500", 10),
        Err(String::new())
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
    let follow = s.machines_view().follow.expect("the offer stays");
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
    let view = s.machines_view();
    let row = view.sections[0].rows.iter().find(|r| r.id == id).unwrap();
    assert!(
        row.fields
            .iter()
            .all(|f| f.key != "origin" && f.kind != super::FieldKind::Corner)
    );
}

/// Customer 2026-11-29: a machine row's Add page adds an output page of that machine in one
/// step; every section names the process its pages are added with.
#[test]
fn a_rows_add_page_adds_a_page_of_that_machine_in_one_step() {
    let mut s = Session::new(98_140);
    for (seed, family) in (7_u8..).zip(["laser", "plotter", "embroidery", "cnc"]) {
        let view = s.machines_view();
        let section = view.sections.iter().find(|x| x.family == family).unwrap();
        let builtin = section.rows[0].id.clone();
        let process = section.process;
        assert!(
            s.add_page_of_kind(process, Some(&builtin)).is_some(),
            "{family}"
        );
        assert_eq!(
            s.machine_picker_view().unwrap()["id"],
            builtin.as_str(),
            "{family}: the built-in row"
        );
        let id = s.duplicate_machine(&builtin, [seed; 16], 1).unwrap();
        s.rename_machine(&id, &format!("Mine {family}"), 2);
        let steps = s.undo_len();
        assert!(s.add_page_of_kind(process, Some(&id)).is_some(), "{family}");
        assert_eq!(s.undo_len(), steps + 1, "{family}: one step");
        assert_eq!(
            s.machine_picker_view().unwrap()["id"],
            id.as_str(),
            "{family}"
        );
        assert_eq!(
            s.machine_picker_view().unwrap()["state"],
            serde_json::Value::Null,
            "{family}"
        );
    }
}

/// `specs/0159` criterion 69, UX 22.1: an own GPGL machine has the Carriages strip, a built-in
/// the plain line; picking 1 is one step and the page's rows lose their Carriage pick.
#[test]
fn an_own_gpgl_machine_sets_its_carriages_in_one_step() {
    let mut s = Session::new(98_169);
    let cameo = curvyo_cutter_core::SILHOUETTE_CAMEO_4.id;
    s.add_page_of_kind("curvyo.cutter", Some(cameo)).unwrap();
    let field = |s: &Session, id: &str| {
        s.machines_view().sections[0]
            .rows
            .iter()
            .find(|r| r.id == id)
            .unwrap()
            .fields
            .iter()
            .find(|f| f.key == "carriages")
            .unwrap()
            .clone()
    };
    let builtin = field(&s, cameo);
    assert_eq!(
        (builtin.kind, builtin.value.as_str()),
        (super::FieldKind::Text, "2")
    );
    let id = s.duplicate_machine(cameo, [9; 16], 1).unwrap();
    assert!(s.pick_plotter_profile(&id));
    let own = field(&s, &id);
    assert_eq!(own.kind, super::FieldKind::Strip);
    assert_eq!(own.choices.as_deref(), Some(&["1", "2"][..]));
    let steps = s.undo_len();
    assert_eq!(s.set_machine_value(&id, "carriages", "1", 2), Ok(None));
    assert_eq!(s.undo_len(), steps + 1, "one step");
    assert_eq!(field(&s, &id).value, "1");
    assert!(s.set_machine_value(&id, "carriages", "3", 3).is_err());
}

/// Lead decision 2026-12-01: the Cameo 5's Cut carriage is not stored, so a page on an own copy
/// of it does not read as differing from its machine.
#[test]
fn an_own_cameo_5_page_does_not_differ_from_its_machine() {
    let mut s = Session::new(98_170);
    s.add_page_of_kind("curvyo.cutter", None).unwrap();
    let id = s
        .duplicate_machine(curvyo_cutter_core::SILHOUETTE_CAMEO_5.id, [8; 16], 1)
        .unwrap();
    assert!(s.pick_plotter_profile(&id));
    let state = |s: &Session| s.machine_picker_view().unwrap()["state"].clone();
    assert_eq!(state(&s), serde_json::Value::Null);
    assert_eq!(s.set_machine_value(&id, "max_speed", "350", 2), Ok(None));
    s.follow_machine();
    assert_eq!(state(&s), serde_json::Value::Null);
}

/// `specs/zxzg-machine-maintenance` criterion 28: since slice 3 every family's maker machines keep
/// maintenance tasks, not the laser's alone.
#[test]
fn zxzg_28_every_family_has_the_maintenance_section() {
    let mut s = Session::new(98_102);
    assert!(s.press_panel_tab("machines"));
    let view = s.machines_view();
    for family in ["laser", "plotter", "embroidery", "cnc"] {
        let section = view.sections.iter().find(|s| s.family == family).unwrap();
        assert!(section.maintenance, "{family}");
    }
}
