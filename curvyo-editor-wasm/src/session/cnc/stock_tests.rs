//! Session tests of `specs/0161-cnc-output` slice 11 (criteria 124 to 129): the Stock switch and
//! its fields, the board, the Depth limit and its block check, the cut outside the stock, the map
//! from the stock and the unchanged G-code.

use curvyo_document_core::{Direction, NodeId, Point, RectBounds};
use serde_json::Value;

use super::super::Session;

/// A CNC page (300 x 300 mm work area, Z travel 60 mm) with a 50 x 30 mm rectangle cut outside
/// `depth` mm deep by the 3.175 mm end mill.
fn page(depth: &str) -> (Session, NodeId) {
    let mut s = Session::new(161_111);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind("curvyo.cnc", None).unwrap();
    let o = s.active_cnc().unwrap().page.origin;
    let a = s.document.create_rect(RectBounds::from_corners(
        Point::new(o.x + 20.0, o.y + 200.0),
        Point::new(o.x + 70.0, o.y + 230.0),
    ));
    s.selection.set(&[a]);
    let op = s.press_cnc_profile("outside", false).unwrap();
    s.selection.set(&[]);
    assert_eq!(s.edit_cnc_setting(op, "depth_mm", depth), Ok(true));
    (s, op)
}

fn stock(s: &Session) -> Value {
    s.cnc_stock_view().unwrap()
}

fn field(s: &Session, key: &str) -> f64 {
    stock(s)["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["key"] == key)
        .unwrap()["value"]
        .as_f64()
        .unwrap()
}

fn checks(s: &Session) -> Vec<String> {
    let view: Value = serde_json::from_str(&s.cnc_view_json()).unwrap();
    view["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            format!(
                "{}: {}",
                c["severity"].as_str().unwrap(),
                c["text"].as_str().unwrap()
            )
        })
        .collect()
}

fn export_allowed(s: &Session) -> bool {
    let view: Value = serde_json::from_str(&s.cnc_view_json()).unwrap();
    view["exportAllowed"].as_bool().unwrap()
}

fn tick(s: &Session) {
    let mut n = 0;
    while s.job_pending() {
        s.advance_job();
        n += 1;
        assert!(n < 1_000);
    }
}

#[test]
fn c124_the_stock_switch_its_fields_and_the_values_kept_while_off() {
    let (mut s, _) = page("3");
    assert_eq!(stock(&s)["on"], false);
    assert!(s.set_cnc_stock(true));
    assert_eq!(
        s.history_target_name(Direction::Undo).as_deref(),
        Some("Stock")
    );
    assert_eq!(stock(&s)["on"], true);
    assert_eq!(
        [
            field(&s, "width"),
            field(&s, "length"),
            field(&s, "thickness"),
            field(&s, "into_bed")
        ],
        [200.0, 150.0, 10.0, 0.3]
    );
    assert_eq!(
        s.edit_cnc_stock("x", "150"),
        Err("X is 0 to 100 mm.".to_owned())
    );
    assert_eq!(s.edit_cnc_stock("thickness", "12"), Ok(true));
    assert_eq!(
        s.history_target_name(Direction::Undo).as_deref(),
        Some("Edit stock")
    );
    // Off hides the fields and keeps the values for the session (UX N53).
    assert!(s.set_cnc_stock(false));
    assert_eq!(stock(&s)["fields"], serde_json::json!([]));
    assert!(s.set_cnc_stock(true));
    assert_eq!(field(&s, "thickness"), 12.0);
    // The machine group carries the block.
    let picker: Value = serde_json::from_str(&s.machine_picker_json()).unwrap();
    assert_eq!(picker["cncStock"]["on"], true);
}

#[test]
fn c125_the_board_is_drawn_labelled_and_no_fixture() {
    let (mut s, _) = page("3");
    let pages = s.shown_pages();
    let index = pages
        .iter()
        .position(|p| p.id == s.active_cnc().unwrap().page.id)
        .unwrap();
    let drawn = |s: &Session| {
        let mut grids = Vec::new();
        s.add_fixture_lists(&pages, &mut grids);
        grids.get(index).map_or(0, |g| g.triangles.len())
    };
    let without = drawn(&s);
    assert!(s.set_cnc_stock(true));
    assert!(drawn(&s) > without, "the board lies in the page's layer");
    let labels = s.fixture_labels();
    let label = labels
        .iter()
        .find(|l| l.kind == "stock")
        .expect("the label");
    assert_eq!(label.text, "Stock · 10 mm");
    assert!(s.set_cnc_material("Plywood"));
    assert!(
        s.fixture_labels()
            .iter()
            .any(|l| l.text == "Plywood · 10 mm")
    );
    assert!(
        s.active_output_page().unwrap().fixtures.is_empty(),
        "not a fixture"
    );
    assert_eq!(s.cnc_stock_snap_points().len(), 5);
}

#[test]
fn c126_depth_is_limited_and_a_deeper_stored_depth_blocks() {
    let (mut s, op) = page("12");
    assert!(export_allowed(&s));
    assert!(s.set_cnc_stock(true));
    assert!(checks(&s).contains(&"block: Profile 1 cuts 2.0 mm into the bed.".to_owned()));
    assert!(!export_allowed(&s));
    assert_eq!(
        s.edit_cnc_setting(op, "depth_mm", "11"),
        Err("Depth is 0.1 to 10.3 mm.".to_owned())
    );
    assert_eq!(s.edit_cnc_setting(op, "depth_mm", "10.3"), Ok(true));
    assert!(export_allowed(&s));
    // A thinner stock brings the check back; the stored Depth is kept.
    assert_eq!(s.edit_cnc_stock("thickness", "8"), Ok(true));
    assert!(checks(&s).contains(&"block: Profile 1 cuts 2.3 mm into the bed.".to_owned()));
}

#[test]
fn c127_a_cut_outside_the_stock_only_warns() {
    let (mut s, _) = page("3");
    assert!(s.set_cnc_stock(true));
    let outside = "warn: Profile 1 cuts outside the stock.".to_owned();
    assert!(!checks(&s).contains(&outside));
    // The rectangle lies 70 to 100 mm from the front; a stock 80 mm long leaves its top out.
    assert_eq!(s.edit_cnc_stock("length", "80"), Ok(true));
    assert!(checks(&s).contains(&outside));
    assert!(export_allowed(&s));
}

#[test]
fn c128_the_map_starts_from_the_stock_and_warns_a_cut_into_the_bed() {
    let (mut s, _) = page("10.3");
    tick(&s);
    let bed = |s: &Session| {
        checks(s)
            .iter()
            .any(|c| c.starts_with("warn: Cut into the bed at line "))
    };
    assert!(!bed(&s), "without stock there is no bed");
    assert!(s.set_cnc_stock(true));
    assert!(s.job_pending(), "a stock change builds the map again");
    tick(&s);
    assert!(
        !bed(&s),
        "a through-cut within Into the bed does not warn (CN48)"
    );
    assert_eq!(s.edit_cnc_stock("into_bed", "0"), Ok(true));
    assert!(s.job_pending(), "Into the bed builds the map again");
    tick(&s);
    assert!(bed(&s), "past Into the bed the cut warns");
    let view = s.held_cnc_job(&s.active_cnc().unwrap());
    let off_stock = s
        .with_cnc_map(&view, |map, _, _| map.z_at(250.0, 250.0))
        .unwrap();
    assert_eq!(off_stock, None, "no material off the stock");
}

#[test]
fn c129_the_gcode_is_the_same_with_stock_on_and_off() {
    let (mut s, _) = page("3");
    let off = s.export_job("Parts.curvyo").unwrap().bytes;
    assert!(s.set_cnc_stock(true));
    assert_eq!(s.export_job("Parts.curvyo").unwrap().bytes, off);
}
