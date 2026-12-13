//! Session tests of `specs/aavx-cnc-3d-preview-panel` (criteria 1 to 4, 6 to 10, 13, 14, 17):
//! when the toggle shows, the canvas left alone, the panel's own play position, the board and its
//! label, the highlight, session state only, and the cell the rule chooses.

#![allow(clippy::many_single_char_names)]

use curvyo_document_core::{NodeId, Point, RectBounds};
use serde_json::Value;

use super::super::{Session, Tool};

/// A CNC page (300 x 300 mm) with two rectangles, each cut outside 3 mm deep by its own Profile;
/// the session and the two operations.
fn page() -> (Session, NodeId, NodeId) {
    let mut s = Session::new(4_242);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind("curvyo.cnc", None).unwrap();
    let a = rect(&s, (20.0, 20.0), (70.0, 50.0));
    let b = rect(&s, (100.0, 20.0), (140.0, 60.0));
    let mut ops = Vec::new();
    for item in [a, b] {
        s.selection.set(&[item]);
        let op = s.press_cnc_profile("outside", false).unwrap();
        // The second takes the first's settings (`0150`), so its edit may change nothing.
        assert!(s.edit_cnc_setting(op, "depth_mm", "3").is_ok());
        ops.push(op);
    }
    s.selection.set(&[]);
    built(&s);
    (s, ops[0], ops[1])
}

/// A rectangle from work point `a` to `b` (mm from the page's front-left corner, Y up).
fn rect(s: &Session, a: (f64, f64), b: (f64, f64)) -> NodeId {
    let page = s.active_cnc().unwrap().page;
    let (o, h) = (page.origin, page.size.height.as_mm());
    let at = |(x, y): (f64, f64)| Point::new(o.x + x, o.y + h - y);
    s.document
        .create_rect(RectBounds::from_corners(at(a), at(b)))
}

/// Builds the pending job and map.
fn built(s: &Session) {
    let mut n = 0;
    while s.job_pending() {
        s.advance_job();
        n += 1;
        assert!(n < 10_000);
    }
}

/// A 120 x 80 mm stock at (10, 10) made from a rectangle (`5mrn`).
fn stock(s: &mut Session) {
    let board = rect(s, (10.0, 10.0), (130.0, 90.0));
    s.set_tool(Tool::Select);
    s.selection.set(&[board]);
    assert!(s.toggle_stock());
    s.selection.set(&[]);
    built(s);
}

fn panel(s: &Session) -> Value {
    serde_json::from_str(&s.cnc_panel_view_json()).unwrap()
}

#[test]
fn c1_the_toggle_shows_with_one_operation_and_nowhere_else() {
    let mut s = Session::new(4_243);
    s.add_page_of_kind("curvyo.cnc", None).unwrap();
    assert!(!s.cnc_panel_available(), "an empty CNC page");
    assert_eq!(s.cnc_panel_view_json(), "null");
    let a = rect(&s, (20.0, 20.0), (70.0, 50.0));
    s.selection.set(&[a]);
    s.press_cnc_profile("outside", false).unwrap();
    // One Profile, Material off, no Toolpath view, no stock.
    assert!(!s.cnc_material_on(&s.active_cnc().unwrap()));
    assert!(s.cnc_panel_available());
    assert_eq!(panel(&s)["open"], false);
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    assert!(!s.cnc_panel_available(), "a laser page");
    assert!(!s.toggle_cnc_panel());
}

#[test]
fn c2_opening_orbiting_and_closing_leave_the_canvas_as_it_is() {
    let (mut s, _, _) = page();
    let view = s.view();
    let list = s.frame_draw_list();
    assert!(s.toggle_cnc_panel());
    s.set_cnc_panel_size(500.0, 400.0);
    assert!(s.cnc_panel_drag(30.0, 10.0, false));
    assert!(s.cnc_panel_wheel(1.0, 200.0, 200.0));
    assert!(s.cnc_panel_frame(false).is_some());
    assert_eq!(s.view(), view);
    assert_eq!(s.frame_draw_list(), list);
    assert!(!s.toggle_cnc_panel());
    assert_eq!(s.view(), view);
    assert_eq!(s.frame_draw_list(), list);
}

#[test]
fn c3_the_panel_and_the_play_bar_keep_their_own_positions() {
    let (mut s, _, _) = page();
    assert!(s.toggle_cnc_panel());
    let id = s.active_cnc().unwrap().page.id;
    s.toggle_toolpath_view(&id);
    s.set_play_position(0.25);
    let bar = s.manufacturing.cnc.play;
    // Play in the panel leaves the bar's time where it is.
    assert!(s.toggle_cnc_panel_play(0.0));
    assert!(s.cnc_panel_play_tick(2_000.0));
    let moved = panel(&s)["fraction"].as_f64().unwrap();
    assert!(moved > 0.0 && moved < 1.0, "{moved}");
    assert_eq!(s.manufacturing.cnc.play, bar);
    s.set_cnc_panel_position(0.75);
    assert_eq!(s.manufacturing.cnc.play, bar);
    // The bar's slider and Play leave the panel where it is.
    s.set_play_position(0.1);
    assert!((panel(&s)["fraction"].as_f64().unwrap() - 0.75).abs() < 1e-9);
    // A marker in the pane moves only the pane; a check's "line n" moves both while it is open.
    assert!(s.cnc_panel_show_move(1));
    let bar = s.manufacturing.cnc.play;
    assert!(panel(&s)["fraction"].as_f64().unwrap() < 0.1);
    assert_eq!(s.manufacturing.cnc.play, bar);
    let last = s.held_cnc_job(&s.active_cnc().unwrap()).job.moves.len() - 1;
    assert!(s.cnc_show_move(last));
    let total = s.held_cnc_job(&s.active_cnc().unwrap()).total.get();
    let bar_t = s.manufacturing.cnc.play.unwrap();
    let pane_t = panel(&s)["fraction"].as_f64().unwrap() * total;
    assert!((bar_t - pane_t).abs() < 1e-6, "{bar_t} {pane_t}");
}

#[test]
fn c4_the_play_bar_has_no_3d_toggle() {
    let (mut s, _, _) = page();
    let id = s.active_cnc().unwrap().page.id;
    s.toggle_toolpath_view(&id);
    s.toggle_cnc_material();
    let bar = serde_json::to_value(s.play_view()).unwrap();
    let material = bar["material"].as_object().unwrap();
    assert!(material.get("on").is_some());
    assert!(!material.contains_key("threeD"), "{material:?}");
}

#[test]
fn c6_c7_a_stock_is_a_closed_board_with_its_label_at_its_corner() {
    let (mut s, _, _) = page();
    stock(&mut s);
    assert!(s.toggle_cnc_panel());
    s.set_cnc_panel_size(600.0, 400.0);
    let frame = s.cnc_panel_frame(false).unwrap();
    assert!(frame.masked && !frame.walls.is_empty());
    assert_eq!(frame.walls.len() % 6, 0, "two triangles a wall");
    assert!(
        (f64::from(frame.bottom) + 10.0).abs() < 1e-6,
        "the stock's 10 mm"
    );
    assert_eq!(
        frame.grid.origin(),
        (10.0, 10.0),
        "the grid ends at the stock"
    );
    // The label is the stock's front-left top corner projected, and turns with the board.
    let page = s.active_cnc().unwrap();
    let corner = curvyo_cnc_core::WorkPoint::mm(10.0, 10.0, 0.0);
    let label = |s: &Session| {
        let v = panel(s)["label"].clone();
        (
            v["text"].as_str().map(str::to_owned),
            v["x"].as_f64(),
            v["y"].as_f64(),
        )
    };
    for turn in [0.0, 90.0] {
        s.cnc_panel_drag(turn, 0.0, false);
        let (text, x, y) = label(&s);
        assert_eq!(text.as_deref(), Some("Stock · 10 mm"));
        let want = s.cnc_panel_project(&page, corner).unwrap();
        assert!((x.unwrap() - want.0).abs() <= 1.0 && (y.unwrap() - want.1).abs() <= 1.0);
    }
    // Zoomed far out the board is under 80 px and the label hides.
    for _ in 0..30 {
        s.cnc_panel_wheel(-1.0, 300.0, 200.0);
    }
    assert!(panel(&s)["label"].is_null());
}

#[test]
fn c8_without_a_stock_the_slab_is_as_deep_as_the_deepest_cut() {
    let (mut s, _, _) = page();
    assert!(s.toggle_cnc_panel());
    let frame = s.cnc_panel_frame(false).unwrap();
    assert!(!frame.masked && !frame.walls.is_empty());
    assert!(
        (f64::from(frame.bottom) + 3.0).abs() < 1e-6,
        "{}",
        frame.bottom
    );
    assert!(panel(&s)["label"].is_null());
}

#[test]
fn c9_the_selected_rows_moves_are_highlighted() {
    let (mut s, a, b) = page();
    let page = s.active_cnc().unwrap();
    let view = s.held_cnc_job(&page);
    assert!(
        s.cnc_panel_lit(&page, &view).is_empty(),
        "no selection, nothing lit"
    );
    s.set_cnc_panel_highlight(&[b.to_text()]);
    let lit = s.cnc_panel_lit(&page, &view);
    let second = page.operations.iter().position(|op| op.id == b).unwrap();
    assert!(!lit.is_empty() && lit.iter().all(|&k| view.list_index[k] == second));
    let ranges = super::panel_frame::highlight_moves(&view.job, &lit);
    let want: Vec<usize> = (0..view.job.moves.len())
        .filter(|&k| lit.contains(&view.job.moves[k].operation))
        .collect();
    let got: Vec<usize> = ranges.into_iter().flatten().collect();
    assert_eq!(got, want);
    s.set_cnc_panel_highlight(&[a.to_text(), b.to_text()]);
    assert_eq!(s.cnc_panel_lit(&page, &view).len(), view.list_index.len());
}

#[test]
fn c10_c17_the_panel_is_session_state_and_the_file_does_not_change() {
    let (mut s, _, _) = page();
    let before = s.pack("panel").unwrap();
    let cnc = s.active_cnc().unwrap().page.id;
    assert!(s.toggle_cnc_panel());
    s.cnc_panel_drag(50.0, 0.0, false);
    let camera = s.cnc_panel_camera_at_press();
    let steps = s.undo_len();
    assert_eq!(s.pack("panel").unwrap(), before, "nothing in the file");
    assert_eq!(s.undo_len(), steps, "no history step");
    // Another page kind hides it; coming back shows it as it was.
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    assert!(!s.cnc_panel_open());
    assert!(s.activate_page(&cnc));
    assert!(s.cnc_panel_open());
    assert_eq!(s.cnc_panel_camera_at_press(), camera);
    // A reload opens it closed, at the start view.
    let mut again = Session::open(4_244, &before).unwrap();
    assert!(again.activate_page(&cnc));
    assert!(!again.cnc_panel_open());
    let page = again.active_cnc().unwrap();
    assert_eq!(
        again.cnc_panel_camera_now(&page),
        again.cnc_panel_start_view(&page)
    );
}

#[test]
fn c13_c14_a_page_gets_the_finest_cell_its_extent_allows() {
    let (mut s, _, _) = page();
    // 300 x 300 mm without a stock: 0.05 mm would be 36 million cells.
    assert_eq!(s.cnc_map_grid().unwrap().cell_mm(), 0.1);
    // The 120 x 80 mm stock: 3.84 million cells at 0.05 mm.
    stock(&mut s);
    let grid = s.cnc_map_grid().unwrap();
    assert_eq!(grid.cell_mm(), 0.05);
    assert_eq!((grid.cols(), grid.rows()), (2_400, 1_600));
}

/// Review 1: the session that replaces another (New, Open) takes over the panel surface's size.
#[test]
fn review1_a_new_session_takes_over_the_panel_surface_size() {
    let mut old = Session::new(7_001);
    old.set_cnc_panel_size(450.0, 800.0);
    let mut next = Session::new(7_002);
    next.cnc_panel_continue(&old);
    assert_eq!(next.cnc_panel_size(), (450.0, 800.0));
}
