//! Session tests of `specs/0160-embroidery` slice 5 (criteria 55 to 57, 61, 63, 64; `adrs.md`
//! EM26): the Satin column in the Select bar's rows, its rails from Combine, its numbers and
//! switches, the no-rails check and its stitches under the Operations view.

use curvyo_document_core::{AnchorId, Direction, NewAnchor, NodeId, Point};
use serde_json::Value;

use super::super::Session;
use super::super::operations::KindView;

fn embroidery() -> Session {
    let mut s = Session::new(160_501);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind("curvyo.embroidery", None).unwrap();
    s
}

/// A path through `points`, mm from the work-area centre.
fn path(s: &mut Session, points: &[(f64, f64)]) -> NodeId {
    let c = s.active_embroidery().unwrap().centre();
    let anchors: Vec<NewAnchor> = points
        .iter()
        .zip(1..)
        .map(|(&(x, y), k)| NewAnchor::corner(AnchorId::new(5, k), Point::new(c.x + x, c.y + y)))
        .collect();
    s.document.create_path(&anchors, false)
}

/// Criterion 58 (a): two straight 40 mm lines 3 mm apart, combined into one path (UX 20.3).
fn rails(s: &mut Session) -> NodeId {
    let a = path(s, &[(-20.0, -1.5), (20.0, -1.5)]);
    let b = path(s, &[(-20.0, 1.5), (20.0, 1.5)]);
    s.selection.set(&[a, b]);
    let _ = s.apply_combine();
    let ids = s.selection.ids().to_vec();
    assert_eq!(ids.len(), 1, "Combine selects the compound path");
    ids[0]
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.embroidery_view_json()).unwrap()
}

fn undo_name(s: &mut Session) -> String {
    s.history_target_name(Direction::Undo).unwrap_or_default()
}

#[test]
fn c55_satin_column_follows_satin_in_row_one_and_a_press_creates_satin_column_1() {
    let mut s = embroidery();
    let column = rails(&mut s);
    let kinds = s.operations_view().unwrap().select_bar_kinds.unwrap();
    let rows: Vec<(KindView, bool)> = kinds.iter().map(|k| (k.kind, k.second_row)).collect();
    assert_eq!(
        rows,
        [
            (KindView::RunningStitch, false),
            (KindView::BeanStitch, false),
            (KindView::TatamiFill, false),
            (KindView::Contour, false),
            (KindView::Satin, false),
            (KindView::SatinColumn, false),
            (KindView::ManualStitch, true),
            (KindView::ZigzagStitch, true),
            (KindView::EStitch, true),
            (KindView::Ripple, true),
            (KindView::PatternStitch, true),
            (KindView::Guided, true),
            (KindView::Meander, true),
            (KindView::Circular, true),
            (KindView::Gradient, true),
            (KindView::CrossStitch, true),
            (KindView::Tartan, true),
            (KindView::Lettering, true),
        ]
    );
    let op = s.press_operation_kind("satin_column", false).unwrap();
    let page = s.active_embroidery().unwrap();
    assert_eq!(page.operations[0].name, "Satin column 1");
    assert_eq!(page.operations[0].kind.as_deref(), Some("satin_column"));
    assert_eq!(page.operations[0].id, op);
    let row = &view(&s)["operations"][0];
    assert_eq!(row["line3"], "0.4 mm, 0 mm");
    assert_eq!(row["line2"], "Satin column · 1 item");
    // 202 top points between the ties (criterion 58 a) and 4 + 4 tie points.
    let page = s.active_embroidery().unwrap();
    let job = s.embroidery_job(&page, super::job::PlanBuild::Cached);
    let normal = job.plan.stitches[job.plan.blocks[0].stitches.clone()]
        .iter()
        .filter(|st| st.kind == curvyo_embroidery_core::StitchKind::Normal)
        .count();
    assert_eq!(normal, 202 + 8);
    let _ = column;
}

#[test]
fn c57_c61_c63_numbers_and_underlay_switches_are_each_one_step() {
    let mut s = embroidery();
    let _ = rails(&mut s);
    let op = s.press_embroidery_kind("satin_column", false).unwrap();
    assert_eq!(
        s.edit_embroidery_setting(op, "pull_comp_mm", "3"),
        Err("Pull compensation is -0.50 to 2.00 mm.".to_owned())
    );
    for (key, text) in [
        ("pull_comp_mm", "0.2"),
        ("centre_walk", "true"),
        ("contour", "true"),
        ("zigzag_underlay", "true"),
    ] {
        let steps = s.undo_len();
        assert_eq!(s.edit_embroidery_setting(op, key, text), Ok(true), "{key}");
        assert_eq!(s.undo_len(), steps + 1);
        assert_eq!(undo_name(&mut s), "Edit settings");
    }
    let row = &view(&s)["operations"][0];
    assert_eq!(row["line3"], "0.4 mm, 0.2 mm, Walk + Contour + Zigzag");
    let numbers = &row["numbers"];
    assert_eq!(numbers["centre_walk"], true);
    assert_eq!(
        numbers["zigzag_underlay_inset_mm"], 0.2,
        "half the contour inset"
    );
    assert_eq!(numbers["centre_walk_repeats"], 2);
    // The summary counts the underlay stitches and equals the file (criterion 64).
    let export = s.embroidery_export().unwrap();
    let read = curvyo_embroidery_core::read_dst(&export.bytes).unwrap();
    let normal = read
        .stitches
        .iter()
        .filter(|st| st.kind == curvyo_embroidery_core::StitchKind::Normal)
        .count();
    let stitches = view(&s)["total"]["stitches"].as_str().unwrap().to_owned();
    assert!(
        stitches.starts_with(&format!("{normal} stitches")),
        "{stitches} vs {normal}"
    );
    assert!(normal > 202 + 8 + 40, "the underlays sew too");
    // The Operations view draws every stitch of the one block, underlays first (criterion 64).
    assert!(s.set_embroidery_thread(op, "#1F4E9C"));
    s.selection.set(&[]);
    let list = s
        .family_looked_artwork(&s.render_objects(), s.view())
        .unwrap()
        .1;
    let quads = list
        .triangles
        .iter()
        .filter(|v| (v.color.r, v.color.g, v.color.b) == (0x1F, 0x4E, 0x9C))
        .count()
        / 6;
    let page = s.active_embroidery().unwrap();
    let job = s.embroidery_job(&page, super::job::PlanBuild::Cached);
    assert_eq!(job.plan.blocks.len(), 1);
    let block = job.plan.stitches[job.plan.blocks[0].stitches.clone()]
        .iter()
        .filter(|st| st.kind == curvyo_embroidery_core::StitchKind::Normal)
        .count();
    assert_eq!(quads, block - 1);
}

#[test]
fn c56_an_item_without_two_rails_warns_selects_it_and_draws_muted() {
    let mut s = embroidery();
    let a = path(&mut s, &[(-20.0, -1.5), (20.0, -1.5)]);
    let b = path(&mut s, &[(-20.0, 1.5), (20.0, 1.5)]);
    let c = path(&mut s, &[(-20.0, 8.0), (20.0, 8.0)]);
    s.selection.set(&[a, b, c]);
    let _ = s.apply_combine();
    let item = s.selection.ids()[0];
    let _ = s.press_embroidery_kind("satin_column", false).unwrap();
    let check = view(&s)["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["severity"] == "warn")
        .cloned()
        .unwrap();
    assert_eq!(
        check["text"],
        "Satin column 1: 1 item has no two rails; it is left out."
    );
    assert!(check["text"].as_str().unwrap().len() <= 70);
    assert_eq!(check["items"], serde_json::json!([item]));
    s.selection.set(&[]);
    let (artwork, _) = s
        .family_looked_artwork(&s.render_objects(), s.view())
        .unwrap();
    assert!(
        artwork.iter().any(|o| o.id() == item),
        "the item keeps its own (muted) drawing"
    );
}

#[test]
fn em26_a_width_point_edit_regenerates_the_item() {
    let mut s = embroidery();
    let line = path(&mut s, &[(-20.0, 0.0), (20.0, 0.0)]);
    s.selection.set(&[line]);
    let _ = s.press_embroidery_kind("satin_column", false).unwrap();
    s.selection.set(&[]);
    let _ = s.family_looked_artwork(&s.render_objects(), s.view());
    let _ = s.stitch_regenerations_for_tests();
    let page = s.active_embroidery().unwrap();
    let before = s.embroidery_job(&page, super::job::PlanBuild::Cached).plan;
    s.document
        .set_width_point(line, AnchorId::new(9, 1), 1.0, 3.0)
        .unwrap();
    let _ = s.family_looked_artwork(&s.render_objects(), s.view());
    assert_eq!(s.stitch_regenerations_for_tests(), 1);
    let page = s.active_embroidery().unwrap();
    let after = s.embroidery_job(&page, super::job::PlanBuild::Cached).plan;
    assert_ne!(
        before.stitches, after.stitches,
        "the column widens toward its end"
    );
}

#[test]
fn c64_a_width_profile_column_draws_its_committed_stitches_in_the_frame() {
    let mut s = embroidery();
    let line = path(&mut s, &[(-20.0, 0.0), (20.0, 0.0)]);
    s.document
        .set_width_point(line, AnchorId::new(9, 1), 1.0, 3.0)
        .unwrap();
    s.selection.set(&[line]);
    let op = s.press_embroidery_kind("satin_column", false).unwrap();
    assert!(s.set_embroidery_thread(op, "#1F4E9C"));
    s.selection.set(&[]);
    let _ = s.stitch_regenerations_for_tests();
    // The frame draws the variable stroke as its filled outline; the column is still sewn from
    // the centre line and its profile, built once.
    let list = s.frame_draw_list();
    assert_eq!(s.stitch_regenerations_for_tests(), 1);
    let thread = list
        .triangles
        .iter()
        .filter(|v| (v.color.r, v.color.g, v.color.b) == (0x1F, 0x4E, 0x9C))
        .count();
    assert!(thread > 6 * 200, "{thread} thread vertices");
}
