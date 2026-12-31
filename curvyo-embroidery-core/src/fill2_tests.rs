//! Tests of the fills of slice 7 (`specs/0160-embroidery` criteria 82, 84 to 86), in mm before
//! rounding.

use curvyo_document_core::{Point, Vec2};

use super::item_runs;
use crate::Mm;
use crate::guide_lines::assign_guides;
use crate::operation::OpKind;
use crate::operation_settings::{EmbroiderySettings, edit_setting};
use crate::plan::{ItemOutline, PlanItem};

fn outline(points: &[(f64, f64)], closed: bool) -> ItemOutline {
    ItemOutline {
        anchors: points
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed,
    }
}

fn item(outlines: Vec<ItemOutline>, stacking: u32) -> PlanItem {
    PlanItem {
        outlines,
        stroke_width: Mm::new(0.3).unwrap(),
        width_points: Vec::new(),
        stacking,
        guide: None,
        centre: None,
        sewing: crate::ItemSewing::default(),
        lettering: None,
    }
}

fn rect() -> PlanItem {
    item(
        vec![outline(
            &[(10.0, 20.0), (60.0, 20.0), (60.0, 50.0), (10.0, 50.0)],
            true,
        )],
        0,
    )
}

fn settings(kind: OpKind, edits: &[(&str, &str)]) -> EmbroiderySettings {
    edits
        .iter()
        .fold(EmbroiderySettings::default(), |s, (k, v)| {
            edit_setting(kind, s, k, v).unwrap()
        })
}

/// A 60 mm arc of radius 40 through the rectangle, sampled every degree or so.
fn arc() -> ItemOutline {
    let (r, sweep) = (40.0, 60.0 / 40.0);
    let points: Vec<(f64, f64)> = (0..=60)
        .map(|k| {
            let a = -std::f64::consts::FRAC_PI_2 - sweep / 2.0 + sweep * f64::from(k) / 60.0;
            (35.0 + r * libm::cos(a), 75.0 + r * libm::sin(a))
        })
        .collect();
    outline(&points, false)
}

#[test]
fn an_area_takes_the_guide_of_its_group_else_the_nearest() {
    let near = item(vec![outline(&[(0.0, 0.0), (10.0, 0.0)], false)], 1);
    let far = item(vec![outline(&[(500.0, 0.0), (510.0, 0.0)], false)], 2);
    let mut items = vec![rect(), near.clone(), far.clone()];
    // No groups: the nearest guide.
    let checks = assign_guides(&mut items, &[vec![], vec![], vec![]]);
    assert_eq!(checks, crate::GuideChecks::default());
    assert_eq!(items[0].guide, Some(near.outlines[0].clone()));
    // The area and the far guide in group 0: the group's guide wins; two in it: the first drawn.
    let other = item(vec![outline(&[(600.0, 0.0), (610.0, 0.0)], false)], 3);
    let mut items = vec![rect(), near.clone(), far.clone(), other];
    let checks = assign_guides(&mut items, &[vec![0], vec![], vec![0], vec![0]]);
    assert_eq!(items[0].guide, Some(far.outlines[0].clone()));
    assert_eq!(checks.several, [0]);
    // No guide at all: sewn as a tatami at angle 0, counted.
    let mut items = vec![rect()];
    let checks = assign_guides(&mut items, &[vec![]]);
    assert_eq!(checks.none, [0]);
    let s = EmbroiderySettings::default();
    let runs = item_runs(OpKind::Guided, s, &items[0]).runs;
    let tatami = item_runs(OpKind::Tatami, s, &rect()).runs;
    assert_eq!(runs, tatami);
    // A guide line sews nothing and is no missing area.
    let guide_runs = item_runs(OpKind::Guided, s, &near);
    assert!(guide_runs.runs.is_empty() && guide_runs.left_out.is_none());
}

#[test]
fn parallel_offset_rows_of_an_arc_are_concentric() {
    let mut area = rect();
    area.guide = Some(arc());
    let s = settings(OpKind::Guided, &[("strategy", "parallel_offset")]);
    let runs = item_runs(OpKind::Guided, s, &area).runs;
    let centre = kurbo::Point::new(35.0, 75.0);
    let mut checked = 0;
    for p in runs.iter().flatten() {
        assert!(
            p.x >= 9.9 && p.x <= 60.1 && p.y >= 19.9 && p.y <= 50.1,
            "{p:?}"
        );
        let r = p.distance(centre);
        // Within the arc's sweep the rows are circles 0.25 mm apart about its centre.
        let a = libm::atan2(p.y - centre.y, p.x - centre.x) + std::f64::consts::FRAC_PI_2;
        if a.abs() < 0.7 {
            let k = (r - 40.0) / 0.25;
            assert!((k - k.round()).abs() * 0.25 < 0.05, "{p:?} at {r}");
            checked += 1;
        }
    }
    assert!(checked > 100);
}

#[test]
fn a_circular_fill_is_centred_on_the_centroid_or_the_own_centre() {
    let s = settings(OpKind::Circular, &[("row_spacing_mm", "1")]);
    let mut area = rect();
    let at = |area: &PlanItem| {
        let points: Vec<kurbo::Point> = item_runs(OpKind::Circular, s, area).runs.concat();
        // The point nearest the centre of the circles.
        points
            .iter()
            .copied()
            .min_by(|a, b| {
                a.distance(kurbo::Point::new(35.0, 35.0))
                    .total_cmp(&b.distance(kurbo::Point::new(35.0, 35.0)))
            })
            .unwrap()
    };
    let centroid = at(&area);
    assert!(
        centroid.distance(kurbo::Point::new(35.0, 35.0)) < 1.0,
        "{centroid:?}"
    );
    area.centre = Some(Point::new(45.0, 35.0));
    let points: Vec<kurbo::Point> = item_runs(OpKind::Circular, s, &area).runs.concat();
    let nearest = points
        .iter()
        .map(|p| p.distance(kurbo::Point::new(45.0, 35.0)))
        .fold(f64::MAX, f64::min);
    assert!(nearest < 1.0, "{nearest}");
    for p in &points {
        assert!(
            p.x >= 9.9 && p.x <= 60.1 && p.y >= 19.9 && p.y <= 50.1,
            "{p:?}"
        );
    }
}

/// The distinct row heights of `runs`, top first.
fn row_ys(runs: &[Vec<kurbo::Point>]) -> Vec<f64> {
    let mut ys: Vec<f64> = runs.iter().flatten().map(|p| p.y).collect();
    ys.sort_by(f64::total_cmp);
    ys.dedup_by(|a, b| (*a - *b).abs() < 0.05);
    ys
}

#[test]
fn two_complementary_gradients_sew_every_row_once() {
    let one = settings(OpKind::Gradient, &[]);
    let other = settings(OpKind::Gradient, &[("from_pct", "0"), ("to_pct", "100")]);
    let a = row_ys(&item_runs(OpKind::Gradient, one, &rect()).runs);
    let b = row_ys(&item_runs(OpKind::Gradient, other, &rect()).runs);
    assert!((59..=61).contains(&a.len()), "{}", a.len());
    let mut all = a.clone();
    all.extend(&b);
    all.sort_by(f64::total_cmp);
    assert_eq!(all.len(), 120);
    for w in all.windows(2) {
        assert!(
            (w[1] - w[0] - 0.25).abs() < 0.05,
            "a row twice or none: {w:?}"
        );
    }
    // One block per section; the gaps of skipped rows do not split it.
    assert!(item_runs(OpKind::Gradient, one, &rect()).runs.len() <= 2);
    // A whole percent: 33.5 rounds to 34, half to even.
    let s = edit_setting(OpKind::Gradient, one, "from_pct", "33.5").unwrap();
    assert_eq!(s.from_to().0, 34);
    let s = edit_setting(OpKind::Gradient, one, "from_pct", "32.5").unwrap();
    assert_eq!(s.from_to().0, 32);
}

#[test]
fn guided_meander_and_circular_take_an_underlay_and_a_gradient_none() {
    for kind in [OpKind::Guided, OpKind::Meander, OpKind::Circular] {
        let plain = item_runs(kind, EmbroiderySettings::default(), &rect()).runs;
        let under = item_runs(kind, settings(kind, &[("underlay", "true")]), &rect()).runs;
        let count = |r: &[Vec<kurbo::Point>]| r.iter().map(Vec::len).sum::<usize>();
        assert!(count(&under) > count(&plain) + 50, "{kind:?}");
    }
    assert!(
        edit_setting(
            OpKind::Gradient,
            EmbroiderySettings::default(),
            "underlay",
            "true"
        )
        .is_err()
    );
}

#[test]
fn a_circular_centre_and_area_bounds_are_read_before_the_stitches() {
    let s = settings(OpKind::Circular, &[]);
    let mut area = rect();
    let (lo, hi) = crate::area_bounds(&area).unwrap();
    assert_eq!((lo.x, lo.y, hi.x, hi.y), (10.0, 20.0, 60.0, 50.0));
    let c = crate::circular_centre(s, &area).unwrap();
    assert!(
        (c.x - 35.0).abs() < 1e-6 && (c.y - 35.0).abs() < 1e-6,
        "{c:?}"
    );
    area.centre = Some(Point::new(45.0, 30.0));
    assert_eq!(
        crate::circular_centre(s, &area),
        Some(Point::new(45.0, 30.0))
    );
    let line = item(vec![outline(&[(0.0, 0.0), (10.0, 0.0)], false)], 0);
    assert_eq!(crate::area_bounds(&line), None);
    assert_eq!(crate::circular_centre(s, &line), None);
}

/// Criterion 89: a Guided operation's guide line sews nothing and comes from the builder as the
/// line its areas follow, in the stitch frame; another kind gives none.
#[test]
fn a_guide_line_comes_with_its_stitches_and_sews_nothing() {
    let guide = item(vec![arc()], 0);
    let centre = Point::new(0.0, 0.0);
    let max = crate::TenthMm::new(121);
    let none = crate::PatternInput::default();
    let s = crate::item_stitches(
        (OpKind::Guided, settings(OpKind::Guided, &[]), &none),
        crate::SewingOrder::default(),
        &guide,
        centre,
        max,
    );
    assert_eq!(s.runs, Vec::<Vec<crate::StitchPoint>>::new());
    assert_eq!(s.guide_line.len(), 1);
    let start = guide.outlines[0].anchors[0].0;
    let first = s.guide_line[0][0];
    assert_eq!(
        (first.x, first.y),
        (
            crate::TenthMm::of_mm(start.x),
            crate::TenthMm::of_mm(-start.y)
        )
    );
    assert!(s.guide_line[0].len() > 10);
    let running = crate::item_stitches(
        (OpKind::Running, settings(OpKind::Running, &[]), &none),
        crate::SewingOrder::default(),
        &guide,
        centre,
        max,
    );
    assert!(running.guide_line.is_empty() && !running.runs.is_empty());
}
