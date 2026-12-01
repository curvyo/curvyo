//! Session tests of `specs/0159-cutting-plotter` slice 3: Score and Perforate, the blade offset
//! and the overcut (criteria 31 to 39).

use curvyo_cutter_core::{GENERIC_HPGL_CUTTER, MoveKind, OpKind};
use curvyo_document_core::{Direction, NodeId, Point, RectBounds};
use curvyo_geometry_core::PointUm;
use serde_json::Value;

use super::super::Session;
use super::job::JobBuild;

const PLOTTER: &str = "curvyo.cutter";

fn plotter(seed: u64) -> Session {
    let mut s = Session::new(seed);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind(PLOTTER, None).unwrap();
    s
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.plotter_view_json()).unwrap()
}

/// A rectangle `size` mm square at `(left, top)` mm of the page origin.
fn square(s: &mut Session, left: f64, top: f64, size: f64) -> NodeId {
    let at = s.active_plotter().unwrap().page.origin;
    s.document.create_rect(RectBounds::from_corners(
        Point::new(at.x + left, at.y + top),
        Point::new(at.x + left + size, at.y + top + size),
    ))
}

fn press(s: &mut Session, kind: &str, items: &[NodeId], shift: bool) -> NodeId {
    s.selection.set(items);
    let id = s.press_plotter_kind(kind, shift).unwrap();
    s.selection.set(&[]);
    id
}

fn names(s: &Session) -> Vec<String> {
    view(s)["operations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|op| op["name"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn criterion_31_score_and_perforate_take_the_selection_like_cut_and_draw() {
    let mut s = plotter(159_301);
    let kinds: Vec<Value> = view(&s)["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k["kind"].clone())
        .collect();
    // Slice 4 (criterion 46) puts the Maker 3's tool kinds between them.
    assert_eq!(
        kinds,
        [
            "cut",
            "wavy",
            "perforate",
            "score",
            "deboss",
            "engrave_line",
            "foil",
            "draw"
        ],
        "bar order"
    );
    let circle = square(&mut s, 10.0, 10.0, 20.0);
    let other = square(&mut s, 50.0, 10.0, 20.0);
    let score = press(&mut s, "score", &[circle], false);
    assert_eq!(names(&s), ["Score 1"]);
    let perforate = press(&mut s, "perforate", &[circle], true);
    assert_ne!(perforate, score);
    assert_eq!(names(&s), ["Score 1", "Perforate 1"]);
    assert_eq!(
        press(&mut s, "score", &[other], false),
        score,
        "the last Score"
    );
    let ops = s.active_plotter().unwrap().operations;
    assert_eq!(ops[0].members.len(), 2);
    // Cuts last on: a new Score goes before the cutting kinds (criterion 37).
    press(&mut s, "score", &[other], true);
    assert_eq!(names(&s), ["Score 1", "Score 2", "Perforate 1"]);
}

#[test]
fn criterion_32_a_score_follows_the_line_a_draw_follows() {
    let mut s = plotter(159_302);
    let item = square(&mut s, 10.0, 10.0, 30.0);
    press(&mut s, "score", &[item], false);
    let page = s.active_plotter().unwrap();
    let scored = s.plotter_job(&page, JobBuild::Export).job;
    s.undo();
    press(&mut s, "draw", &[item], false);
    let page = s.active_plotter().unwrap();
    let drawn = s.plotter_job(&page, JobBuild::Export).job;
    assert_eq!(scored.operations[0].paths, drawn.operations[0].paths);
}

#[test]
fn criteria_33_38_perforate_cuts_53_dashes_and_the_view_draws_them() {
    let mut s = plotter(159_303);
    let item = square(&mut s, 10.0, 10.0, 40.0);
    press(&mut s, "perforate", &[item], false);
    let page = s.active_plotter().unwrap();
    let job = s.plotter_job(&page, JobBuild::Cached).job;
    assert_eq!(job.operations[0].paths[0].pieces.len(), 53, "criterion 33");
    let checked = s.plotter_effects(&page, None).unwrap();
    let effect = &checked.ops[0][0].effect;
    assert_eq!(
        effect[0].dashes.len(),
        53,
        "the view draws each dash (criterion 38)"
    );
    let row = &view(&s)["operations"][0];
    assert_eq!(
        row["line3"], "2 mm cut, 1 mm gap",
        "Design Space shows the lengths"
    );
    assert_eq!(row["unfolds"], true);
}

#[test]
fn criteria_34_35_36_the_knife_numbers_run_on_hpgl_only() {
    let mut s = plotter(159_304);
    let item = square(&mut s, 0.0, 0.0, 50.0);
    let cut = press(&mut s, "cut", &[item], false);
    assert_eq!(
        s.edit_plotter_setting(cut, "blade_offset_mm", "2.5"),
        Err("Blade offset is 0.00 to 2.00 mm.".to_owned())
    );
    assert_eq!(
        s.edit_plotter_setting(cut, "blade_offset_mm", "0.25"),
        Ok(true)
    );
    assert_eq!(
        s.history_target_name(Direction::Undo).unwrap_or_default(),
        "Edit settings"
    );
    assert_eq!(s.edit_plotter_setting(cut, "overcut_mm", "2"), Ok(true));
    let page = s.active_plotter().unwrap();
    let tip = s.plotter_job(&page, JobBuild::Cached).job;
    assert_eq!(
        tip.operations[0].paths[0].pieces[0][0],
        PointUm::new(0, 0),
        "Design Space keeps the tip path (criterion 40)"
    );
    assert!(s.pick_plotter_profile(GENERIC_HPGL_CUTTER.id));
    let page = s.active_plotter().unwrap();
    let held = s.plotter_job(&page, JobBuild::Cached).job;
    let piece = &held.operations[0].paths[0].pieces[0];
    assert_eq!(
        piece[0],
        PointUm::new(250, 0),
        "the holder path (criterion 34)"
    );
    assert_eq!(
        piece.last(),
        Some(&PointUm::new(2_250, 0)),
        "2 mm overcut, then the offset (criterion 35)"
    );
    let row = &view(&s)["operations"][0];
    assert_eq!(row["numbers"]["blade_offset_mm"], 0.25);
    assert_eq!(row["numbers"]["overcut_mm"], 2.0);
}

#[test]
fn criterion_39_the_toolpath_view_draws_no_lifts() {
    let mut s = plotter(159_305);
    s.show_default_view();
    assert!(s.pick_plotter_profile(GENERIC_HPGL_CUTTER.id));
    let item = square(&mut s, 10.0, 10.0, 40.0);
    press(&mut s, "perforate", &[item], false);
    let page = s.active_page().id;
    assert!(s.toggle_toolpath_view(&page));
    let page = s.active_plotter().unwrap();
    let job = s.plotter_job(&page, JobBuild::Cached).job;
    let moves = job.moves();
    let lifts = moves
        .iter()
        .filter(|m| matches!(m.kind, MoveKind::Lift { .. }))
        .count();
    assert_eq!(lifts, 52);
    let look = s.plotter_look(&page);
    assert_eq!(look.segments.len(), moves.len() - lifts);
    assert_eq!(look.arrows.len(), 1, "one arrowhead per path");
    assert_eq!(job.operations[0].kind, OpKind::Perforate);
    assert!(job.lengths_mm().travel > 0.0 && job.lengths_mm().travel < 20.0);
}
