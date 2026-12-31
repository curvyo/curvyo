//! Session tests of `specs/5mrn-cnc-stock-on-canvas` slice 1 (criteria 1 to 9) and of `0161`
//! criteria 126 to 129, which now read the stock object's outline.

#![allow(clippy::many_single_char_names)]

use curvyo_document_core::{AnchorId, Direction, NewAnchor, NodeId, Point, RectBounds};
use serde_json::Value;

use super::super::{Session, Tool};
use super::stock_commands::StockToggle;

/// A CNC page (300 x 300 mm work area, Z travel 60 mm) with a 50 x 30 mm rectangle 70 to 100 mm
/// from the front, cut outside `depth` mm deep by the 3.175 mm end mill: the session, the
/// rectangle and the Profile.
fn page(depth: &str) -> (Session, NodeId, NodeId) {
    let mut s = Session::new(5_111);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind("curvyo.cnc", None).unwrap();
    let a = rect(&s, (20.0, 70.0), (70.0, 100.0));
    s.selection.set(&[a]);
    let op = s.press_cnc_profile("outside", false).unwrap();
    s.selection.set(&[]);
    assert_eq!(s.edit_cnc_setting(op, "depth_mm", depth), Ok(true));
    (s, a, op)
}

/// A rectangle from work point `a` to `b` (mm from the page's front-left corner, Y up).
fn rect(s: &Session, a: (f64, f64), b: (f64, f64)) -> NodeId {
    let page = s.active_cnc().unwrap().page;
    let (o, h) = (page.origin, page.size.height.as_mm());
    let at = |(x, y): (f64, f64)| Point::new(o.x + x, o.y + h - y);
    s.document
        .create_rect(RectBounds::from_corners(at(a), at(b)))
}

/// A closed path through the work points `points`.
fn polygon(s: &Session, points: &[(f64, f64)], closed: bool) -> NodeId {
    let page = s.active_cnc().unwrap().page;
    let (o, h) = (page.origin, page.size.height.as_mm());
    let anchors: Vec<NewAnchor> = points
        .iter()
        .zip(1_u64..)
        .map(|(&(x, y), n)| {
            NewAnchor::corner(AnchorId::new(77, n), Point::new(o.x + x, o.y + h - y))
        })
        .collect();
    s.document.create_path(&anchors, closed)
}

/// The default board of `0161`: 200 x 150 mm at the page's front-left corner, as the stock.
fn board(s: &mut Session) -> NodeId {
    let b = rect(s, (0.0, 0.0), (200.0, 150.0));
    convert(s, b);
    b
}

fn convert(s: &mut Session, id: NodeId) {
    s.set_tool(Tool::Select);
    s.selection.set(&[id]);
    assert_eq!(s.stock_toggle(), StockToggle::Off);
    assert!(s.toggle_stock());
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

fn members(s: &Session, op: NodeId) -> Vec<Vec<NodeId>> {
    let page = s.active_cnc().unwrap();
    page.operations
        .iter()
        .find(|o| o.id == op)
        .unwrap()
        .members
        .clone()
}

fn register(s: &Session) -> Option<Value> {
    let page = s.active_cnc().unwrap();
    s.document
        .manufacturing(page.id)
        .unwrap()
        .process_values
        .get("x.curvyo.cnc.stock_object")
        .cloned()
}

#[test]
fn c1_the_toggle_is_offered_for_one_closed_shape_only() {
    let (mut s, a, _) = page("3");
    s.set_tool(Tool::Select);
    s.selection.set(&[a]);
    assert_eq!(s.stock_toggle(), StockToggle::Off);
    let open = polygon(&s, &[(100.0, 10.0), (150.0, 10.0), (150.0, 40.0)], false);
    s.selection.set(&[open]);
    assert_eq!(s.stock_toggle(), StockToggle::Hidden, "an open path");
    let b = rect(&s, (100.0, 100.0), (140.0, 140.0));
    s.selection.set(&[a, b]);
    assert_eq!(s.stock_toggle(), StockToggle::Hidden, "two objects");
    // Two rectangles combined: a compound path, all outlines closed.
    let c = rect(&s, (200.0, 200.0), (220.0, 220.0));
    s.selection.set(&[b, c]);
    let _ = s.apply_combine();
    assert_eq!(s.selection.ids().len(), 1);
    assert_eq!(s.stock_toggle(), StockToggle::Hidden, "a compound path");
    // The stock itself shows pressed.
    convert(&mut s, a);
    assert_eq!(s.stock_toggle(), StockToggle::Pressed);
    // Not on a laser page.
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    let laser = s.active_page().origin;
    let r = s.document.create_rect(RectBounds::from_corners(
        Point::new(laser.x + 10.0, laser.y + 10.0),
        Point::new(laser.x + 40.0, laser.y + 40.0),
    ));
    s.selection.set(&[r]);
    assert_eq!(s.stock_toggle(), StockToggle::Hidden, "a laser page");
}

#[test]
fn c2_convert_takes_the_object_out_of_every_operation_in_one_undo_step() {
    let (mut s, a, op) = page("3");
    let b = rect(&s, (150.0, 150.0), (160.0, 160.0));
    let group = s.document.group_objects(&[a, b]).unwrap();
    assert!(
        !s.cnc_job(&s.active_cnc().unwrap(), super::job::CncBuild::Export)
            .is_empty()
    );
    assert_eq!(members(&s, op), [vec![a]]);
    convert(&mut s, a);
    assert_eq!(
        s.history_target_name(Direction::Undo).as_deref(),
        Some("Convert to stock")
    );
    assert!(members(&s, op).is_empty(), "it left the Profile");
    assert!(
        s.cnc_job(&s.active_cnc().unwrap(), super::job::CncBuild::Export)
            .is_empty(),
        "no moves for it"
    );
    // At the back of its layer, out of the group.
    assert_eq!(s.document.parent_group(a), None);
    let layer = s.document.parent_node(a);
    assert_eq!(s.document.children(layer).first(), Some(&a));
    // Kept selected; drawn as the board, not by its own style.
    assert_eq!(s.selection.ids(), [a]);
    assert!(!s.render_objects().iter().any(|o| o.id() == a));
    let _ = s.undo();
    assert_eq!(register(&s), None);
    assert_eq!(members(&s, op), [vec![a]], "undo restores its membership");
    assert_eq!(s.document.parent_group(a), Some(group), "and its place");
}

#[test]
fn c3_a_second_convert_replaces_the_stock() {
    let (mut s, a, _) = page("3");
    let b = rect(&s, (100.0, 100.0), (250.0, 250.0));
    convert(&mut s, a);
    convert(&mut s, b);
    assert_eq!(s.stock_object_ids(), [b]);
    assert_eq!(register(&s).unwrap()["node"], b.to_text());
    // The old stock is drawn by its own style again.
    assert!(s.render_objects().iter().any(|o| o.id() == a));
}

#[test]
fn c4_the_stock_is_picked_on_its_outline_and_ctrl_a_leaves_it_out() {
    let (mut s, a, _) = page("3");
    let b = board(&mut s);
    let page = s.active_cnc().unwrap().page;
    let (o, h) = (page.origin, page.size.height.as_mm());
    let at = |x: f64, y: f64| Point::new(o.x + x, o.y + h - y);
    // A press inside the board, off the rectangle, is a press on empty canvas.
    s.selection.set(&[a]);
    s.pointer_down(at(150.0, 30.0), false);
    s.pointer_up(at(150.0, 30.0), false, false);
    assert!(s.selection.ids().is_empty(), "inside the board deselects");
    // A press on its outline selects it; a press on the rectangle on it selects the rectangle.
    s.pointer_down(at(200.0, 30.0), false);
    s.pointer_up(at(200.0, 30.0), false, false);
    assert_eq!(s.selection.ids(), [b]);
    s.selection.set(&[]);
    s.pointer_down(at(20.0, 85.0), false);
    s.pointer_up(at(20.0, 85.0), false, false);
    assert_eq!(s.selection.ids(), [a]);
    // Ctrl+A takes the rectangle and leaves the stock out.
    let _ = s.select_all();
    assert_eq!(s.selection.ids(), [a]);
}

#[test]
fn c4_a_rotated_stock_warns_a_pocket_leaving_its_outline() {
    let (mut s, _, _) = page("3");
    // 200 x 150 turned 30 degrees about (100, 20).
    let (sin, cos) = libm::sincos(30_f64 * (core::f64::consts::PI / 180.0));
    let turned = |u: f64, v: f64| (100.0 + u * cos - v * sin, 20.0 + u * sin + v * cos);
    let stock = polygon(
        &s,
        &[
            turned(0.0, 0.0),
            turned(200.0, 0.0),
            turned(200.0, 150.0),
            turned(0.0, 150.0),
        ],
        true,
    );
    convert(&mut s, stock);
    let (cx, cy) = turned(100.0, 75.0);
    let inside = rect(&s, (cx - 10.0, cy - 10.0), (cx + 10.0, cy + 10.0));
    s.selection.set(&[inside]);
    let _ = s.press_cnc_profile("pocket", false).unwrap();
    let outside = "warn: Pocket 1 cuts outside the stock.".to_owned();
    assert!(!checks(&s).contains(&outside), "{:?}", checks(&s));
    // The unturned rectangle's front-right area lies off the turned board.
    let off = rect(&s, (230.0, 22.0), (260.0, 40.0));
    s.selection.set(&[off]);
    let _ = s.press_cnc_profile("pocket", true).unwrap();
    assert!(checks(&s).contains(&"warn: Pocket 2 cuts outside the stock.".to_owned()));
    assert!(!checks(&s).contains(&outside));
}

#[test]
fn c5_thickness_and_into_the_bed_in_the_style_tab() {
    let (mut s, _, op) = page("3");
    // Depth 20 before the stock: once there is one, a typed Depth stops at its allowance.
    assert_eq!(s.edit_cnc_setting(op, "depth_mm", "20"), Ok(true));
    let b = board(&mut s);
    let block: Value = serde_json::from_str(&s.stock_style_json()).unwrap();
    assert_eq!(
        (block["thickness"].as_f64(), block["intoBed"].as_f64()),
        (Some(10.0), Some(0.3))
    );
    assert_eq!(s.edit_stock_thickness("18"), Ok(true));
    assert_eq!(
        s.history_target_name(Direction::Undo).as_deref(),
        Some("Edit thickness")
    );
    // `into_bed_mm` is Depth less Thickness: 20 − 18 = 2.0 (the spec's "1.7" is a slip).
    assert!(checks(&s).contains(&"block: Profile 1 cuts 2.0 mm into the bed.".to_owned()));
    assert_eq!(
        s.edit_stock_thickness("0"),
        Err("Thickness is 0.1 to 60 mm.".to_owned())
    );
    assert_eq!(
        s.edit_stock_into_bed("3"),
        Err("Into the bed is 0 to 2.0 mm.".to_owned())
    );
    assert_eq!(s.edit_stock_into_bed("0.5"), Ok(true));
    assert_eq!(
        s.history_target_name(Direction::Undo).as_deref(),
        Some("Edit into the bed")
    );
    // With other objects selected too there is no Stock block.
    let other = rect(&s, (250.0, 250.0), (260.0, 260.0));
    s.selection.set(&[b, other]);
    assert_eq!(s.stock_style_json(), "null");
}

#[test]
fn c6_c126_depth_is_limited_and_a_deeper_stored_depth_blocks() {
    let (mut s, _, op) = page("12");
    assert!(export_allowed(&s));
    let _ = board(&mut s);
    assert!(checks(&s).contains(&"block: Profile 1 cuts 2.0 mm into the bed.".to_owned()));
    assert!(!export_allowed(&s));
    assert_eq!(
        s.edit_cnc_setting(op, "depth_mm", "11"),
        Err("Depth is 0.1 to 10.3 mm.".to_owned())
    );
    assert_eq!(s.edit_cnc_setting(op, "depth_mm", "10.3"), Ok(true));
    assert!(export_allowed(&s));
}

#[test]
fn c6_c127_a_cut_outside_the_stock_only_warns() {
    let (mut s, _, _) = page("3");
    // A board 80 mm long leaves the rectangle's top (70 to 100 mm from the front) out.
    let short = rect(&s, (0.0, 0.0), (200.0, 80.0));
    convert(&mut s, short);
    assert!(checks(&s).contains(&"warn: Profile 1 cuts outside the stock.".to_owned()));
    assert!(export_allowed(&s));
}

#[test]
fn c6_c128_the_map_starts_from_the_stock_and_warns_a_cut_into_the_bed() {
    let (mut s, _, _) = page("10.3");
    tick(&s);
    let bed = |s: &Session| {
        checks(s)
            .iter()
            .any(|c| c.starts_with("warn: Cut into the bed at line "))
    };
    assert!(!bed(&s), "without stock there is no bed");
    let b = board(&mut s);
    assert!(s.job_pending(), "a stock builds the map again");
    tick(&s);
    assert!(!bed(&s), "a through-cut within Into the bed does not warn");
    s.selection.set(&[b]);
    assert_eq!(s.edit_stock_into_bed("0"), Ok(true));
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
fn c6_c129_the_gcode_is_the_same_with_and_without_the_stock() {
    let (mut s, _, _) = page("3");
    // The stock only checks; the moves are the same with it. Since `x0k2` the stock is where the
    // reference marks may go (Frage ftcn A), so they are switched off to compare the moves.
    assert!(s.set_reference_marks(false));
    let without = s.export_job("Parts.curvyo").unwrap().bytes;
    let _ = board(&mut s);
    assert_eq!(s.export_job("Parts.curvyo").unwrap().bytes, without);
}

#[test]
fn c7_the_board_is_drawn_with_its_label_at_the_front_left_vertex() {
    let (mut s, _, _) = page("3");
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
    let _ = board(&mut s);
    assert!(drawn(&s) > without, "the board lies in the page's layer");
    let label = s
        .fixture_labels()
        .into_iter()
        .find(|l| l.kind == "stock")
        .expect("the label");
    assert_eq!(label.text, "Stock · 10 mm");
    let page = s.active_cnc().unwrap().page;
    let corner = Point::new(page.origin.x, page.origin.y + page.size.height.as_mm());
    let (x, y) = s.view().document_to_screen(corner);
    assert!((label.x - x).abs() < 1e-6 && (label.y - y).abs() < 1e-6);
    assert!(s.set_cnc_material("Plywood"));
    assert!(
        s.fixture_labels()
            .iter()
            .any(|l| l.text == "Plywood · 10 mm")
    );
}

#[test]
fn c8_release_turns_the_stock_back_into_a_plain_object_in_no_operation() {
    let (mut s, a, op) = page("3");
    convert(&mut s, a);
    s.selection.set(&[a]);
    assert_eq!(s.stock_toggle(), StockToggle::Pressed);
    assert!(s.toggle_stock());
    assert_eq!(
        s.history_target_name(Direction::Undo).as_deref(),
        Some("Release stock")
    );
    assert_eq!(register(&s), None);
    assert_eq!(s.stock_object_ids(), Vec::<NodeId>::new());
    assert!(
        members(&s, op).is_empty(),
        "Release does not restore membership"
    );
    assert!(s.render_objects().iter().any(|o| o.id() == a));
    assert_eq!(s.stock_toggle(), StockToggle::Off);
}

#[test]
fn c9_the_machines_tab_has_no_stock_block() {
    let (s, _, _) = page("3");
    let picker: Value = serde_json::from_str(&s.machine_picker_json()).unwrap();
    assert!(picker.get("cncStock").is_none());
    assert!(!s.machine_picker_json().contains("into_bed"));
}

/// Review U9: a 52 x 44 x 3 mm Pocket's map removes its whole volume, the same on a board that
/// holds it as without one (the Material view and the 3D preview read this map).
#[test]
fn u9_a_pocket_removes_the_same_volume_on_the_board_as_without_one() {
    let mut s = Session::new(5_112);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind("curvyo.cnc", None).unwrap();
    let pocket = rect(&s, (100.0, 90.0), (152.0, 134.0));
    s.selection.set(&[pocket]);
    let op = s.press_cnc_profile("pocket", false).unwrap();
    s.selection.set(&[]);
    let _ = s.edit_cnc_setting(op, "depth_mm", "3");
    let removed = |s: &Session| {
        tick(s);
        let view = s.held_cnc_job(&s.active_cnc().unwrap());
        s.with_cnc_map(&view, |map, _, _| map.removed().mm3())
            .unwrap()
    };
    let r = 3.175 / 2.0;
    let want = (52.0 * 44.0 - (4.0 - std::f64::consts::PI) * r * r) * 3.0;
    let without = removed(&s);
    assert!(
        (without - want).abs() <= want * 0.01,
        "{without} mm³ of {want}"
    );
    let _ = board(&mut s);
    let with = removed(&s);
    assert!(
        (with - want).abs() <= want * 0.01,
        "on the board: {with} mm³ of {want}"
    );
}

/// Review 5 and 9: Convert and Release drop an old stock record an older build wrote, so a later
/// open cannot turn it into a stock again; the register keys of the document and of the session
/// are one.
#[test]
fn review5_convert_and_release_drop_the_old_stock_record() {
    assert_eq!(
        curvyo_document_core::CNC_STOCK_OBJECT_KEY,
        format!(
            "x.{}.{}",
            curvyo_cnc_core::PROCESS_ID,
            curvyo_cnc_core::STOCK_OBJECT_FIELD
        )
    );
    let (mut s, a, _) = page("3");
    let id = s.active_cnc().unwrap().id;
    let old = serde_json::json!({"width_mm": 100.0, "length_mm": 50.0, "x_mm": 0.0, "y_mm": 0.0});
    let has_old = |s: &Session| {
        s.document
            .manufacturing(id)
            .unwrap()
            .process_values
            .contains_key("x.curvyo.cnc.stock")
    };
    s.document
        .set_process_register(id, "stock", Some(&old), "x")
        .unwrap();
    convert(&mut s, a);
    assert!(!has_old(&s), "Convert drops it");
    s.document
        .set_process_register(id, "stock", Some(&old), "x")
        .unwrap();
    s.selection.set(&[a]);
    assert!(s.toggle_stock());
    assert!(!has_old(&s), "Release drops it");
}

/// Review U1 (criterion 4): with the stock selected, a press inside the board is a press on what
/// lies there: a part on it is picked, empty board deselects, and only its outline moves it.
#[test]
fn u1_the_selected_stock_is_still_picked_on_its_outline_only() {
    let (mut s, a, _) = page("3");
    let b = board(&mut s);
    let page = s.active_cnc().unwrap().page;
    let (o, h) = (page.origin, page.size.height.as_mm());
    let at = |x: f64, y: f64| Point::new(o.x + x, o.y + h - y);
    let click = |s: &mut Session, x: f64, y: f64| {
        s.pointer_down(at(x, y), false);
        s.pointer_up(at(x, y), false, false);
    };
    // The part on the board wins over the selected stock.
    s.selection.set(&[b]);
    click(&mut s, 20.0, 85.0);
    assert_eq!(s.selection.ids(), [a]);
    // Empty board deselects.
    s.selection.set(&[b]);
    click(&mut s, 150.0, 30.0);
    assert!(s.selection.ids().is_empty(), "empty board deselects");
    // A drag inside the board moves nothing, and the cursor does not say it would; one from its
    // outline moves it.
    s.selection.set(&[b]);
    s.pointer_move(at(150.0, 30.0), false, false, false);
    assert_ne!(s.cursor_hint(), "move");
    let before = s.document.object(b).unwrap();
    s.pointer_down(at(150.0, 30.0), false);
    s.pointer_move(at(160.0, 30.0), false, false, false);
    s.pointer_up(at(160.0, 30.0), false, false);
    assert_eq!(
        s.document.object(b).unwrap(),
        before,
        "a marquee, not a move"
    );
    s.selection.set(&[b]);
    s.pointer_down(at(200.0, 30.0), false);
    s.pointer_move(at(210.0, 30.0), false, false, false);
    s.pointer_up(at(210.0, 30.0), false, false);
    assert_ne!(
        s.document.object(b).unwrap(),
        before,
        "its outline moves it"
    );
}

/// Review U5 (UX S4): Page Up, Page Down, Home and End on the stock write no step.
#[test]
fn u5_the_reorder_keys_write_no_step_for_the_stock() {
    let (mut s, a, _) = page("3");
    let b = board(&mut s);
    s.selection.set(&[b]);
    let steps = s.document.own_step_count();
    for k in ["PageUp", "PageDown", "Home", "End"] {
        let _ = s.key_down(super::super::keys::KeyInput {
            key: k,
            ..Default::default()
        });
    }
    assert_eq!(s.document.own_step_count(), steps);
    assert_eq!(s.selection.ids(), [b]);
    let _ = a;
}

/// Review U6 (UX S10): the stock with an ellipse selected: the Style tab is the ellipse's.
#[test]
fn u6_with_the_stock_and_an_ellipse_selected_the_style_tab_counts_the_ellipse_only() {
    let (mut s, a, _) = page("3");
    let b = board(&mut s);
    s.selection.set(&[a]);
    let alone = s.style_scope();
    s.selection.set(&[a, b]);
    let both = s.style_scope();
    assert_eq!(both.ids, alone.ids);
    assert_eq!(both.subject, alone.subject);
}

/// Review U8: after a second Convert the new stock is the back row of its layer.
#[test]
fn u8_a_replacing_stock_lands_at_the_back_of_its_layer() {
    let (mut s, a, _) = page("3");
    let b = rect(&s, (100.0, 100.0), (250.0, 250.0));
    convert(&mut s, a);
    convert(&mut s, b);
    let parent = s.document.parent_node(b);
    assert_eq!(
        s.document.children(parent).first(),
        Some(&b),
        "{:?}",
        s.document.children(parent)
    );
    // The same for shapes drawn with the Rectangle tool, which go into the Initial Layer.
    let page = s.active_cnc().unwrap().page;
    let (o, h) = (page.origin, page.size.height.as_mm());
    let mut draw = |x0: f64, x1: f64| {
        s.set_tool(Tool::Rectangle);
        s.pointer_down(Point::new(o.x + x0, o.y + h - 20.0), false);
        s.pointer_up(Point::new(o.x + x1, o.y + h - 60.0), false, false);
        s.selection.ids()[0]
    };
    let c = draw(10.0, 60.0);
    let d = draw(80.0, 140.0);
    convert(&mut s, c);
    convert(&mut s, d);
    let layer = s.document.parent_node(d);
    assert!(layer.is_some_and(|l| s.document.is_layer(l)));
    assert_eq!(
        s.document.children(layer).first(),
        Some(&d),
        "{:?}",
        s.document.children(layer)
    );
}
