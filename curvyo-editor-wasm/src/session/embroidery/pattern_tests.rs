//! Session tests of `specs/0160-embroidery` slice 13 (criteria 146 to 153, 156): the motif of a
//! Pattern stitch and of a fill pattern, Cross stitch, the Tartan sett and their rows.

use curvyo_document_core::{AnchorId, Direction, NewAnchor, NodeId, Point, RectBounds};
use curvyo_embroidery_core::StitchKind;
use serde_json::Value;

use super::super::Session;
use super::job::PlanBuild;

fn embroidery() -> Session {
    let mut s = Session::new(160_131);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind("curvyo.embroidery", None).unwrap();
    s
}

/// An open path through `points`, mm from the work-area centre.
fn path(s: &mut Session, points: &[(f64, f64)], key: u64) -> NodeId {
    let c = s.active_embroidery().unwrap().centre();
    let anchors: Vec<NewAnchor> = points
        .iter()
        .zip(0..)
        .map(|(&(x, y), k)| NewAnchor::corner(AnchorId::new(key, k), Point::new(c.x + x, c.y + y)))
        .collect();
    s.document.create_path(&anchors, false)
}

fn rect(s: &mut Session, dx: f64, dy: f64, w: f64, h: f64) -> NodeId {
    let c = s.active_embroidery().unwrap().centre();
    s.document.create_rect(RectBounds::from_corners(
        Point::new(c.x + dx - w / 2.0, c.y + dy - h / 2.0),
        Point::new(c.x + dx + w / 2.0, c.y + dy + h / 2.0),
    ))
}

fn assign(s: &mut Session, kind: &str, items: &[NodeId]) -> NodeId {
    s.selection.set(items);
    let id = s.press_embroidery_kind(kind, false).unwrap();
    s.selection.set(&[]);
    id
}

fn row(s: &Session, index: usize) -> Value {
    let v: Value = serde_json::from_str(&s.embroidery_view_json()).unwrap();
    v["operations"][index].clone()
}

fn notice(s: &Session) -> Value {
    let v: Value = serde_json::from_str(&s.embroidery_view_json()).unwrap();
    v["notice"].clone()
}

fn undo_name(s: &mut Session) -> String {
    s.history_target_name(Direction::Undo).unwrap_or_default()
}

fn needles(s: &Session) -> usize {
    let page = s.active_embroidery().unwrap();
    let job = s.embroidery_job(&page, PlanBuild::Cached);
    job.plan
        .stitches
        .iter()
        .filter(|st| st.kind == StitchKind::Normal)
        .count()
}

#[test]
fn criterion_147_set_motif_takes_the_selected_open_path_and_its_length() {
    let mut s = embroidery();
    let line = path(&mut s, &[(-20.0, 0.0), (20.0, 0.0)], 1);
    let op = assign(&mut s, "pattern_stitch", &[line]);
    assert_eq!(row(&s, 0)["line3"], "No motif: running stitch");
    assert_eq!(row(&s, 0)["motifCause"], "Not one path selected");
    let plain = needles(&s);
    let v = path(&mut s, &[(0.0, 30.0), (2.0, 28.0), (4.0, 30.0)], 2);
    s.selection.set(&[v]);
    assert_eq!(row(&s, 0)["motifCause"], Value::Null);
    assert_eq!(s.edit_operation_field(op, "motif", "set"), Ok(true));
    assert_eq!(undo_name(&mut s), "Set motif");
    let r = row(&s, 0);
    assert!(
        r["motif"]["name"].as_str().unwrap().starts_with("Path "),
        "{r}"
    );
    assert_eq!(
        r["line3"], "4 mm, 100 %, 2.5 mm",
        "Repeat length takes the motif's length"
    );
    assert!(
        needles(&s) > plain,
        "the V's sew more needle points than the line"
    );
    // The motif is an ordinary item: its own operation never sews it, and an edit of it changes
    // the pattern.
    let before = needles(&s);
    s.selection.set(&[v]);
    assert!(s.press_embroidery_kind("pattern_stitch", false).is_some());
    assert_eq!(s.edit_operation_field(op, "motif", "set"), Ok(true));
    assert_eq!(
        needles(&s),
        before,
        "the motif left the operation in the same step"
    );
    assert_eq!(s.edit_operation_field(op, "motif", "clear"), Ok(true));
    assert_eq!(undo_name(&mut s), "Clear motif");
    assert_eq!(row(&s, 0)["line3"], "No motif: running stitch");
}

#[test]
fn criterion_147_a_closed_path_is_no_pattern_stitch_motif() {
    let mut s = embroidery();
    let line = path(&mut s, &[(-20.0, 0.0), (20.0, 0.0)], 1);
    let op = assign(&mut s, "pattern_stitch", &[line]);
    let square = rect(&mut s, 0.0, 30.0, 5.0, 5.0);
    s.selection.set(&[square]);
    assert_eq!(row(&s, 0)["motifCause"], "Not one path selected");
    assert!(s.edit_operation_field(op, "motif", "set").is_err());
}

#[test]
fn criterion_156_a_deleted_motif_reads_as_none_and_undo_brings_it_back() {
    let mut s = embroidery();
    let line = path(&mut s, &[(-20.0, 0.0), (20.0, 0.0)], 1);
    let op = assign(&mut s, "pattern_stitch", &[line]);
    let v = path(&mut s, &[(0.0, 30.0), (2.0, 28.0), (4.0, 30.0)], 2);
    s.selection.set(&[v]);
    assert_eq!(s.edit_operation_field(op, "motif", "set"), Ok(true));
    let with_motif = needles(&s);
    s.selection.set(&[v]);
    s.delete_selected();
    assert_eq!(row(&s, 0)["motif"], Value::Null);
    assert_eq!(row(&s, 0)["line3"], "No motif: running stitch");
    assert_eq!(
        notice(&s),
        "Some stored values could not be read and show their defaults."
    );
    s.undo();
    assert_eq!(
        needles(&s),
        with_motif,
        "the motif is back with no extra state"
    );
    assert_eq!(notice(&s), Value::Null);
}

#[test]
fn criterion_149_a_fill_pattern_adds_needle_points_and_its_values_edit() {
    let mut s = embroidery();
    let area = rect(&mut s, 0.0, 0.0, 40.0, 40.0);
    let op = assign(&mut s, "tatami", &[area]);
    let plain = needles(&s);
    let ring = path(
        &mut s,
        &[
            (30.0, 30.0),
            (40.0, 30.0),
            (40.0, 40.0),
            (30.0, 40.0),
            (30.0, 30.0),
        ],
        3,
    );
    s.selection.set(&[ring]);
    assert_eq!(
        s.edit_operation_field(op, "fill_pattern.motif", "set"),
        Ok(true)
    );
    assert!(row(&s, 0)["line3"].as_str().unwrap().ends_with(", pattern"));
    assert!(needles(&s) > plain);
    assert_eq!(
        s.edit_operation_field(op, "fill_pattern.spacing_x_mm", "1"),
        Err("Spacing X is 2 to 200 mm.".to_owned())
    );
    assert_eq!(
        s.edit_operation_field(op, "fill_pattern.mode", "shift"),
        Ok(true)
    );
    assert_eq!(undo_name(&mut s), "Edit settings");
    assert_eq!(row(&s, 0)["fillPattern"]["mode"], "shift");
}

#[test]
fn criterion_150_a_cross_stitch_row_reads_its_numbers() {
    let mut s = embroidery();
    let area = rect(&mut s, 0.0, 0.0, 30.0, 30.0);
    let op = assign(&mut s, "cross_stitch", &[area]);
    assert_eq!(row(&s, 0)["line3"], "3 mm, Full X, 50 %");
    assert_eq!(
        s.edit_operation_field(op, "angle_deg", "90"),
        Err("Angle is 0 to 89°.".to_owned())
    );
    assert_eq!(s.edit_operation_field(op, "method", "upright"), Ok(true));
    assert_eq!(row(&s, 0)["line3"], "3 mm, Upright, 50 %");
    assert!(needles(&s) > 0);
}

#[test]
fn criterion_151_a_tartan_sews_its_sett_and_edits_it_as_edit_sett() {
    let mut s = embroidery();
    let area = rect(&mut s, 0.0, 0.0, 60.0, 60.0);
    let op = assign(&mut s, "tartan", &[area]);
    let r = row(&s, 0);
    assert_eq!(r["line3"], "2 colours, 0°, 0.6 mm");
    assert_eq!(r["sett"].as_array().unwrap().len(), 2);
    assert_eq!(r["swatch"], serde_json::json!(["#C62828", "#1A1A1A"]));
    let colours = |s: &Session| {
        let page = s.active_embroidery().unwrap();
        let job = s.embroidery_job(&page, PlanBuild::Cached);
        job.plan
            .stitches
            .iter()
            .filter(|st| st.kind == StitchKind::ColourChange)
            .count()
    };
    assert_eq!(colours(&s), 1, "two colour blocks");
    // Criteria 151 and 153: the Operations view draws each stripe in its own thread.
    let drawn = s
        .family_looked_artwork(&s.render_objects(), s.view())
        .unwrap()
        .1;
    for (r, g, b) in [(0xC6, 0x28, 0x28), (0x1A, 0x1A, 0x1A)] {
        assert!(
            drawn
                .triangles
                .iter()
                .any(|v| (v.color.r, v.color.g, v.color.b) == (r, g, b)),
            "the sett colour #{r:02X}{g:02X}{b:02X} is drawn"
        );
    }
    assert_eq!(s.edit_operation_field(op, "sett.add", ""), Ok(true));
    assert_eq!(undo_name(&mut s), "Edit sett");
    assert_eq!(
        s.edit_operation_field(op, "sett.colour.2", "#F2C400"),
        Ok(true)
    );
    assert_eq!(row(&s, 0)["line3"], "3 colours, 0°, 0.6 mm");
    assert_eq!(colours(&s), 2, "three colour blocks");
    assert_eq!(
        s.edit_operation_field(op, "sett.width.0", "0.2"),
        Err("Width is 0.5 to 100 mm.".to_owned())
    );
}
