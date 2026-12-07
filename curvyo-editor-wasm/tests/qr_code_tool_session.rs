//! The QR code tool (`specs/nnm2-qr-code-tool` criteria 1 to 7 and 9): the tool and its letter, the
//! symbologies of its bar, a click that places a code centred, a drag that draws the box (square
//! for QR code and Data Matrix, own proportions for a barcode, Shift from the centre), the return
//! to Select, the Generators tool without the code family, and documents with codes made before.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use curvyo_document_core::{Direction, Document, Point, pack, unpack};
use curvyo_editor_wasm::{KeyInput, Session, Tool};
use curvyo_ui_core::FontBlock;
use serde_json::Value;
use std::path::PathBuf;

const QR: &str = "curvyo.codes/qr";
const DATA_MATRIX: &str = "curvyo.codes/data-matrix";

fn session() -> Session {
    let mut s = Session::open(2, &pack(&Document::new(1), "0.1.0").unwrap()).unwrap();
    s.resize_viewport(1600.0, 900.0);
    s
}

fn fonts_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../frontend/public/fonts")
}

fn included_faces() -> Vec<(String, String, String, u32)> {
    let index: Value =
        serde_json::from_str(&std::fs::read_to_string(fonts_dir().join("index.json")).unwrap())
            .unwrap();
    index["faces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["file"].as_str().unwrap().to_owned(),
                f["family"].as_str().unwrap().to_owned(),
                f["style"].as_str().unwrap().to_owned(),
                0,
            )
        })
        .collect()
}

fn key(s: &mut Session, key: &str) {
    let _ = s.key_down(KeyInput {
        key,
        ..KeyInput::default()
    });
}

fn click(s: &mut Session, x: f64, y: f64) {
    s.pointer_hover(Point::new(x, y), false, false);
    s.pointer_down(Point::new(x, y), false);
    s.pointer_up(Point::new(x, y), false, false);
}

fn drag(s: &mut Session, from: Point, to: Point, shift: bool) {
    s.pointer_hover(from, shift, false);
    s.pointer_down(from, shift);
    for i in 1..=8 {
        let t = f64::from(i) / 8.0;
        let at = Point::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        s.pointer_hover(at, shift, false);
    }
    s.pointer_up(to, shift, false);
}

/// The box of everything drawn: `(min, max)`.
fn drawn(s: &Session) -> (Point, Point) {
    let d = unpack(99, &s.pack("0.1.0").unwrap()).unwrap();
    let mut min = Point::new(f64::INFINITY, f64::INFINITY);
    let mut max = Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    for o in d.read_objects().objects.iter() {
        let (a, b) = curvyo_ui_core::object_bounds(o);
        min = Point::new(min.x.min(a.x), min.y.min(a.y));
        max = Point::new(max.x.max(b.x), max.y.max(b.y));
    }
    assert!(min.x.is_finite(), "something is drawn");
    (min, max)
}

fn undo_name(s: &mut Session) -> Option<String> {
    s.history_target_name(Direction::Undo)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.05
}

#[test]
fn c1_c3_q_selects_the_tool_which_arms_the_qr_code_and_lists_the_family() {
    let mut s = session();
    key(&mut s, "q");
    assert_eq!(s.tool(), Tool::QrCode);
    assert_eq!(
        s.generator_kind(),
        QR,
        "QR code on the first entry of a session"
    );
    let kinds: Value = serde_json::from_str(&s.qr_code_kinds_json()).unwrap();
    let ids: Vec<&str> = kinds
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k["id"].as_str().unwrap())
        .collect();
    assert!(ids.len() >= 5, "the whole family: {ids:?}");
    assert_eq!(ids[0], QR);
    assert!(ids.contains(&DATA_MATRIX));
    // Escape leaves the tool (the code stays armed only while the tool is active).
    key(&mut s, "Escape");
    assert_eq!(s.tool(), Tool::Select);
    assert_eq!(s.generator_kind(), "");
}

#[test]
fn c3_a_pick_in_the_bar_is_remembered_for_the_next_entry() {
    let mut s = session();
    s.set_tool(Tool::QrCode);
    assert!(s.set_qr_code_kind(DATA_MATRIX));
    assert_eq!(s.generator_kind(), DATA_MATRIX);
    assert!(
        !s.set_qr_code_kind("curvyo.generators/box"),
        "only the code family"
    );
    s.set_tool(Tool::Select);
    s.set_tool(Tool::QrCode);
    assert_eq!(s.generator_kind(), DATA_MATRIX);
}

#[test]
fn c2_c7_a_click_places_one_code_centred_in_one_step_and_returns_to_select() {
    let mut s = session();
    s.set_tool(Tool::QrCode);
    let steps = s.undo_len();
    click(&mut s, 200.0, 150.0);
    assert_eq!(s.undo_len(), steps + 1);
    assert_eq!(undo_name(&mut s).as_deref(), Some("Add QR code"));
    assert_eq!(s.tool(), Tool::Select, "UX notes M1");
    assert_eq!(s.selected_object_count(), 1);
    let (a, b) = drawn(&s);
    assert!(
        near(f64::midpoint(a.x, b.x), 200.0) && near(f64::midpoint(a.y, b.y), 150.0),
        "{a:?} {b:?}"
    );
}

#[test]
fn c7_a_code_of_the_tool_is_the_one_the_generators_route_made() {
    let mut old = session();
    old.set_tool(Tool::Generators);
    old.set_generator_kind(QR);
    assert!(old.place_generated(200.0, 150.0));
    let mut new = session();
    new.set_tool(Tool::QrCode);
    click(&mut new, 200.0, 150.0);
    assert_eq!(old.generated_panel_json(), new.generated_panel_json());
    assert_eq!(drawn(&old), drawn(&new));
}

fn width_row(s: &Session) -> f64 {
    let panel: Value = serde_json::from_str(&s.generated_panel_json()).unwrap();
    panel["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["param"]["key"] == "width")
        .and_then(|row| row["value"]["value"].as_f64())
        .expect("a Width row")
}

fn centre(s: &Session) -> Point {
    let (a, b) = drawn(s);
    Point::new(f64::midpoint(a.x, b.x), f64::midpoint(a.y, b.y))
}

#[test]
fn c2_a_drag_draws_a_square_box_from_the_press_corner() {
    let mut s = session();
    s.set_tool(Tool::QrCode);
    drag(
        &mut s,
        Point::new(100.0, 100.0),
        Point::new(140.0, 120.0),
        false,
    );
    // The larger side is the box: 40 mm from the press corner, so the centre is at 120, 120.
    assert!(near(width_row(&s), 40.0), "{}", width_row(&s));
    let c = centre(&s);
    assert!(near(c.x, 120.0) && near(c.y, 120.0), "{c:?}");
    assert_eq!(undo_name(&mut s).as_deref(), Some("Add QR code"));
}

#[test]
fn c2_shift_draws_the_box_from_the_press_point_as_its_centre() {
    let mut s = session();
    s.set_tool(Tool::QrCode);
    drag(
        &mut s,
        Point::new(100.0, 100.0),
        Point::new(120.0, 110.0),
        true,
    );
    assert!(near(width_row(&s), 40.0), "{}", width_row(&s));
    let c = centre(&s);
    assert!(near(c.x, 100.0) && near(c.y, 100.0), "{c:?}");
}

#[test]
fn c2_a_drag_to_the_left_and_up_extends_the_box_that_way() {
    let mut s = session();
    s.set_tool(Tool::QrCode);
    drag(
        &mut s,
        Point::new(200.0, 200.0),
        Point::new(170.0, 180.0),
        false,
    );
    assert!(near(width_row(&s), 30.0));
    let c = centre(&s);
    assert!(near(c.x, 185.0) && near(c.y, 185.0), "{c:?}");
}

#[test]
fn c2_a_barcode_takes_the_width_of_the_drag_and_keeps_its_own_proportions() {
    let mut s = session();
    s.set_font_list(FontBlock::Included, included_faces(), Vec::new());
    s.set_tool(Tool::QrCode);
    assert!(s.set_qr_code_kind("curvyo.codes/code-128"));
    for file in s.wanted_font_files() {
        let bytes = std::fs::read(fonts_dir().join(&file)).unwrap();
        assert!(s.add_font_file(&file, &bytes));
    }
    drag(
        &mut s,
        Point::new(100.0, 100.0),
        Point::new(180.0, 400.0),
        false,
    );
    assert!(near(width_row(&s), 80.0), "{}", width_row(&s));
    let (a, b) = drawn(&s);
    assert!(
        b.y - a.y < 150.0,
        "the height is the code's own: {a:?} {b:?}"
    );
    assert!(near(centre(&s).x, 140.0), "{a:?} {b:?}");
    assert!(
        centre(&s).y > 100.0 && centre(&s).y < 200.0,
        "hangs below the press: {a:?} {b:?}"
    );
}

#[test]
fn c2_a_drag_cancelled_with_escape_places_nothing() {
    let mut s = session();
    s.set_tool(Tool::QrCode);
    let steps = s.undo_len();
    s.pointer_hover(Point::new(100.0, 100.0), false, false);
    s.pointer_down(Point::new(100.0, 100.0), false);
    s.pointer_hover(Point::new(160.0, 160.0), false, false);
    key(&mut s, "Escape");
    s.pointer_up(Point::new(160.0, 160.0), false, false);
    assert_eq!(s.undo_len(), steps);
    assert_eq!(
        s.tool(),
        Tool::QrCode,
        "the first Escape only drops the box"
    );
}

#[test]
fn c5_the_generators_bar_no_longer_offers_the_code_family() {
    let s = session();
    let kinds: Value = serde_json::from_str(&s.generator_kinds_json()).unwrap();
    for kind in kinds.as_array().unwrap() {
        assert!(
            !kind["id"].as_str().unwrap().starts_with("curvyo.codes/"),
            "{kind}"
        );
    }
    assert!(
        !kinds.as_array().unwrap().is_empty(),
        "Box, Gear and the others stay"
    );
}

#[test]
fn c6_a_document_with_a_code_made_before_opens_and_saves_unchanged() {
    let mut old = session();
    old.set_tool(Tool::Generators);
    old.set_generator_kind(QR);
    assert!(old.place_generated(200.0, 150.0));
    let bytes = old.pack("0.1.0").unwrap();
    let mut reopened = Session::open(3, &bytes).unwrap();
    reopened.resize_viewport(1600.0, 900.0);
    let again: Document = unpack(99, &reopened.pack("0.1.0").unwrap()).unwrap();
    let before: Document = unpack(99, &bytes).unwrap();
    let record = |d: &Document| {
        let o = d.read_objects().objects;
        d.generated(o[0].id()).map(|g| g.record)
    };
    assert_eq!(record(&before), record(&again));
    assert!(record(&again).is_some());
}
