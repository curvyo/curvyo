//! Session tests of `specs/0159-cutting-plotter` slice 10: weeding and Depth (criteria 104 to 109).

use curvyo_cutter_core::{CRICUT_MAKER_CUTCUTGO, GENERIC_HPGL_CUTTER, PressurePct};
use curvyo_document_core::{Direction, NodeId, Point, RectBounds, ViewTransform};
use serde_json::Value;

use super::super::Session;
use super::job::JobBuild;

const PLOTTER: &str = "curvyo.cutter";

fn plotter(seed: u64, machine: Option<&str>) -> Session {
    let mut s = Session::new(seed);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind(PLOTTER, None).unwrap();
    if let Some(machine) = machine {
        assert!(s.pick_plotter_profile(machine));
    }
    s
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
    let view: Value = serde_json::from_str(&s.plotter_view_json()).unwrap();
    view["operations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == name)
        .unwrap()
        .clone()
}

fn edit(s: &mut Session, id: NodeId, field: &str, text: &str) {
    assert_eq!(s.edit_plotter_setting(id, field, text), Ok(true), "{field}");
    assert_eq!(
        s.history_target_name(Direction::Undo).unwrap_or_default(),
        "Edit settings"
    );
}

/// The job's paths of the first operation after its `parts` parts: (weed lines, boxes).
fn weeding_counts(s: &Session, parts: usize) -> (usize, usize) {
    let page = s.active_plotter().unwrap();
    let job = s.plotter_job(&page, JobBuild::Cached).job;
    let tail = &job.operations[0].paths[parts..];
    let lines = tail.iter().filter(|p| p.pieces[0].len() == 2).count();
    (lines, tail.len() - lines)
}

/// Criterion 104: a Cut row's Weeding group with its defaults, each field one step "Edit
/// settings" with the range messages of UX 26.1.
#[test]
fn c104_a_cut_row_has_the_weeding_group_with_its_defaults() {
    let mut s = plotter(159_1001, Some(GENERIC_HPGL_CUTTER.id));
    let a = square(&mut s, 20.0, 20.0, 20.0);
    let cut = press(&mut s, "cut", &[a]);
    let numbers = row(&s, "Cut 1")["numbers"].clone();
    assert_eq!(numbers["weeding_box"], false);
    assert_eq!(numbers["weeding_margin_mm"], 3.0);
    assert_eq!(numbers["weeding_lines"], false);
    assert_eq!(numbers["weeding_direction"], "both");
    assert_eq!(numbers["weeding_spacing_mm"], 25.0);
    assert_eq!(numbers["weeding_gap_mm"], 1.0);
    assert_eq!(
        numbers["weedDirection"]["cells"].as_array().unwrap().len(),
        3
    );
    assert_eq!(
        s.edit_plotter_setting(cut, "weeding_margin_mm", "60"),
        Err("Margin is 0 to 50 mm.".to_owned())
    );
    edit(&mut s, cut, "weeding_box", "true");
    edit(&mut s, cut, "weeding_lines", "true");
    edit(&mut s, cut, "weeding_direction", "horizontal");
    edit(&mut s, cut, "weeding_spacing_mm", "10");
    edit(&mut s, cut, "weeding_gap_mm", "2");
    edit(&mut s, cut, "weeding_margin_mm", "10");
    assert!(
        row(&s, "Cut 1")["line3"]
            .as_str()
            .unwrap()
            .ends_with(", 1 ×, box, weed lines")
    );
    let b = square(&mut s, 100.0, 20.0, 20.0);
    press(&mut s, "draw", &[b]);
    assert!(
        row(&s, "Draw 1")["numbers"]["weeding_box"].is_null(),
        "no Weeding on Draw"
    );
}

/// Criteria 105, 107: each design gets a box, cut after the weed lines; a group is one design,
/// and grouping rebuilds the boxes though no path moved.
#[test]
fn c105_c107_boxes_per_design_after_the_lines_and_a_group_is_one_design() {
    let mut s = plotter(159_1002, Some(GENERIC_HPGL_CUTTER.id));
    let a = square(&mut s, 20.0, 20.0, 20.0);
    let b = square(&mut s, 80.0, 20.0, 20.0);
    let cut = press(&mut s, "cut", &[a, b]);
    assert_eq!(weeding_counts(&s, 2), (0, 0), "weeding off: the parts only");
    edit(&mut s, cut, "weeding_box", "true");
    assert_eq!(weeding_counts(&s, 2), (0, 2));
    s.selection.set(&[a, b]);
    let _ = s.group_selection();
    s.selection.set(&[]);
    assert_eq!(
        weeding_counts(&s, 2),
        (0, 1),
        "one design, one box (the union)"
    );
    edit(&mut s, cut, "weeding_lines", "true");
    let page = s.active_plotter().unwrap();
    let job = s.plotter_job(&page, JobBuild::Cached).job;
    let paths = &job.operations[0].paths;
    assert_eq!(paths.last().unwrap().pieces[0].len(), 5, "the box last");
    assert_eq!(paths[2].pieces[0].len(), 2, "weed lines after the parts");
    let export = s.plotter_job(&page, JobBuild::Export).job;
    assert_eq!(*export, *job, "the file's builder is the view's");
}

/// Criteria 108, 109: Cut through writes its Through pressure, line 3 says so, the `CutcutGo` page
/// cuts 0.5 mm deeper; the Toolpath counts the weeding and the Operations view draws it.
#[test]
fn c108_c109_cut_through_and_the_weeding_in_the_views() {
    let mut s = plotter(159_1003, Some(GENERIC_HPGL_CUTTER.id));
    let a = square(&mut s, 20.0, 20.0, 20.0);
    let cut = press(&mut s, "cut", &[a]);
    let page = s.active_plotter().unwrap();
    let before = s.plotter_job(&page, JobBuild::Cached).job.lengths_mm().cut;
    let lists = |s: &Session| {
        let page = s.active_plotter().unwrap();
        let checked = s.plotter_effects(&page, None).unwrap();
        let view = (ViewTransform::new(1.0, Point::new(0.0, 0.0)), 1.0);
        super::effect::effect_lists(&page, &checked, view, &|_| false, (&[], false))
            .0
            .len()
    };
    assert_eq!(lists(&s), 1);
    edit(&mut s, cut, "weeding_box", "true");
    assert_eq!(lists(&s), 2, "the box in the Cut look, its own list");
    let page = s.active_plotter().unwrap();
    let after = s.plotter_job(&page, JobBuild::Cached).job.lengths_mm().cut;
    assert!(
        (after - before - 4.0 * 26.0).abs() < 0.01,
        "{after} {before}"
    );
    edit(&mut s, cut, "depth", "through");
    edit(&mut s, cut, "through_pressure_pct", "90");
    let r = row(&s, "Cut 1");
    assert_eq!(r["numbers"]["throughPressure"], true);
    assert!(r["line3"].as_str().unwrap().starts_with("Through 90 %, "));
    let force = GENERIC_HPGL_CUTTER
        .profile()
        .values
        .force
        .force_of(PressurePct::new(90).unwrap());
    let file = s.plotter_export().unwrap();
    assert!(file.text.contains(&format!("FS{force};")), "{}", file.text);
    // CutcutGo: Z 0.5 mm deeper, no Through pressure field.
    let mut s = plotter(159_1004, Some(CRICUT_MAKER_CUTCUTGO.id));
    let a = square(&mut s, 20.0, 20.0, 20.0);
    let cut = press(&mut s, "cut", &[a]);
    edit(&mut s, cut, "depth", "through");
    let r = row(&s, "Cut 1");
    assert_eq!(r["numbers"]["throughPressure"], false);
    assert!(r["numbers"]["depthStrip"].is_object());
    let file = s.plotter_export().unwrap();
    assert!(file.text.contains("G1 Z-10.5 F"), "{}", file.text);
}
