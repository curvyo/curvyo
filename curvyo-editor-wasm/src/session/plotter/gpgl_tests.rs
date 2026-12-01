//! Session tests of `specs/0159-cutting-plotter` slice 6: GPGL machines (criteria 67 to 72).

use curvyo_cutter_core::{GRAPHTEC_CE6000_60_PLUS, SILHOUETTE_CAMEO_4};
use curvyo_document_core::{Direction, NodeId, Point, RectBounds};
use serde_json::Value;

use super::super::Session;

const PLOTTER: &str = "curvyo.cutter";

fn plotter(seed: u64, machine: &str) -> Session {
    let mut s = Session::new(seed);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind(PLOTTER, None).unwrap();
    assert!(s.pick_plotter_profile(machine));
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

fn press(s: &mut Session, kind: &str, items: &[NodeId]) -> NodeId {
    s.selection.set(items);
    let id = s.press_plotter_kind(kind, false).unwrap();
    s.selection.set(&[]);
    id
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

#[test]
fn c67_the_profile_pick_lists_the_four_gpgl_machines() {
    let s = plotter(159_601, SILHOUETTE_CAMEO_4.id);
    let names: Vec<String> = view(&s)["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        names,
        [
            "Cricut Maker 3",
            "Generic HPGL cutter",
            "Silhouette Cameo 4",
            "Silhouette Cameo 5",
            "Silhouette Portrait 3",
            "Graphtec CE6000-60 Plus",
            "Brother ScanNCut SDX",
            "Cricut Maker (CutcutGo)"
        ]
    );
    assert_eq!(view(&s)["profile"]["area"], "304.8 × 304.8 mm");
    assert_eq!(view(&s)["machineLine"], "Silhouette Cameo 4 · GPGL");
}

#[test]
fn c68_a_gpgl_page_behaves_as_an_hpgl_page() {
    let s = plotter(159_602, SILHOUETTE_CAMEO_4.id);
    let v = view(&s);
    assert_eq!(v["profile"]["setsNumbers"], false);
    let kinds: Vec<&str> = v["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["cut", "perforate", "score", "draw"]);
    assert!(s.test_cut_tool_available(), "criterion 61 on GPGL");
}

#[test]
fn c69_two_carriages_pick_load_and_change() {
    let mut s = plotter(159_603, SILHOUETTE_CAMEO_4.id);
    let a = square(&mut s, 10.0, 10.0, 20.0);
    let b = square(&mut s, 50.0, 10.0, 20.0);
    press(&mut s, "cut", &[a]);
    let draw = press(&mut s, "draw", &[b]);
    let cut = row(&s, "Cut 1");
    assert_eq!(cut["numbers"]["carriage"]["value"], "tool_1");
    assert_eq!(cut["line3"], "Tool 1 · 40 %, 200 mm/s, 1 ×");
    assert_eq!(cut["numbers"]["writes"], "Force 14 · speed 7");
    assert_eq!(row(&s, "Draw 1")["line3"], "Tool 2 · 40 %, 200 mm/s");
    // Draw runs before Cut by default (criterion 9): the pen and the blade load at the start.
    assert_eq!(
        view(&s)["toolLine"],
        "Load: blade in Tool 1, pen in Tool 2."
    );
    let steps = s.undo_len();
    assert_eq!(s.edit_plotter_setting(draw, "carriage", "tool_1"), Ok(true));
    assert_eq!(s.undo_len(), steps + 1);
    assert_eq!(
        s.history_target_name(Direction::Undo).unwrap_or_default(),
        "Edit settings"
    );
    assert_eq!(row(&s, "Draw 1")["numbers"]["carriage"]["value"], "tool_1");
    assert!(
        view(&s)["total"]["lengths"]
            .as_str()
            .unwrap()
            .ends_with(" · 1 tool change"),
        "{}",
        view(&s)["total"]
    );
    let gpgl = s.plotter_export().unwrap();
    assert_eq!(
        (gpgl.file_type, gpgl.extension),
        ("Silhouette GPGL", "gpgl")
    );
    assert!(!gpgl.text.contains("J2"), "both in Tool 1");
}

#[test]
fn c69_a_one_carriage_page_has_no_pick() {
    let mut s = plotter(159_604, GRAPHTEC_CE6000_60_PLUS.id);
    let a = square(&mut s, 10.0, 10.0, 20.0);
    let draw = press(&mut s, "draw", &[a]);
    let draw_row = row(&s, "Draw 1");
    assert_eq!(draw_row["numbers"]["carriage"], Value::Null);
    assert_eq!(draw_row["line3"], "40 %, 200 mm/s");
    assert_eq!(view(&s)["toolLine"], Value::Null);
    assert!(s.edit_plotter_setting(draw, "carriage", "tool_2").is_err());
    let gpgl = s.plotter_export().unwrap();
    assert_eq!(gpgl.file_type, "Graphtec GPGL");
    assert!(gpgl.text.contains("\u{3}J1\u{3}"));
}
