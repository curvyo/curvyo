//! Session tests of `specs/0160-embroidery` slice 6 (criteria 69, 75, 76): Contour in the Select
//! bar, the fills' numbers, picks and switches as one step each, line 3, and the underlay drawn
//! and counted from the same builder as the file.

use curvyo_document_core::{AnchorId, Direction, NewAnchor, NodeId, Point};
use curvyo_embroidery_core::StitchKind;
use serde_json::Value;

use super::super::Session;
use super::super::operations::KindView;

fn embroidery() -> Session {
    let mut s = Session::new(160_601);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind("curvyo.embroidery", None).unwrap();
    s
}

/// A closed `width` x `height` mm rectangle centred on the work-area centre, selected.
fn rect(s: &mut Session, width: f64, height: f64) -> NodeId {
    let centre = s.active_embroidery().unwrap().centre();
    let (left, top) = (centre.x - width / 2.0, centre.y - height / 2.0);
    let corners = [
        (left, top),
        (left + width, top),
        (left + width, top + height),
        (left, top + height),
    ];
    let anchors: Vec<NewAnchor> = corners
        .iter()
        .zip(1..)
        .map(|(&(px, py), n)| NewAnchor::corner(AnchorId::new(6, n), Point::new(px, py)))
        .collect();
    let id = s.document.create_path(&anchors, true);
    s.selection.set(&[id]);
    id
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.embroidery_view_json()).unwrap()
}

fn undo_name(s: &mut Session) -> String {
    s.history_target_name(Direction::Undo).unwrap_or_default()
}

#[test]
fn c69_contour_follows_tatami_and_a_press_creates_contour_1() {
    let mut s = embroidery();
    let _ = rect(&mut s, 40.0, 40.0);
    let kinds = s.operations_view().unwrap().select_bar_kinds.unwrap();
    let rows: Vec<(KindView, bool)> = kinds.iter().map(|k| (k.kind, k.second_row)).collect();
    assert_eq!(
        rows[2..4],
        [(KindView::TatamiFill, false), (KindView::Contour, false)]
    );
    let op = s.press_operation_kind("contour", false).unwrap();
    let page = s.active_embroidery().unwrap();
    assert_eq!(page.operations[0].name, "Contour 1");
    assert_eq!(page.operations[0].kind.as_deref(), Some("contour"));
    assert_eq!(page.operations[0].id, op);
    let row = &view(&s)["operations"][0];
    assert_eq!(row["line3"], "0.25 mm, 2.5 mm, Inner to outer");
    assert_eq!(row["numbers"]["clockwise"], true);
    assert_eq!(row["numbers"]["strategy"], "inner_to_outer");
}

#[test]
fn c75_every_number_pick_and_switch_is_one_step() {
    let mut s = embroidery();
    let _ = rect(&mut s, 40.0, 30.0);
    let tatami = s.press_embroidery_kind("tatami", false).unwrap();
    for (key, text) in [
        ("staggers", "2"),
        ("expand_mm", "0.5"),
        ("end_row_spacing_mm", "true"),
        ("end_row_spacing_mm", "0.6"),
        ("underlay", "true"),
        ("underlay_inset_mm", "0.5"),
    ] {
        let steps = s.undo_len();
        assert_eq!(
            s.edit_embroidery_setting(tatami, key, text),
            Ok(true),
            "{key}"
        );
        assert_eq!(s.undo_len(), steps + 1);
        assert_eq!(undo_name(&mut s), "Edit settings");
    }
    assert_eq!(
        s.edit_embroidery_setting(tatami, "staggers", "0"),
        Err("Staggers is 1 to 20.".to_owned())
    );
    let row = &view(&s)["operations"][0];
    assert_eq!(row["line3"], "0°, 0.25 mm, 3 mm, underlay");
    assert_eq!(row["numbers"]["end_row_spacing_mm"], 0.6);
    assert_eq!(
        s.edit_embroidery_setting(tatami, "end_row_spacing_mm", "false"),
        Ok(true)
    );
    assert_eq!(
        view(&s)["operations"][0]["numbers"]["end_row_spacing_mm"],
        Value::Null
    );
    let _ = rect(&mut s, 20.0, 20.0);
    let contour = s.press_embroidery_kind("contour", true).unwrap();
    for (key, text) in [
        ("strategy", "double_spiral"),
        ("join", "miter"),
        ("clockwise", "false"),
    ] {
        let steps = s.undo_len();
        assert_eq!(
            s.edit_embroidery_setting(contour, key, text),
            Ok(true),
            "{key}"
        );
        assert_eq!(s.undo_len(), steps + 1);
    }
    let rows = view(&s)["operations"].clone();
    assert_eq!(rows[1]["line3"], "0.25 mm, 2.5 mm, Double spiral");
}

#[test]
fn c76_the_underlay_is_drawn_and_counted_as_the_file_sews_it() {
    let mut s = embroidery();
    let _ = rect(&mut s, 30.0, 20.0);
    let op = s.press_embroidery_kind("tatami", false).unwrap();
    let count = |s: &mut Session| {
        let export = s.embroidery_export().unwrap();
        let read = curvyo_embroidery_core::read_dst(&export.bytes).unwrap();
        read.stitches
            .iter()
            .filter(|st| st.kind == StitchKind::Normal)
            .count()
    };
    let top = count(&mut s);
    assert_eq!(s.edit_embroidery_setting(op, "underlay", "true"), Ok(true));
    let both = count(&mut s);
    assert!(both > top + 50, "{both} vs {top}");
    let stitches = view(&s)["total"]["stitches"]
        .as_str()
        .unwrap()
        .replace(',', "");
    assert!(
        stitches.starts_with(&format!("{both} stitches")),
        "{stitches}"
    );
    // Drawn from the same builder: one quad per stitch of the one block.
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
    assert_eq!(
        job.plan.blocks.len(),
        1,
        "the underlay and the top in one block"
    );
    let block = job.plan.stitches[job.plan.blocks[0].stitches.clone()]
        .iter()
        .filter(|st| st.kind == StitchKind::Normal)
        .count();
    assert_eq!(quads, block - 1);
}

/// An open path through `points`, mm from the work-area centre.
fn line(s: &mut Session, points: &[(f64, f64)]) -> NodeId {
    let c = s.active_embroidery().unwrap().centre();
    let anchors: Vec<NewAnchor> = points
        .iter()
        .zip(1..)
        .map(|(&(x, y), k)| NewAnchor::corner(AnchorId::new(7, k), Point::new(c.x + x, c.y + y)))
        .collect();
    s.document.create_path(&anchors, false)
}

#[test]
fn c81_the_slice_7_kinds_end_row_2_and_meander_creates_meander_1() {
    let mut s = embroidery();
    let _ = rect(&mut s, 60.0, 40.0);
    let kinds = s.operations_view().unwrap().select_bar_kinds.unwrap();
    let rows: Vec<(KindView, bool)> = kinds.iter().map(|k| (k.kind, k.second_row)).collect();
    assert_eq!(
        rows[rows.len() - 7..rows.len() - 3],
        [
            (KindView::Guided, true),
            (KindView::Meander, true),
            (KindView::Circular, true),
            (KindView::Gradient, true),
        ],
        "slice 13 puts Cross stitch and Tartan after them (criterion 146), then Lettering (187)"
    );
    let op = s.press_operation_kind("meander", false).unwrap();
    let page = s.active_embroidery().unwrap();
    assert_eq!(page.operations[0].name, "Meander 1");
    let row = &view(&s)["operations"][0];
    assert_eq!(row["line3"], "hexagonal lattice, 100 %, 0°");
    // Criterion 88: Re-roll seed sets the next Seed, one step "New seed".
    let steps = s.undo_len();
    assert_eq!(s.edit_operation_field(op, "seed", "next"), Ok(true));
    assert_eq!(s.undo_len(), steps + 1);
    assert_eq!(undo_name(&mut s), "New seed");
    assert_eq!(view(&s)["operations"][0]["numbers"]["seed"], 1);
    assert_eq!(
        s.edit_operation_field(op, "pattern", "diamond-square"),
        Ok(true)
    );
    assert_eq!(undo_name(&mut s), "Edit settings");
    assert_eq!(
        view(&s)["operations"][0]["line3"],
        "diamonds and squares, 100 %, 0°"
    );
}

#[test]
fn c82_guided_areas_follow_their_guide_or_warn_and_sew_as_tatami() {
    let mut s = embroidery();
    let a = rect(&mut s, 50.0, 30.0);
    let _ = s.press_operation_kind("guided", false).unwrap();
    let checks = |s: &Session| -> Vec<String> {
        view(s)["checks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["text"].as_str().unwrap().to_owned())
            .collect()
    };
    assert!(
        checks(&s).contains(&"Guided 1: 1 item has no guide line; sewn as tatami.".to_owned()),
        "{:?}",
        checks(&s)
    );
    let guide = line(&mut s, &[(-30.0, 0.0), (30.0, 10.0)]);
    s.selection.set(&[guide]);
    let _ = s.press_operation_kind("guided", false).unwrap();
    assert!(
        checks(&s).iter().all(|c| !c.contains("guide line")),
        "{:?}",
        checks(&s)
    );
    let page = s.active_embroidery().unwrap();
    let job = s.embroidery_job(&page, super::job::PlanBuild::Cached);
    assert!(!job.plan.blocks.is_empty(), "the area sews along its guide");
    assert!(
        job.plan.blocks.iter().all(|b| b.item == 0),
        "the guide sews nothing"
    );
    let _ = a;
}

#[test]
fn c85_a_gradient_row_reads_from_and_to_in_whole_percent() {
    let mut s = embroidery();
    let _ = rect(&mut s, 50.0, 30.0);
    let op = s.press_operation_kind("gradient", false).unwrap();
    assert_eq!(
        view(&s)["operations"][0]["line3"],
        "0°, 0.25 mm, 100 % to 0 %"
    );
    assert_eq!(s.edit_operation_field(op, "to_pct", "20.5"), Ok(true));
    assert_eq!(view(&s)["operations"][0]["numbers"]["to_pct"], 20);
    assert_eq!(
        s.edit_operation_field(op, "underlay", "true"),
        Err("Gradient has no such number.".to_owned())
    );
}
