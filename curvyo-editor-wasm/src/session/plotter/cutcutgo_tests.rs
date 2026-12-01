//! Session tests of `specs/0159-cutting-plotter` slice 8: `CutcutGo` (criteria 84 to 88).

use curvyo_cutter_core::CRICUT_MAKER_CUTCUTGO;
use curvyo_document_core::{NodeId, Point, RectBounds};
use serde_json::Value;

use super::super::Session;

const PLOTTER: &str = "curvyo.cutter";

fn cutcutgo(seed: u64) -> Session {
    let mut s = Session::new(seed);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind(PLOTTER, None).unwrap();
    assert!(s.pick_plotter_profile(CRICUT_MAKER_CUTCUTGO.id));
    s
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.plotter_view_json()).unwrap()
}

fn square(s: &mut Session, left: f64, top: f64, size: f64) -> NodeId {
    let at = s.active_plotter().unwrap().page.origin;
    s.document.create_rect(RectBounds::from_corners(
        Point::new(at.x + left, at.y + top),
        Point::new(at.x + left + size, at.y + top + size),
    ))
}

fn press(s: &mut Session, kind: &str, items: &[NodeId]) {
    s.selection.set(items);
    s.press_plotter_kind(kind, false).unwrap();
    s.selection.set(&[]);
}

fn row(s: &Session, name: &str) -> Value {
    view(s)["operations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == name)
        .unwrap()
        .clone()
}

/// The fields of plotter machine `id` in the Machines tab, as (key, value).
fn fields(s: &Session, id: &str) -> Vec<(String, String)> {
    let view = s.machines_view();
    let section = view
        .sections
        .iter()
        .find(|x| x.family == "plotter")
        .unwrap();
    let row = section.rows.iter().find(|r| r.id == id).unwrap();
    row.fields
        .iter()
        .map(|f| (f.key.to_owned(), f.value.clone()))
        .collect()
}

/// Criteria 84, 85, 88: Cut, Perforate, Score and Draw; Speed and Passes shown, Pressure not;
/// the clamps line; no Test cut tool; Export `.nc` of "`CutcutGo` G-code".
#[test]
fn c85_a_cutcutgo_page_hides_pressure_and_loads_its_clamps() {
    let mut s = cutcutgo(159_801);
    for (left, kind) in [(20.0, "draw"), (80.0, "cut")] {
        let item = square(&mut s, left, 20.0, 30.0);
        press(&mut s, kind, &[item]);
    }
    let v = view(&s);
    let kinds: Vec<&str> = v["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["cut", "perforate", "score", "draw"]);
    assert_eq!(v["profile"]["setsNumbers"], false);
    assert_eq!(v["machineLine"], "Cricut Maker (CutcutGo) · CutcutGo");
    assert_eq!(v["fileType"], "CutcutGo G-code");
    assert_eq!(v["toolLine"], "Load: pen in clamp A, blade in clamp B.");
    assert!(v["total"]["time"].is_string(), "Speed is known");
    let cut = row(&s, "Cut 1");
    assert_eq!(cut["numbers"]["pressure"], Value::Null);
    assert_eq!(cut["line3"], "25 mm/s, 1 ×");
    assert!(!s.test_cut_tool_available(), "C41");
    let file = s.plotter_export().unwrap();
    assert_eq!((file.extension, file.file_type), ("nc", "CutcutGo G-code"));
    assert!(file.text.contains("\nT0\n") && file.text.contains("\nT1\n"));
    assert!(file.text.ends_with("G0 X0 Y0\nM30\n"));
    assert_eq!(s.plotter_export().unwrap(), file, "byte-identical");
}

/// Criterion 84 (UX 24.1): an own `CutcutGo` machine has Tool up Z, Tool down Z, Z feed and Left
/// margin, each one step; Tool down Z must stay below Tool up Z, the margin 0 to 100 mm.
#[test]
fn c84_an_own_cutcutgo_machine_edits_its_z_and_margin_fields() {
    let mut s = cutcutgo(159_802);
    let builtin = fields(&s, CRICUT_MAKER_CUTCUTGO.id);
    let value = |f: &[(String, String)], k: &str| {
        f.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone())
    };
    assert_eq!(value(&builtin, "tool_down_z").as_deref(), Some("-10"));
    assert_eq!(value(&builtin, "left_margin").as_deref(), Some("40"));
    assert_eq!(value(&builtin, "default_pressure"), None, "C39");
    let id = s
        .duplicate_machine(CRICUT_MAKER_CUTCUTGO.id, [8; 16], 1)
        .unwrap();
    let steps = s.undo_len();
    assert!(s.set_machine_value(&id, "left_margin", "25.5", 2).is_ok());
    assert_eq!(s.undo_len(), steps + 1, "one step");
    assert_eq!(
        value(&fields(&s, &id), "left_margin").as_deref(),
        Some("25.5")
    );
    assert_eq!(
        s.set_machine_value(&id, "left_margin", "101", 3),
        Err("Left margin is 0 to 100 mm.".to_owned())
    );
    assert_eq!(
        s.set_machine_value(&id, "tool_down_z", "1", 4),
        Err("Tool down Z is below Tool up Z.".to_owned())
    );
    assert!(s.set_machine_value(&id, "z_feed", "20", 5).is_ok());
    assert!(s.set_machine_value(&id, "tool_up_z", "2", 6).is_ok());
    assert_eq!(value(&fields(&s, &id), "tool_up_z").as_deref(), Some("2"));
}
