//! Tests of the fills' runs (`specs/0160-embroidery` criteria 70, 72, 73), in mm before rounding.

use curvyo_document_core::{Point, Vec2};

use super::item_runs;
use crate::Mm;
use crate::operation::OpKind;
use crate::operation_settings::{EmbroiderySettings, edit_setting};
use crate::plan::{ItemOutline, PlanItem};

fn rect(x: f64, y: f64, w: f64, h: f64) -> PlanItem {
    let anchors = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
        .iter()
        .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
        .collect();
    PlanItem {
        outlines: vec![ItemOutline {
            anchors,
            closed: true,
        }],
        stroke_width: Mm::new(0.3).unwrap(),
        width_points: Vec::new(),
        stacking: 0,
        guide: None,
        centre: None,
        sewing: crate::ItemSewing::default(),
        lettering: None,
    }
}

fn settings(kind: OpKind, edits: &[(&str, &str)]) -> EmbroiderySettings {
    edits
        .iter()
        .fold(EmbroiderySettings::default(), |s, (k, v)| {
            edit_setting(kind, s, k, v).unwrap()
        })
}

/// How far `p` lies outside the rectangle 10, 20, 60, 50 (negative inside: the distance to its
/// edge).
fn outside(p: kurbo::Point) -> f64 {
    let dx = (10.0 - p.x).max(p.x - 60.0);
    let dy = (20.0 - p.y).max(p.y - 50.0);
    if dx > 0.0 || dy > 0.0 {
        kurbo::Point::new(dx.max(0.0), dy.max(0.0)).distance(kurbo::Point::ZERO)
    } else {
        dx.max(dy)
    }
}

#[test]
fn the_underlay_sews_vertical_rows_first_in_the_same_run() {
    let item = rect(10.0, 20.0, 50.0, 30.0);
    let top = item_runs(OpKind::Tatami, settings(OpKind::Tatami, &[]), &item).runs;
    let runs = item_runs(
        OpKind::Tatami,
        settings(OpKind::Tatami, &[("underlay", "true")]),
        &item,
    )
    .runs;
    assert_eq!(runs.len(), 1, "one block without a trim");
    assert!(
        runs[0].ends_with(&top[0]),
        "every underlay stitch before the first top stitch"
    );
    let under = &runs[0][..runs[0].len() - top[0].len()];
    // The underlay's rows are vertical: both ends of a row share an x.
    let mut xs: Vec<f64> = Vec::new();
    for (i, p) in under.iter().enumerate() {
        if under
            .iter()
            .skip(i + 1)
            .any(|q| (q.x - p.x).abs() < 1e-9 && (q.y - p.y).abs() > 1.0)
        {
            xs.push(p.x);
        }
    }
    xs.sort_by(f64::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    assert!(xs.len() > 60, "{}", xs.len());
    for w in xs.windows(2) {
        assert!((w[1] - w[0] - 0.75).abs() < 0.05, "{w:?}");
    }
}

#[test]
fn an_underlay_inset_keeps_the_underlay_off_the_outline() {
    let item = rect(10.0, 20.0, 50.0, 30.0);
    let top = item_runs(OpKind::Tatami, settings(OpKind::Tatami, &[]), &item).runs;
    let s = settings(
        OpKind::Tatami,
        &[("underlay", "true"), ("underlay_inset_mm", "1")],
    );
    let run = &item_runs(OpKind::Tatami, s, &item).runs[0];
    let under = &run[..run.len() - top[0].len()];
    // The join to the top's first stitch runs to the outline; the underlay's rows do not.
    let rows: Vec<_> = under
        .iter()
        .filter(|p| {
            under
                .iter()
                .any(|q| (q.x - p.x).abs() < 1e-9 && (q.y - p.y).abs() > 1.0)
        })
        .collect();
    assert_ne!(rows.len(), 0);
    for p in rows {
        assert!(outside(*p) <= -0.9, "{p:?}");
    }
}

#[test]
fn expand_grows_the_area_by_its_distance() {
    let item = rect(10.0, 20.0, 50.0, 30.0);
    let s = settings(OpKind::Tatami, &[("expand_mm", "1")]);
    let points: Vec<_> = item_runs(OpKind::Tatami, s, &item).runs.concat();
    let far = points.iter().map(|p| outside(*p)).fold(f64::MIN, f64::max);
    assert!((0.9..=1.1).contains(&far), "{far}");
}

#[test]
fn a_contour_is_one_run() {
    let item = rect(10.0, 20.0, 40.0, 40.0);
    let s = settings(OpKind::Contour, &[("row_spacing_mm", "1")]);
    let runs = item_runs(OpKind::Contour, s, &item);
    assert_eq!(runs.runs.len(), 1);
    assert!(runs.tied);
}
