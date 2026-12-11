//! Session tests of `specs/bn46-cnc-flat-and-round-operations` (criteria 1 to 7, 14, 17, 24, 26,
//! 34, 45, 46, `ux-notes.md` 1, 3, 5): Face alone on an empty selection, the Work area Face and its
//! Area, the rows of the four kinds, the skip lines and the written file.
#![allow(clippy::many_single_char_names)]

use curvyo_document_core::{EllipseFrame, Length, NodeId, Point, RectBounds};
use serde_json::Value;

use super::super::Session;

const CNC: &str = "curvyo.cnc";

fn cnc() -> Session {
    let mut s = Session::new(161_346);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind(CNC, None).unwrap();
    s
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.cnc_view_json()).unwrap()
}

fn rect(s: &mut Session, x: f64, y: f64, w: f64, h: f64) -> NodeId {
    let o = s.active_cnc().unwrap().page.origin;
    s.document.create_rect(RectBounds::from_corners(
        Point::new(o.x + x, o.y + y),
        Point::new(o.x + x + w, o.y + y + h),
    ))
}

fn circle(s: &mut Session, cx: f64, cy: f64, r: f64) -> NodeId {
    let o = s.active_cnc().unwrap().page.origin;
    s.document.create_ellipse(EllipseFrame {
        center: Point::new(o.x + cx, o.y + cy),
        rx: Length::from_mm(r),
        ry: Length::from_mm(r),
    })
}

fn press(s: &mut Session, button: &str, items: &[NodeId]) -> NodeId {
    s.selection.set(items);
    let id = s.press_operation_kind(button, false).unwrap();
    s.selection.set(&[]);
    id
}

fn row(s: &Session, id: NodeId) -> Value {
    view(s)["operations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == serde_json::to_value(id).unwrap())
        .cloned()
        .unwrap()
}

fn export(s: &Session) -> String {
    String::from_utf8(s.cnc_export().unwrap().bytes).unwrap()
}

fn checks(s: &Session) -> Vec<String> {
    view(s)["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["text"].as_str().unwrap().to_owned())
        .collect()
}

fn bar(s: &Session) -> Vec<Value> {
    let v: Value = serde_json::from_str(&s.operations_view_json()).unwrap();
    v["select_bar_kinds"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn press_alone(s: &mut Session) -> NodeId {
    s.selection.set(&[]);
    s.press_operation_kind("face", false).unwrap()
}

#[test]
fn c6_with_nothing_selected_face_alone_makes_a_work_area_face_in_one_step() {
    let mut s = cnc();
    let kinds = bar(&s);
    assert_eq!(kinds.len(), 1);
    assert_eq!(kinds[0]["kind"], "face");
    assert_eq!(kinds[0]["description"], "Creates Face 1 for the work area");
    assert!(kinds[0].get("second_row").is_none());
    let before = s.undo_len();
    let face = press_alone(&mut s);
    assert_eq!(s.undo_len(), before + 1, "one undo step");
    let r = row(&s, face);
    assert_eq!(r["name"], "Face 1");
    assert_eq!(r["line2"], "Face \u{b7} Work area");
    assert_eq!(r["numbers"]["area"], "work_area");
    assert_eq!(r["numbers"]["entry"], "ramp");
    // The tool centre stays on the page: the check passes (criterion 9).
    assert!(
        view(&s)["exportAllowed"].as_bool().unwrap(),
        "{:?}",
        checks(&s)
    );
    // The whole page is levelled with G0 and G1 only.
    let text = export(&s);
    assert!(text.lines().any(|l| l.starts_with("G1 ")));
    assert!(
        !text
            .lines()
            .any(|l| l.starts_with("G2 ") || l.starts_with("G3 ") || l.starts_with("M6"))
    );
    // Two Work area Faces are legitimate: a second press makes "Face 2".
    let second = press_alone(&mut s);
    assert_eq!(row(&s, second)["name"], "Face 2");
}

#[test]
fn c1_c7_a_plain_press_never_targets_a_work_area_face_and_a_tick_turns_it_to_shapes() {
    let mut s = cnc();
    let area = press_alone(&mut s);
    let a = rect(&mut s, 20.0, 20.0, 40.0, 30.0);
    let shapes = press(&mut s, "face", &[a]);
    assert_ne!(shapes, area, "a Work area Face is no target");
    assert_eq!(row(&s, shapes)["numbers"]["area"], "shapes");
    assert_eq!(row(&s, shapes)["name"], "Face 2");
    let b = rect(&mut s, 80.0, 20.0, 40.0, 30.0);
    assert_eq!(press(&mut s, "face", &[b]), shapes, "the last Shapes Face");
    // Through its row: the Work area Face takes the item and turns to Shapes in one step.
    let c = rect(&mut s, 20.0, 80.0, 40.0, 30.0);
    s.selection.set(&[c]);
    let spare = rect(&mut s, 80.0, 80.0, 10.0, 10.0);
    s.selection.set(&[spare]);
    let b0 = s.undo_len();
    assert!(s.set_selection_in_operation(shapes, true));
    eprintln!("plain assign steps: {}", s.undo_len() - b0);
    s.selection.set(&[c]);
    let before = s.undo_len();
    assert!(s.set_selection_in_operation(area, true));
    assert_eq!(s.undo_len(), before + 1);
    assert_eq!(row(&s, area)["numbers"]["area"], "shapes");
    assert_eq!(row(&s, area)["line2"], "Face \u{b7} 1 item");
    assert!(s.undo().changed);
    assert_eq!(row(&s, area)["numbers"]["area"], "work_area");
    assert_eq!(row(&s, area)["line2"], "Face \u{b7} Work area");
}

#[test]
fn c7_bn6_switching_a_face_with_items_to_work_area_releases_them_in_one_step() {
    let mut s = cnc();
    let a = rect(&mut s, 20.0, 20.0, 40.0, 30.0);
    let face = press(&mut s, "face", &[a]);
    assert_eq!(row(&s, face)["line2"], "Face \u{b7} 1 item");
    let before = s.undo_len();
    assert_eq!(s.edit_cnc_setting(face, "area", "work_area"), Ok(true));
    assert_eq!(s.undo_len(), before + 1);
    assert_eq!(row(&s, face)["line2"], "Face \u{b7} Work area");
    assert!(s.undo().changed);
    assert_eq!(row(&s, face)["line2"], "Face \u{b7} 1 item");
    // An empty Shapes Face writes nothing: never the whole page by accident.
    let empty = rect(&mut s, 20.0, 80.0, 10.0, 10.0);
    let other = press(&mut s, "face", &[empty]);
    assert_eq!(other, face);
    s.selection.set(&[a, empty]);
    assert!(s.set_selection_in_operation(face, false));
    assert_eq!(row(&s, face)["numbers"]["area"], "shapes");
    assert!(!view(&s)["exportAllowed"].as_bool().unwrap());
}

#[test]
fn a_work_area_face_next_to_items_builds_and_draws_its_look() {
    let mut s = cnc();
    let a = rect(&mut s, 20.0, 20.0, 40.0, 30.0);
    let face = press(&mut s, "face", &[a]);
    assert_eq!(s.edit_cnc_setting(face, "area", "work_area"), Ok(true));
    // The work area is no leaf: its effect sits past the page's leaves and must not be indexed.
    let (_, overlay) = s
        .family_looked_artwork(&s.render_objects(), s.view())
        .expect("the page draws its look");
    assert!(!overlay.triangles.is_empty(), "the face draws its cut");
    let alone = press_alone(&mut s);
    assert_ne!(alone, face);
    assert!(
        s.family_looked_artwork(&s.render_objects(), s.view())
            .is_some()
    );
}

#[test]
fn a_face_row_carries_its_feed_and_no_direction() {
    let mut s = cnc();
    let a = rect(&mut s, 20.0, 20.0, 40.0, 30.0);
    let face = press(&mut s, "face", &[a]);
    let numbers = row(&s, face)["numbers"].clone();
    assert!(numbers["feed_mm_min"].as_f64().is_some_and(|f| f > 0.0));
    assert!(numbers["toolFeed"].as_f64().is_some());
    assert_eq!(numbers["feedTyped"], false);
    assert!(numbers.get("direction").is_none());
}

#[test]
fn the_operations_rows_carry_the_session_line_two_of_the_flat_kinds() {
    let mut s = cnc();
    let r = rect(&mut s, 20.0, 20.0, 40.0, 30.0);
    let bevel = press(&mut s, "chamfer", &[r]);
    let face = press_alone(&mut s);
    let pocket = press(&mut s, "pocket", &[r]);
    let v: Value = serde_json::from_str(&s.operations_view_json()).unwrap();
    let line2 = |id: NodeId| {
        v["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == serde_json::to_value(id).unwrap())
            .map(|row| row.get("line2").and_then(Value::as_str).map(str::to_owned))
            .unwrap()
    };
    assert_eq!(
        line2(bevel).as_deref(),
        row(&s, bevel)["line2"].as_str(),
        "the Side stays"
    );
    assert_eq!(line2(face).as_deref(), Some("Face \u{b7} Work area"));
    assert_eq!(line2(pocket), None, "other kinds keep the frontend's line");
}

#[test]
fn c3_c17_c34_c45_each_skipped_item_is_one_warn_line_and_export_is_not_blocked() {
    let mut s = cnc();
    let c = circle(&mut s, 40.0, 40.0, 10.0);
    let tiny = circle(&mut s, 90.0, 40.0, 1.5);
    let r = rect(&mut s, 20.0, 80.0, 30.0, 20.0);
    let bore = press(&mut s, "bore", &[c, tiny, r]);
    assert_eq!(row(&s, bore)["line2"], "Bore \u{b7} 3 items");
    assert_eq!(
        row(&s, bore)["line3"],
        "\u{d8} 3.175 mm, 3 mm deep, 3 levels, 40 %"
    );
    let lines = checks(&s);
    assert!(
        lines.contains(&"Bore 1: 1 item is not a circle; skipped.".to_owned()),
        "{lines:?}"
    );
    assert!(
        lines.contains(&"Bore 1: 1 hole is no wider than the tool; use Drill.".to_owned()),
        "{lines:?}"
    );
    assert!(view(&s)["exportAllowed"].as_bool().unwrap());
    // A helical arc carries Z on GRBL.
    let text = export(&s);
    assert!(
        text.lines()
            .any(|l| l.starts_with("G2 ") && l.contains(" Z")),
        "{text}"
    );
    let dogbone = press(&mut s, "dogbone", &[c, r]);
    assert_eq!(
        row(&s, dogbone)["line2"],
        "Dogbone slot \u{b7} Inline \u{b7} 2 items"
    );
    assert!(checks(&s).contains(&"Dogbone slot 1: 1 item is not a rectangle; skipped.".to_owned()));
    // The page's V-bit: the Chamfer's width and the depth that follows from it.
    let bevel = press(&mut s, "chamfer", &[r]);
    assert_eq!(row(&s, bevel)["name"], "Chamfer 1");
    let words = row(&s, bevel)["line3"].as_str().unwrap().to_owned();
    assert!(words.ends_with("mm wide, 1 mm deep"), "{words}");
}

#[test]
fn c14_each_new_kind_stores_its_keys_and_the_file_reads_back() {
    let mut s = cnc();
    let r = rect(&mut s, 20.0, 20.0, 40.0, 30.0);
    let ids: Vec<NodeId> = ["face", "bore", "dogbone"]
        .iter()
        .map(|k| press(&mut s, k, &[r]))
        .collect();
    assert_eq!(s.edit_cnc_setting(ids[0], "angle_deg", "45"), Ok(true));
    assert_eq!(
        s.edit_cnc_setting(ids[0], "angle_deg", "180"),
        Err("Angle is 0 to 179\u{b0}.".to_owned())
    );
    assert_eq!(
        s.edit_cnc_setting(ids[0], "entry", "helix"),
        Err(String::new())
    );
    assert_eq!(s.edit_cnc_setting(ids[1], "leave_mm", "0.3"), Ok(true));
    assert_eq!(s.edit_cnc_setting(ids[2], "style", "minimal"), Ok(true));
    assert_eq!(
        row(&s, ids[0])["line3"],
        "\u{d8} 3.175 mm, 1 mm deep, 1 level, 50 %, 45\u{b0}"
    );
    assert_eq!(
        row(&s, ids[1])["line3"],
        "\u{d8} 3.175 mm, 3 mm deep, 3 levels, 40 %, leave 0.3 mm"
    );
    assert!(
        row(&s, ids[2])["line2"]
            .as_str()
            .unwrap()
            .contains("Minimal")
    );
    let bytes = s.pack("0.1.0").unwrap();
    let again = Session::open(161_347, &bytes).unwrap();
    assert_eq!(again.pack("0.1.0").unwrap().len(), bytes.len());
}
