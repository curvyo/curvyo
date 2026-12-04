//! Session tests of `specs/0159-cutting-plotter` slice 7: DXF for the Brother `ScanNCut` (criteria
//! 76 to 80).

use curvyo_cutter_core::BROTHER_SCANNCUT_SDX;
use curvyo_document_core::{NodeId, Point, RectBounds};
use serde_json::Value;

use super::super::Session;

const PLOTTER: &str = "curvyo.cutter";

fn scanncut(seed: u64) -> Session {
    let mut s = Session::new(seed);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind(PLOTTER, None).unwrap();
    assert!(s.pick_plotter_profile(BROTHER_SCANNCUT_SDX.id));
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

/// Criteria 76, 77, 80: the `ScanNCut` page offers Cut, Perforate and Draw, hides the numbers,
/// says "Set on the `ScanNCut`", unfolds only Perforate and has no time and no tool line.
#[test]
fn c77_a_dxf_page_hides_the_numbers_and_unfolds_only_perforate() {
    let mut s = scanncut(159_701);
    for (left, kind) in [(20.0, "cut"), (80.0, "perforate"), (140.0, "draw")] {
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
    assert_eq!(kinds, ["cut", "perforate", "draw"], "criterion 76");
    assert_eq!(v["profile"]["setsNumbers"], true);
    assert_eq!(v["profile"]["area"], "296.0 × 296.0 mm");
    assert_eq!(v["machineLine"], "Brother ScanNCut SDX · DXF");
    assert_eq!(v["fileType"], "DXF R12");
    assert_eq!(v["total"]["time"], Value::Null, "criterion 80");
    assert_eq!(v["toolLine"], Value::Null);
    let cut = row(&s, "Cut 1");
    assert_eq!(cut["line3"], "Set on the ScanNCut");
    assert_eq!(cut["unfolds"], true, "criterion 104: the Weeding group");
    assert!(
        cut["numbers"]["depthStrip"].is_null(),
        "criterion 108: no Depth on DXF"
    );
    assert_eq!(cut["numbers"]["material"], Value::Null);
    assert!(cut["numbers"]["strip"].is_null(), "no Blade strip");
    assert_eq!(row(&s, "Draw 1")["line3"], "Set on the ScanNCut");
    let perforate = row(&s, "Perforate 1");
    assert_eq!(perforate["unfolds"], true);
    assert!(perforate["line3"].as_str().unwrap().contains("mm cut"));
}

/// Criterion 77 (C37): a DXF page has no Materials tab, even with a material of the machine.
#[test]
fn c77_a_dxf_page_has_no_materials_tab() {
    let mut s = scanncut(159_702);
    s.add_cutter_material("Card", "", [7; 16]).unwrap();
    let tabs: Vec<&str> = s.panel_view().tabs.iter().map(|t| t.name).collect();
    assert!(!tabs.contains(&"materials"), "{tabs:?}");
    assert!(tabs.contains(&"operations") && tabs.contains(&"machines"));
    let a = square(&mut s, 20.0, 20.0, 30.0);
    press(&mut s, "cut", &[a]);
    assert_eq!(
        row(&s, "Cut 1")["numbers"]["material"],
        Value::Null,
        "no Material pick"
    );
}

/// Criterion 78: Export writes `.dxf` text of R12 at work-area scale, twice the same.
#[test]
fn c78_export_writes_the_dxf_of_the_page() {
    let mut s = scanncut(159_703);
    let a = square(&mut s, 10.0, 20.0, 30.0);
    press(&mut s, "cut", &[a]);
    let file = s.plotter_export().unwrap();
    assert_eq!(file.extension, "dxf");
    assert_eq!(file.file_type, "DXF R12");
    assert!(file.text.contains("$ACADVER\r\n  1\r\nAC1009"));
    // The square's top-left corner, 10 mm right, 20 mm down: Y 276 of 296.
    assert!(
        file.text.contains(" 10\r\n10.000\r\n 20\r\n276.000\r\n"),
        "{}",
        file.text
    );
    assert!(file.text.contains("  8\r\nCut_1\r\n"));
    assert_eq!(s.plotter_export().unwrap(), file, "byte-identical");
}
