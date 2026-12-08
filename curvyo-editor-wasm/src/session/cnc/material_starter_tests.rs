//! Session tests of `specs/hhhm-cnc-materials` criterion 3: the nine starters in the Materials group
//! and the Material pick, read-only, never written, Duplicate makes an own copy.

use serde_json::Value;

use super::material_tests::{cnc, flat_profile, material, mill, undo_name, view};

const ORDER: [&str; 9] = [
    "builtin-softwood",
    "builtin-hardwood",
    "builtin-mdf",
    "builtin-plywood",
    "builtin-acrylic",
    "builtin-brass",
    "builtin-copper",
    "builtin-steel",
    "builtin-stainless",
];

/// Criterion 3: the Materials group lists the nine starters first in the customer's order with their
/// ranges, notes and source line, and no mark of an estimate anywhere.
#[test]
fn c3_the_group_lists_the_nine_starters_first_with_ranges_notes_and_source() {
    let s = cnc(900_040);
    let rows = view(&s)["materials"].as_array().unwrap().clone();
    let ids: Vec<&str> = rows.iter().map(|m| m["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ORDER, "no own materials yet");
    assert!(rows.iter().all(|m| m["section"] == "starter"));
    assert!(
        rows.iter()
            .all(|m| m["source"] == "customer's table book, 2026-12-08")
    );
    let mdf = material(&s, "builtin-mdf");
    assert_eq!(mdf["name"], "MDF / HDF");
    assert_eq!(mdf["line2"], "250–500 m/min · 0.050–0.600 mm");
    assert_eq!(
        mdf["result"], "= 12,000 rpm, 500 mm/min for Flat 3.175 mm",
        "on the built-in router"
    );
    let acrylic = material(&s, "builtin-acrylic");
    assert!(
        acrylic["note"]
            .as_str()
            .unwrap()
            .starts_with("best with a single-flute cutter")
    );
    let text = serde_json::to_string(&rows).unwrap().to_lowercase();
    for word in ["estimate", "starting point", "scrap"] {
        assert!(!text.contains(word), "{word}");
    }
}

/// Criterion 3: a starter is read-only (no rename, edit, delete), is never written or synced, and
/// Duplicate makes an own editable "<name> copy".
#[test]
fn c3_a_starter_is_read_only_never_written_and_duplicate_makes_an_own_copy() {
    let mut s = cnc(900_041);
    assert!(s.rename_cnc_material("builtin-mdf", "X").is_err());
    assert!(
        s.edit_cnc_material("builtin-mdf", "cutting_min", "100")
            .is_err()
    );
    assert!(!s.remove_cnc_material("builtin-mdf"));
    assert!(
        s.manufacturing.cnc.materials.texts().is_empty(),
        "never written"
    );
    let copy = s.duplicate_cnc_material("builtin-mdf", [3; 16]).unwrap();
    assert_eq!(undo_name(&mut s), "Duplicate material");
    let row = material(&s, &copy);
    assert_eq!(
        (row["name"].as_str(), row["section"].as_str()),
        (Some("MDF / HDF copy"), Some("own"))
    );
    assert_eq!(s.edit_cnc_material(&copy, "cutting_min", "260"), Ok(true));
    assert_eq!(
        s.manufacturing.cnc.materials.texts().len(),
        1,
        "only the copy is a record"
    );
    assert_eq!(
        material(&s, "builtin-mdf")["line2"],
        "250–500 m/min · 0.050–0.600 mm"
    );
}

/// Criterion 3: the pick lists the starters after Default; a page on a starter runs its calculated
/// numbers; an own material of the same name beats the starter in the pick.
#[test]
fn c3_the_pick_offers_the_starters_and_a_makers_own_record_of_the_name_beats_one() {
    let mut s = cnc(900_042);
    mill(&mut s, 50_000.0);
    let picker: Value = serde_json::from_str(&s.machine_picker_json()).unwrap();
    let options = picker["cncMaterials"]["options"]
        .as_array()
        .unwrap()
        .clone();
    let keys: Vec<&str> = options.iter().map(|o| o["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ORDER);
    let (_, _) = flat_profile(&mut s);
    assert!(s.use_cnc_material("MDF / HDF", "builtin-mdf"));
    assert_eq!(view(&s)["operations"][0]["numbers"]["feed_mm_min"], 2_943.0);
    assert!(
        view(&s)["materials"]
            .as_array()
            .unwrap()
            .iter()
            .all(|m| m["section"] != "project"),
        "a starter is found live, never 'In this project'"
    );
    let picker: Value = serde_json::from_str(&s.machine_picker_json()).unwrap();
    assert_eq!(picker["cncMaterials"]["valueKey"], "builtin-mdf");
    // An own "MDF / HDF" takes the starter's place in the pick.
    let own = s.duplicate_cnc_material("builtin-mdf", [5; 16]).unwrap();
    assert_eq!(s.rename_cnc_material(&own, "MDF / HDF"), Ok(true));
    let picker: Value = serde_json::from_str(&s.machine_picker_json()).unwrap();
    let keys: Vec<String> = picker["cncMaterials"]["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["key"].as_str().unwrap().to_owned())
        .collect();
    assert!(
        keys.contains(&own) && !keys.iter().any(|k| k == "builtin-mdf"),
        "{keys:?}"
    );
    assert!(keys.iter().any(|k| k == "builtin-plywood"));
}
