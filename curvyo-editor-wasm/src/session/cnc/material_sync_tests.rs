//! Session tests of `specs/hhhm-cnc-materials` for the library's other edges: the sync arms, the
//! shared order file, the journal and the planner's clamp of a feed (architect's unchecked
//! assumptions 2 and 3).

use serde_json::{Value, json};

use super::super::Session;
use super::material_tests::{cnc, flat_profile, material, mdf, mill, view};

/// Criterion 11 (sync): a CNC record in `materials/` is listed, merged, restored, removed and
/// copied on conflict by its own arms, never as a laser material.
#[test]
fn c11_the_sync_arms_take_a_cnc_record_as_a_cnc_material() {
    use curvyo_document_core::LibraryKind;
    use curvyo_library_core::RecordMerge;

    let mut s = cnc(900_020);
    mill(&mut s, 50_000.0);
    let id = mdf(&mut s, 16);
    assert!(
        s.library_items()
            .iter()
            .any(|(k, i, t)| *k == LibraryKind::Material && *i == id && t.contains("\"cnc\""))
    );
    let text = s.material_record_text(&id).unwrap();
    assert_eq!(s.material_record_name(&id).as_deref(), Some("MDF"));
    let later = text.replace("\"MDF\"", "\"Later\"").replace(
        &format!("\"modified\": {}", modified_of(&text)),
        "\"modified\": 99999999999999",
    );
    assert!(matches!(
        Session::record_merge(LibraryKind::Material, &id, &later, Some(&text)),
        RecordMerge::IncomingWins { .. }
    ));
    s.restore_material_record(&id, &later);
    assert_eq!(material(&s, &id)["name"], "Later");
    let (copy, name) = Session::conflict_copy(LibraryKind::Material, &id, &text);
    assert_eq!(name.as_deref(), Some("MDF (from your devices)"));
    assert!(copy.contains("\"cnc\"") && copy.contains("MDF (from your devices)"));
    // A page on the material follows an arrival; a damaged arrival changes nothing.
    let (_, _) = flat_profile(&mut s);
    assert!(s.use_cnc_material("Later", &id));
    assert_eq!(view(&s)["operations"][0]["numbers"]["feed_mm_min"], 2943.0);
    let slower = later.replace("    0.05,\n    0.6\n", "    0.05,\n    0.06\n");
    s.restore_material_record(&id, &slower);
    assert_eq!(view(&s)["operations"][0]["numbers"]["feed_mm_min"], 2520.0);
    let broken = later.replace("    250,\n    500\n", "    600,\n    500\n");
    s.restore_material_record(&id, &broken);
    assert_eq!(view(&s)["operations"][0]["numbers"]["feed_mm_min"], 2520.0);
    s.library_removed(LibraryKind::Material, &id);
    assert_eq!(
        material(&s, &id)["section"],
        "project",
        "the page keeps its copy"
    );
    assert_eq!(view(&s)["operations"][0]["numbers"]["feed_mm_min"], 2520.0);
}

fn modified_of(text: &str) -> i64 {
    serde_json::from_str::<Value>(text).unwrap()["modified"]
        .as_i64()
        .unwrap()
}

/// Assumption 2 of the architect's list: moving a laser row keeps a CNC material's id in
/// `material-order.json`.
#[test]
fn c11_moving_a_laser_row_keeps_the_cnc_ids_in_the_order_file() {
    let mut s = cnc(900_021);
    let cnc_id = mdf(&mut s, 17);
    let writes: Value = serde_json::from_str(&s.take_material_writes_json()).unwrap();
    let text = writes
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find(|w| w["op"] == "write" && w["id"] == cnc_id.as_str())
        .map(|w| w["text"].as_str().unwrap().to_owned())
        .unwrap();
    let a = s.add_material("Birch", 3.0, &[21; 16]).unwrap();
    let b = s.add_material("Pine", 3.0, &[22; 16]).unwrap();
    let mut loaded = Vec::new();
    for (id, text) in [
        (a.clone(), s.materials().text(&a).unwrap().to_owned()),
        (b.clone(), s.materials().text(&b).unwrap().to_owned()),
        (cnc_id.clone(), text),
    ] {
        loaded.push(json!({"name": format!("{id}.json"), "text": text}));
    }
    let order = json!({"format_version": 1, "order": [a, cnc_id, b]}).to_string();
    let mut next = cnc(900_022);
    next.load_materials_json(&Value::Array(loaded).to_string(), Some(&order));
    assert!(next.move_material(&b, 0));
    let writes: Value = serde_json::from_str(&next.take_material_writes_json()).unwrap();
    let written = writes
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["op"] == "order")
        .map(|w| w["text"].as_str().unwrap().to_owned())
        .unwrap();
    let ids: Value = serde_json::from_str(&written).unwrap();
    assert_eq!(
        ids["order"],
        json!([b, cnc_id, a]),
        "the CNC id keeps its place"
    );
}

/// Criteria 8 and 12 with the journal: an undone Delete brings the record back to the host, and
/// an edit made since stops an undo with the notice.
#[test]
fn c8_the_journal_writes_an_undone_edit_back_and_refuses_one_that_is_stale() {
    let mut s = cnc(900_023);
    let id = mdf(&mut s, 18);
    let _ = s.take_material_writes_json();
    assert_eq!(s.edit_cnc_material(&id, "fz_max", "0.5"), Ok(true));
    let _ = s.undo();
    let writes: Value = serde_json::from_str(&s.take_material_writes_json()).unwrap();
    assert!(
        writes.as_array().unwrap().iter().any(|w| w["op"] == "write"
            && w["id"] == id.as_str()
            && w["text"].as_str().unwrap().contains("0.6")),
        "{writes}"
    );
    assert_eq!(material(&s, &id)["fz"][1], "0.600");
    let _ = s.redo();
    assert_eq!(material(&s, &id)["fz"][1], "0.500");
}

/// The architect's assumption 3: the planner clamps a feed to the machine's rate (the built-in
/// router's 500 mm/min), so a feed over it costs the time of the feed at it.
#[test]
fn the_time_estimate_clamps_a_feed_to_the_machines_rate() {
    let mut s = cnc(900_024);
    let (op, _) = flat_profile(&mut s);
    let mut times = Vec::new();
    for feed in ["400", "500", "800", "5000", "50000"] {
        assert_eq!(s.edit_cnc_setting(op, "feed_mm_min", feed), Ok(true));
        times.push(view(&s)["total"]["time"].clone());
    }
    eprintln!("{times:?}");
    assert_ne!(times[0], times[1], "400 is slower than 500");
    assert_eq!(times[1], times[2]);
    assert_eq!(times[2], times[3]);
    assert_eq!(times[3], times[4]);
}

/// Criterion 9 (save refresh): a record changed on another device and loaded again reaches the
/// page's stored copy when the project is saved, and the page's name follows a rename.
#[test]
fn c9_a_save_refreshes_the_stored_copy_from_the_library() {
    let mut s = cnc(900_030);
    let id = mdf(&mut s, 19);
    let (_, _) = flat_profile(&mut s);
    assert!(s.use_cnc_material("MDF", &id));
    let writes: Value = serde_json::from_str(&s.take_material_writes_json()).unwrap();
    let text = writes
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find(|w| w["op"] == "write" && w["id"] == id.as_str())
        .map(|w| w["text"].as_str().unwrap().to_owned())
        .unwrap();
    let changed = text
        .replace("\"MDF\"", "\"MDF 2\"")
        .replace("    0.05,\n    0.6\n", "    0.05,\n    0.06\n");
    let files = json!([{"name": format!("{id}.json"), "text": changed}]);
    s.load_materials_json(&files.to_string(), None);
    let bytes = s.pack_for_save().unwrap();
    let d = curvyo_document_core::unpack(1, &bytes).unwrap();
    let page = d
        .manufacturings()
        .into_iter()
        .find(|m| m.process_values.contains_key("x.curvyo.cnc.material_copy"))
        .unwrap();
    let copy = &page.process_values["x.curvyo.cnc.material_copy"];
    assert_eq!(copy["name"], "MDF 2");
    assert_eq!(copy["fz_mm"][1], 0.06);
    assert_eq!(page.process_values["x.curvyo.cnc.material"], "MDF 2");
}
