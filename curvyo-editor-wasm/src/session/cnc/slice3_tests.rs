//! Session tests of `specs/0161-cnc-output` slice 3 (criteria 33, 35, 37, 40 to 43): the
//! Select-bar kinds, tool kinds, the drill warn check, one tool per job, Value-field ranges, the
//! Operations view of a Pocket and a Drill and the Toolpath readout's peck.
#![allow(clippy::many_single_char_names)]

use curvyo_cnc_core::{ItemLoops, MoveKind};
use curvyo_document_core::{Direction, EllipseFrame, Length, NodeId, Point, RectBounds};
use serde_json::Value;

use super::super::Session;
use super::super::operations::KindView;

const CNC: &str = "curvyo.cnc";

fn cnc() -> Session {
    let mut s = Session::new(161_301);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind(CNC, None).unwrap();
    s
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.cnc_view_json()).unwrap()
}

fn rect(s: &mut Session, x: f64, y: f64, w: f64) -> NodeId {
    let o = s.active_cnc().unwrap().page.origin;
    s.document.create_rect(RectBounds::from_corners(
        Point::new(o.x + x, o.y + y),
        Point::new(o.x + x + w, o.y + y + w),
    ))
}

fn circle(s: &mut Session, x: f64, y: f64, d: f64) -> NodeId {
    let o = s.active_cnc().unwrap().page.origin;
    s.document.create_ellipse(EllipseFrame {
        center: Point::new(o.x + x, o.y + y),
        rx: Length::from_mm(d / 2.0),
        ry: Length::from_mm(d / 2.0),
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

fn texts(s: &Session) -> Vec<String> {
    view(s)["checks"]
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

/// The rings each item of operation `at` (list index) shows in the Operations view.
fn rings(s: &Session, at: usize) -> usize {
    let page = s.active_cnc().unwrap();
    let checked = s.cnc_effects(&page, None).unwrap();
    match &checked.ops[at][0].effect.loops {
        ItemLoops::Rings(r) => r.rings.len(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn c33_the_select_bar_offers_five_kinds_and_drill_creates_drill_1() {
    let mut s = cnc();
    let c = circle(&mut s, 50.0, 50.0, 5.0);
    s.selection.set(&[c]);
    let family = s.active_family().unwrap();
    let bar: Vec<KindView> = s
        .family_operations_view(&family)
        .select_bar_kinds
        .unwrap()
        .iter()
        .map(|k| k.kind)
        .collect();
    assert_eq!(
        bar,
        [
            KindView::ProfileOutside,
            KindView::ProfileInside,
            KindView::ProfileOnLine,
            KindView::Pocket,
            KindView::Drill,
            KindView::VCarve,
            // `bn46`: the rarer kinds behind ">>".
            KindView::Face,
            KindView::Bore,
            KindView::Chamfer,
            KindView::Dogbone
        ]
    );
    let id = s.press_operation_kind("drill", false).unwrap();
    let r = row(&s, id);
    assert_eq!(r["name"], "Drill 1");
    assert_eq!(r["kind"], "drill");
    assert_eq!(r["line2"], "Drill · 1 item");
    let pocket = press(&mut s, "pocket", &[c]);
    assert_eq!(row(&s, pocket)["name"], "Pocket 1");
    let on_line = press(&mut s, "profile_on_line", &[c]);
    assert_eq!(row(&s, on_line)["line2"], "Profile · On the line · 1 item");
}

#[test]
fn c35_a_drill_tool_is_named_by_kind_and_the_tool_pick_filters_by_kind() {
    let mut s = cnc();
    let drill = s.add_cnc_tool("drill", [5; 16]).unwrap();
    assert_eq!(s.edit_cnc_tool(&drill, "diameter_mm", "5"), Ok(true));
    assert_eq!(
        s.edit_cnc_tool(&drill, "step_down_mm", "1"),
        Err(String::new())
    );
    let tools = view(&s)["tools"].clone();
    let own = tools
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == drill.as_str())
        .unwrap();
    assert_eq!(own["name"], "Drill 5 mm");
    let c = circle(&mut s, 50.0, 50.0, 5.0);
    let drill_op = press(&mut s, "drill", &[c]);
    let profile = press(&mut s, "profile_outside", &[c]);
    let picks = |id| -> Vec<String> {
        row(&s, id)["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_owned())
            .collect()
    };
    // Since slice 5 the picks start with the built-ins (criterion 61).
    assert_eq!(picks(profile), ["Flat 3.175 mm", "Ball 3.175 mm"]);
    assert_eq!(
        picks(drill_op),
        ["Flat 3.175 mm", "Drill 3 mm", "Drill 5 mm"]
    );
    assert_eq!(
        s.edit_cnc_setting(profile, "tool", &drill),
        Err(String::new())
    );
    assert_eq!(s.edit_cnc_setting(drill_op, "tool", &drill), Ok(true));
}

#[test]
fn c37_c40_larger_holes_warn_and_a_second_tool_blocks() {
    let mut s = cnc();
    let holes: Vec<NodeId> = [40.0, 60.0, 80.0]
        .iter()
        .map(|&x| circle(&mut s, x, 50.0, 8.0))
        .collect();
    press(&mut s, "drill", &holes);
    let warn = "warn: 3 holes are larger than the drill; drilled at their centre only.";
    assert!(texts(&s).iter().any(|t| t == warn), "{:?}", texts(&s));
    assert!(warn.len() - 6 <= 70);
    assert_eq!(view(&s)["exportAllowed"], true, "a warn does not block");
    let checks = view(&s)["checks"].clone();
    let selected = checks
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["text"].as_str().unwrap().starts_with("3 holes"))
        .unwrap()["items"]
        .as_array()
        .unwrap()
        .len();
    assert_eq!(selected, 3, "the count selects the items");
    // Slice 6 (criterion 71, ends Frage 500 A): a drill next to an end mill changes tool.
    let drill = s.add_cnc_tool("drill", [6; 16]).unwrap();
    let op = s.active_cnc().unwrap().operations[0].id;
    assert_eq!(s.edit_cnc_setting(op, "tool", &drill), Ok(true));
    let part = rect(&mut s, 120.0, 20.0, 40.0);
    press(&mut s, "profile_outside", &[part]);
    assert!(
        texts(&s).iter().all(|t| !t.contains("One tool per job")),
        "{:?}",
        texts(&s)
    );
    assert_eq!(view(&s)["exportAllowed"], true);
}

#[test]
fn c41_step_over_and_peck_keep_their_ranges_each_one_step() {
    let mut s = cnc();
    let a = rect(&mut s, 20.0, 20.0, 20.0);
    let pocket = press(&mut s, "pocket", &[a]);
    assert_eq!(
        s.edit_cnc_setting(pocket, "step_over_pct", "95"),
        Err("Step-over is 10 to 90 %.".to_owned())
    );
    let steps = s.undo_len();
    assert_eq!(s.edit_cnc_setting(pocket, "step_over_pct", "50"), Ok(true));
    assert_eq!(s.undo_len(), steps + 1);
    assert_eq!(
        s.history_target_name(Direction::Undo).unwrap_or_default(),
        "Edit settings"
    );
    let c = circle(&mut s, 100.0, 100.0, 3.0);
    let drill = press(&mut s, "drill", &[c]);
    assert_eq!(
        s.edit_cnc_setting(drill, "peck_mm", "6"),
        Err("Peck is 0 or 0.1 to 3.0 mm.".to_owned())
    );
    assert_eq!(row(&s, drill)["line3"], "Ø 3.175 mm, 3 mm deep, peck 1 mm");
    assert_eq!(
        row(&s, pocket)["line3"],
        "Ø 3.175 mm, 3 mm deep, 3 levels, 50 %"
    );
}

#[test]
fn c42_a_step_over_change_redraws_the_rings_and_undo_restores_them() {
    let mut s = cnc();
    let a = rect(&mut s, 20.0, 20.0, 20.0);
    let pocket = press(&mut s, "pocket", &[a]);
    let at_40 = rings(&s, 0);
    assert_eq!(at_40, 7);
    // The drawn rings are the job's: every cutting move's XY lies on a drawn ring or link.
    let page = s.active_cnc().unwrap();
    let job = s.cnc_job(&page, super::job::CncBuild::Export);
    let checked = s.cnc_effects(&page, None).unwrap();
    let ItemLoops::Rings(drawn) = &checked.ops[0][0].effect.loops else {
        panic!()
    };
    let h = page.page.size.height.as_mm();
    for m in job.job.moves.iter().filter(|m| m.kind == MoveKind::Cut) {
        let p = curvyo_cnc_core::work_to_page(m.to, h);
        let near = drawn
            .rings
            .iter()
            .flat_map(|r| r.points.iter())
            .map(|q| q.vector_to(p).length())
            .fold(f64::INFINITY, f64::min);
        assert!(near <= 0.01, "{p:?}: {near}");
    }
    assert_eq!(s.edit_cnc_setting(pocket, "step_over_pct", "20"), Ok(true));
    let at_20 = rings(&s, 0);
    assert!((13..=15).contains(&at_20), "about double: {at_20}");
    // Depth does not change the look (criterion 42).
    let _ = s.cnc_regenerations_for_tests();
    assert_eq!(s.edit_cnc_setting(pocket, "depth_mm", "5"), Ok(true));
    let _ = rings(&s, 0);
    assert_eq!(s.cnc_regenerations_for_tests(), 0);
    s.undo();
    s.undo();
    assert_eq!(rings(&s, 0), at_40);
}

#[test]
fn c42_a_drill_draws_a_disc_of_the_drill_s_diameter_at_each_point() {
    let mut s = cnc();
    let c = circle(&mut s, 50.0, 60.0, 3.0);
    press(&mut s, "drill", &[c]);
    let page = s.active_cnc().unwrap();
    let checked = s.cnc_effects(&page, None).unwrap();
    let effect = &checked.ops[0][0].effect;
    let ItemLoops::Point(p) = effect.loops else {
        panic!()
    };
    assert!(p.at.vector_to(Point::new(50.0, 60.0)).length() < 0.01);
    assert_eq!(effect.band.len(), 1);
    for q in &effect.band[0] {
        assert!((q.vector_to(p.at).length() - 3.175 / 2.0).abs() < 0.01);
    }
    let list = s.frame_draw_list();
    assert_ne!(list.triangles.len(), 0);
}

#[test]
fn c43_the_readout_names_the_peck_while_the_head_is_in_a_drill() {
    let mut s = cnc();
    let c = circle(&mut s, 50.0, 50.0, 3.0);
    press(&mut s, "drill", &[c]);
    let page = s.active_cnc().unwrap();
    let job = s.cnc_job(&page, super::job::CncBuild::Cached);
    let second = job
        .job
        .moves
        .iter()
        .position(|m| m.kind == MoveKind::Plunge && m.pass == 2)
        .unwrap();
    let t = f64::midpoint(job.move_end[second - 1], job.move_end[second]);
    let readout: Value = serde_json::from_str(&s.set_cnc_play(t)).unwrap();
    let text = readout["text"].as_str().unwrap();
    assert!(text.ends_with(" · peck 2 of 3"), "{text}");
}
