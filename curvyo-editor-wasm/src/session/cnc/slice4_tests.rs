//! Session tests of `specs/0161-cnc-output` slice 4 (criteria 48, 49, 51 to 55, 59): the V-carve
//! kind and its tool pick, ball end mills and V-bits in the Tools tab, the Tabs numbers and their
//! "Placed" line, own tabs from the register, the uncut-middle warn check and the Operations
//! view's tabs and V-carve looks.
#![allow(clippy::many_single_char_names)]

use curvyo_cnc_core::ItemLoops;
use curvyo_document_core::{Direction, NodeId, Point, RectBounds};
use serde_json::{Value, json};

use super::super::Session;
use super::super::operations::KindView;

const CNC: &str = "curvyo.cnc";

fn cnc() -> Session {
    let mut s = Session::new(161_401);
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

fn texts(s: &Session) -> Vec<String> {
    view(s)["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["text"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn c48_c52_v_carve_takes_v_bits_only_and_its_row_reads_the_bit_and_max_depth() {
    let mut s = cnc();
    let a = rect(&mut s, 20.0, 20.0, 100.0, 10.0);
    s.selection.set(&[a]);
    let family = s.active_family().unwrap();
    let bar: Vec<KindView> = s
        .family_operations_view(&family)
        .select_bar_kinds
        .unwrap()
        .iter()
        .map(|k| k.kind)
        .collect();
    assert!(bar.contains(&KindView::VCarve));
    assert_eq!(bar.last(), Some(&KindView::Dogbone));
    let v = s.add_cnc_tool("v_bit", [7; 16]).unwrap();
    let ball = s.add_cnc_tool("ball", [8; 16]).unwrap();
    let tools = view(&s)["tools"].clone();
    let find = |id: &str| {
        tools
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(find(&v)["name"], "V 90° 12.7 mm");
    assert_eq!(
        find(&v)["line2"],
        "90° · tip 0 mm · 800 mm/min · 12,000 rpm"
    );
    assert_eq!(find(&ball)["name"], "Ball 3.175 mm");
    let carve = press(&mut s, "v_carve", &[a]);
    let r = row(&s, carve);
    assert_eq!(r["name"], "V-carve 1");
    assert_eq!(r["line2"], "V-carve · 1 item");
    assert_eq!(r["line3"], "V 90° 12.7 mm, max 3 mm");
    let picks: Vec<&str> = r["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    assert_eq!(picks, ["builtin-v90-12-7", v.as_str()]);
    let profile = press(&mut s, "profile_outside", &[a]);
    assert_eq!(s.edit_cnc_setting(profile, "tool", &v), Err(String::new()));
    assert_eq!(s.edit_cnc_setting(profile, "tool", &ball), Ok(true));
    assert_eq!(
        s.edit_cnc_setting(carve, "max_depth_mm", "0"),
        // Criterion 133: the limit is the bit's cutting length now, not the Z travel.
        Err("Max depth is 0.1 to 12.7 mm.".to_owned())
    );
    assert_eq!(s.edit_cnc_setting(carve, "max_depth_mm", "10"), Ok(true));
    assert_eq!(
        s.history_target_name(Direction::Undo).unwrap_or_default(),
        "Edit settings"
    );
    assert_eq!(
        s.edit_cnc_tool(&v, "angle_deg", "10"),
        Err("Angle is 20 to 150°.".to_owned())
    );
}

#[test]
fn c49_c54_tabs_numbers_keep_their_ranges_and_the_placed_line_shows_fewer() {
    let mut s = cnc();
    let a = rect(&mut s, 20.0, 20.0, 30.0, 20.0);
    let profile = press(&mut s, "profile_outside", &[a]);
    let numbers = row(&s, profile)["numbers"].clone();
    assert_eq!(
        (
            &numbers["tab_count"],
            &numbers["tab_width_mm"],
            &numbers["tab_height_mm"],
            &numbers["tab_skip_inner"]
        ),
        (&json!(0), &json!(5.0), &json!(1.5), &json!(false))
    );
    assert_eq!(
        s.edit_cnc_setting(profile, "tab_height_mm", "12"),
        Err("Height is 0.1 to 10.0 mm.".to_owned())
    );
    let steps = s.undo_len();
    assert_eq!(s.edit_cnc_setting(profile, "tab_count", "4"), Ok(true));
    assert_eq!(s.undo_len(), steps + 1);
    // 100 mm of outline fit floor(100 / 32.7) = 3 tabs of 5 mm with the 3.175 mm tool.
    assert_eq!(
        row(&s, profile)["numbers"]["tabsPlaced"],
        "Placed: 3 per path"
    );
}

/// The tab lifts the Operations view's cut of the item at list index `at` holds.
fn lifts(s: &Session, at: usize) -> usize {
    let page = s.active_cnc().unwrap();
    let checked = s.cnc_effects(&page, None).unwrap();
    match &checked.ops[at][0].effect.loops {
        ItemLoops::Loops(l) => l.iter().map(|l| l.lifts.len()).sum(),
        _ => 0,
    }
}

#[test]
fn c51_c55_c59_own_tabs_read_from_the_register_and_a_damaged_one_runs_nothing() {
    let mut s = cnc();
    let a = rect(&mut s, 20.0, 20.0, 50.0, 30.0);
    let profile = press(&mut s, "profile_outside", &[a]);
    assert_eq!(s.edit_cnc_setting(profile, "tab_count", "4"), Ok(true));
    assert_eq!(lifts(&s, 0), 4);
    let _ = s.cnc_regenerations_for_tests();
    // Height reshapes the job, not the look (criterion 55).
    assert_eq!(s.edit_cnc_setting(profile, "tab_height_mm", "2"), Ok(true));
    assert_eq!(lifts(&s, 0), 4);
    assert_eq!(s.cnc_regenerations_for_tests(), 0, "Height keeps the cut");
    let key = curvyo_document_core::member_key_text(&[a]);
    let write = |s: &mut Session, value: Value| {
        s.document
            .write_operation_tabs(profile, &key, value.as_object(), "Edit tabs")
            .unwrap();
    };
    write(&mut s, json!({ "0": [{ "at": 250_000_000 }] }));
    assert_eq!(lifts(&s, 0), 1, "the item's own tab");
    write(&mut s, json!({ "0": [{ "at": 1_000_000_000_u64 }] }));
    let v = view(&s);
    assert_eq!(
        v["notice"],
        "Some stored values could not be read and show their defaults."
    );
    let page = s.active_cnc().unwrap();
    let job = s.cnc_job(&page, super::job::CncBuild::Cached);
    assert!(job.job.is_empty(), "the damaged item runs nothing");
}

/// Since slice 5 (criterion 61) the built-in V-bit is always there: a V-carve takes it and runs;
/// "needs a V-bit" stays for a page whose tools hold none (no longer reachable in the app).
#[test]
fn c52_a_v_carve_takes_the_built_in_v_bit() {
    let mut s = cnc();
    let a = rect(&mut s, 20.0, 20.0, 100.0, 10.0);
    let carve = press(&mut s, "v_carve", &[a]);
    assert_eq!(row(&s, carve)["numbers"]["tool"], "builtin-v90-12-7");
    assert_eq!(view(&s)["exportAllowed"], true);
    assert_eq!(view(&s)["notice"], Value::Null);
    let v = s.add_cnc_tool("v_bit", [7; 16]).unwrap();
    assert_eq!(s.edit_cnc_setting(carve, "tool", &v), Ok(true));
    assert_eq!(view(&s)["exportAllowed"], true);
}

#[test]
fn c53_a_strip_wider_than_the_bit_reaches_warns_and_does_not_block() {
    let mut s = cnc();
    let a = rect(&mut s, 20.0, 20.0, 100.0, 30.0);
    let v = s.add_cnc_tool("v_bit", [7; 16]).unwrap();
    let carve = press(&mut s, "v_carve", &[a]);
    assert_eq!(s.edit_cnc_setting(carve, "tool", &v), Ok(true));
    assert_eq!(row(&s, carve)["numbers"]["tool"], v.as_str());
    assert_eq!(s.edit_cnc_setting(carve, "max_depth_mm", "5"), Ok(true));
    assert!(
        texts(&s).contains(&"1 item is wider than the V-bit reaches; its middle stays.".to_owned()),
        "{:?}",
        texts(&s)
    );
    assert_eq!(view(&s)["exportAllowed"], true);
    let page = s.active_cnc().unwrap();
    let checked = s.cnc_effects(&page, None).unwrap();
    let ItemLoops::Carve(c) = &checked.ops[0][0].effect.loops else {
        panic!("a carve")
    };
    assert!(c.uncut && (c.r_cap - 5.0).abs() < 1e-9);
    // The look: the region minus its middle, two rings of the band.
    assert!(checked.ops[0][0].effect.band.len() >= 2);
}

/// `specs/0161-cnc-output` criteria 132 to 134: a V-carve's Max depth stops at its bit's cutting
/// length; "Go deeper than the bit" lifts it to the Z travel and the warn check says so; a tool
/// change to a shorter bit keeps the stored value and warns.
#[test]
fn c133_max_depth_stops_at_the_cutting_length_and_go_deeper_lifts_it() {
    let mut s = cnc();
    let a = rect(&mut s, 20.0, 20.0, 100.0, 10.0);
    let carve = press(&mut s, "v_carve", &[a]);
    // The built-in V 90 degree 12.7 mm cuts 12.7 mm.
    assert_eq!(row(&s, carve)["numbers"]["maxDepth"], 12.7);
    let v = s.add_cnc_tool("v_bit", [7; 16]).unwrap();
    assert_eq!(s.edit_cnc_tool(&v, "cutting_length_mm", "4"), Ok(true));
    assert_eq!(s.edit_cnc_setting(carve, "tool", &v), Ok(true));
    assert_eq!(row(&s, carve)["numbers"]["maxDepth"], 4.0);
    assert_eq!(
        s.edit_cnc_setting(carve, "max_depth_mm", "5"),
        Err("Max depth is 0.1 to 4.0 mm.".to_owned())
    );
    assert_eq!(s.edit_cnc_setting(carve, "go_deeper", "on"), Ok(true));
    assert_eq!(row(&s, carve)["numbers"]["go_deeper"], true);
    assert_eq!(row(&s, carve)["numbers"]["maxDepth"], 60.0);
    assert_eq!(s.edit_cnc_setting(carve, "max_depth_mm", "5"), Ok(true));
    assert!(
        texts(&s).contains(&"V-carve 1 goes deeper than the bit cuts (4 mm).".to_owned()),
        "{:?}",
        texts(&s)
    );
    // Off again with the value kept: the stored value is not rewritten, the check names it.
    assert_eq!(s.edit_cnc_setting(carve, "go_deeper", "off"), Ok(true));
    assert_eq!(row(&s, carve)["numbers"]["max_depth_mm"], 5.0);
    assert!(
        texts(&s)
            .contains(&"V-carve 1: Max depth 5 mm is deeper than the bit cuts (4 mm).".to_owned()),
        "{:?}",
        texts(&s)
    );
    assert_eq!(view(&s)["exportAllowed"], true, "a warning, never a block");
}

fn undo_name(s: &mut Session) -> String {
    s.history_target_name(Direction::Undo).unwrap_or_default()
}

/// The point at `arc_mm` along the first tab outline of `op`, in document mm.
fn on_outline(s: &Session, op: NodeId, arc_mm: f64) -> Point {
    let outline = s.tab_outlines(Some(op)).remove(0);
    let (x, y) = outline.measured.point_at(arc_mm * 1000.0);
    Point::new(x / 1000.0 + outline.origin.x, y / 1000.0 + outline.origin.y)
}

fn centres_mm(s: &Session, op: NodeId) -> Vec<f64> {
    s.tab_outlines(Some(op))
        .remove(0)
        .spans
        .iter()
        .map(|span| span.centre / 1000.0)
        .collect()
}

/// The shortest stretch the tool mills at full depth between two lifts of the first item's
/// loop, in mm.
fn shortest_milled(s: &Session) -> f64 {
    let page = s.active_cnc().unwrap();
    let checked = s.cnc_effects(&page, None).unwrap();
    let ItemLoops::Loops(loops) = &checked.ops[0][0].effect.loops else {
        panic!("a Profile's loops")
    };
    let l = &loops[0];
    let mut run: Vec<curvyo_geometry_core::PointUm> = l
        .points
        .iter()
        .copied()
        .map(curvyo_geometry_core::PointUm::of_mm)
        .collect();
    run.push(run[0]);
    let run = curvyo_geometry_core::MeasuredPolyline::new(run, false);
    let stretches = curvyo_cnc_core::lift_stretches(&run, &l.lifts, true);
    stretches
        .windows(2)
        .map(|pair| (pair[1].0 - pair[0].1) / 1000.0)
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn c51_tab_handles_on_a_cnc_page_add_move_delete_widen_and_return_to_the_operations() {
    let mut s = cnc();
    let a = rect(&mut s, 20.0, 20.0, 100.0, 30.0);
    let profile = press(&mut s, "profile_outside", &[a]);
    assert_eq!(s.edit_cnc_setting(profile, "tab_count", "2"), Ok(true));
    let page = s.active_cnc().unwrap();
    let before = s.cnc_job(&page, super::job::CncBuild::Export).job;
    s.selection.set(&[a]);
    // The handles sit where the job lifts: criterion 50's 65 and 195 mm of the 260 mm outline.
    let centres = centres_mm(&s, profile);
    assert_eq!(centres.len(), 2);
    assert!((centres[0] - 65.0).abs() < 1e-6 && (centres[1] - 195.0).abs() < 1e-6);
    assert!(s.tabs_tool_shown());
    let family = s.active_family().unwrap();
    assert_eq!(s.family_operations_view(&family).tabs_tool, Some(false));
    assert!(s.set_tabs_tool(true));
    assert_eq!(s.family_operations_view(&family).tabs_tool, Some(true));
    // Add between the two.
    assert!(s.tab_press(on_outline(&s, profile, 130.0)));
    assert_eq!(undo_name(&mut s), "Add tab");
    assert_eq!(centres_mm(&s, profile).len(), 3);
    assert!(s.tab_outlines(Some(profile))[0].own);
    assert_eq!(lifts(&s, 0), 3);
    assert!(s.family_operations_view(&family).tab_chip.is_some());
    // A drag towards its neighbour (starting at 192.5 mm) stops one tool diameter short.
    let from = s.current_tab_chip().unwrap().at;
    assert!(s.tab_press(from));
    assert!(s.tab_drag_end(on_outline(&s, profile, 192.0)));
    assert_eq!(undo_name(&mut s), "Move tab");
    // Each lift is Width + D on the tool path, so 2 D between the tabs mills D between the lifts.
    let moved = centres_mm(&s, profile)[1];
    assert!(
        (moved - (192.5 - 2.0 * 3.175 - 2.5)).abs() < 0.01,
        "stopped at {moved}"
    );
    let milled = shortest_milled(&s);
    assert!(
        (milled - 3.175).abs() < 0.01,
        "one tool diameter is milled between two lifts: {milled}"
    );
    // Its own width: the mill's range, then one step.
    assert_eq!(
        s.set_current_tab_width(Some(0.5)),
        Err("Width is 1 to 50 mm.".to_owned())
    );
    assert_eq!(
        s.set_current_tab_width(Some(6.0)),
        Err("No room for this width.".to_owned()),
        "6 mm would leave 5.85 mm, under twice the tool's diameter"
    );
    assert_eq!(s.set_current_tab_width(Some(4.0)), Ok(true));
    assert_eq!(undo_name(&mut s), "Tab width");
    let chip = s.current_tab_chip().unwrap();
    assert!(chip.own_width && (chip.width_mm - 4.0).abs() < 1e-9);
    assert!(s.delete_current_tab());
    assert_eq!(undo_name(&mut s), "Delete tab");
    assert_eq!(lifts(&s, 0), 2);
    // Back to the operation's: the job is the operation's again, move for move.
    assert!(s.set_selection_tabs_own(profile, false));
    assert_eq!(undo_name(&mut s), "Back to the operation's");
    let page = s.active_cnc().unwrap();
    assert_eq!(s.cnc_job(&page, super::job::CncBuild::Export).job, before);
    assert!(s.set_selection_tabs_own(profile, true));
    assert_eq!(undo_name(&mut s), "Own tabs");
    let page = s.active_cnc().unwrap();
    assert_eq!(
        s.cnc_job(&page, super::job::CncBuild::Export).job,
        before,
        "Own copies what it shows"
    );
}

#[test]
fn c51_own_tabs_that_cover_a_path_warn_and_the_select_bar_returns_them_to_the_operations() {
    let mut s = cnc();
    let a = rect(&mut s, 20.0, 20.0, 10.0, 10.0);
    let profile = press(&mut s, "profile_outside", &[a]);
    s.selection.set(&[a]);
    let family = s.active_family().unwrap();
    assert_eq!(s.family_operations_view(&family).tabs_back, None);
    // Eight own tabs of 4.5 mm leave 0.5 mm between them on the 40 mm outline; their lifts of
    // Width + D overlap on the tool path, which then mills nothing (`0139` criterion 10).
    let key = curvyo_document_core::member_key_text(&[a]);
    let tabs: Vec<Value> = (0..8_u64)
        .map(|k| json!({ "at": 62_500_000 + k * 125_000_000, "width_mm": 4.5 }))
        .collect();
    let record = json!({ "0": tabs });
    s.document
        .write_operation_tabs(profile, &key, record.as_object(), "Edit tabs")
        .unwrap();
    assert!(
        texts(&s).contains(&"1 path is covered by tabs and cuts nothing.".to_owned()),
        "{:?}",
        texts(&s)
    );
    let check = view(&s)["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["text"] == "1 path is covered by tabs and cuts nothing.")
        .cloned()
        .unwrap();
    assert_eq!(check["severity"], "warn");
    assert_eq!(check["items"], json!([a]), "the count selects the item");
    // The Select bar's action after the Tabs toggle: back to the operation's tabs, one step.
    assert_eq!(s.family_operations_view(&family).tabs_back, Some(profile));
    assert!(s.set_selection_tabs_own(profile, false));
    assert_eq!(undo_name(&mut s), "Back to the operation's");
    assert_eq!(s.family_operations_view(&family).tabs_back, None);
    assert!(!texts(&s).iter().any(|t| t.contains("covered by tabs")));
}
