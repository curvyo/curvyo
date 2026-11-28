//! Tests of the Pencil's edit of the target (`specs/0158-pen-display` slice 3 criteria 14 to 20).

use curvyo_document_core::{AnchorId, Document, NodeId, Point};
use curvyo_geometry_core::{StrokeSample, fit_stroke};

use super::*;

fn reach() -> EditReach {
    EditReach {
        end: Length::from_mm(4.2),
        line: Length::from_mm(2.1),
    }
}

fn path_of(doc: &Document, points: &[(f64, f64)], closed: bool) -> (NodeId, PathSnapshot) {
    let anchors: Vec<NewAnchor> = points
        .iter()
        .enumerate()
        .map(|(i, &(x, y))| NewAnchor::corner(AnchorId::new(7, i as u64), Point::new(x, y)))
        .collect();
    let id = doc.create_path(&anchors, closed);
    (id, doc.path(id).unwrap())
}

fn fitted(points: &[(f64, f64)]) -> FittedStroke {
    let samples: Vec<StrokeSample> = points
        .windows(2)
        .flat_map(|w| {
            (0..20).map(move |k| {
                let t = f64::from(k) / 20.0;
                Point::new(
                    w[0].0 + (w[1].0 - w[0].0) * t,
                    w[0].1 + (w[1].1 - w[0].1) * t,
                )
            })
        })
        .chain(std::iter::once(Point::new(
            points[points.len() - 1].0,
            points[points.len() - 1].1,
        )))
        .map(|point| StrokeSample {
            point,
            width: Length::from_mm(1.0),
        })
        .collect();
    fit_stroke(&samples, Length::from_mm(0.1), None).unwrap()
}

#[test]
fn criterion_14_a_start_near_an_end_continues_and_near_the_line_is_on_it() {
    let doc = Document::new(1);
    let (_, p) = path_of(&doc, &[(0.0, 0.0), (10.0, 0.0), (20.0, 0.0)], false);
    let end = |s: StrokeStart| match s {
        StrokeStart::Continue { end, .. } => Some(end),
        _ => None,
    };
    assert_eq!(
        end(classify_start(&p, Point::new(21.0, 1.0), reach())),
        Some(PathEnd::Last)
    );
    assert_eq!(
        end(classify_start(&p, Point::new(-1.0, 0.0), reach())),
        Some(PathEnd::First)
    );
    assert!(matches!(
        classify_start(&p, Point::new(10.0, 1.0), reach()),
        StrokeStart::OnLine(LinePoint { segment: 0 | 1, .. })
    ));
    assert_eq!(
        classify_start(&p, Point::new(10.0, 9.0), reach()),
        StrokeStart::New
    );
    // Both ends in reach: the nearer; a tie goes to the last node.
    let (_, short) = path_of(&doc, &[(0.0, 0.0), (2.0, 0.0)], false);
    assert_eq!(
        end(classify_start(&short, Point::new(1.0, 0.0), reach())),
        Some(PathEnd::Last)
    );
    assert_eq!(
        end(classify_start(&short, Point::new(0.5, 0.0), reach())),
        Some(PathEnd::First)
    );
}

#[test]
fn criterion_14_continue_appends_or_prepends_and_keeps_the_path() {
    let doc = Document::new(1);
    let (_, p) = path_of(&doc, &[(0.0, 0.0), (10.0, 0.0), (20.0, 0.0)], false);
    let mut minter = AnchorIdMinter::new(3);
    let forward = fitted(&[(20.0, 0.0), (60.0, 0.0)]);
    let plan = plan_continue(
        &p,
        PathEnd::Last,
        &forward,
        (true, false),
        (false, false),
        &mut minter,
    )
    .unwrap();
    assert!(!plan.close);
    assert_eq!(plan.growth.at, p.anchors[2].id);
    assert_eq!(
        plan.growth.added.last().unwrap().point,
        Point::new(60.0, 0.0)
    );
    assert!(
        plan.growth.profile.is_none(),
        "uniform path, stroke without pressure"
    );
    doc.extend_path(&plan.growth).unwrap();
    let grown = doc.path(p.id).unwrap();
    assert_eq!(
        grown.anchors[..3]
            .iter()
            .map(|a| a.point)
            .collect::<Vec<_>>(),
        p.anchors.iter().map(|a| a.point).collect::<Vec<_>>()
    );
    let back = fitted(&[(0.0, 0.0), (-40.0, 0.0)]);
    let p = doc.path(p.id).unwrap();
    let plan = plan_continue(
        &p,
        PathEnd::First,
        &back,
        (true, false),
        (false, false),
        &mut minter,
    )
    .unwrap();
    assert_eq!(
        plan.growth.added[0].point,
        Point::new(-40.0, 0.0),
        "reversed drawing order"
    );
    doc.extend_path(&plan.growth).unwrap();
    assert_eq!(
        doc.path(p.id).unwrap().anchors[0].point,
        Point::new(-40.0, 0.0)
    );
}

#[test]
fn criterion_17_a_close_merges_the_end_onto_the_other_end() {
    let doc = Document::new(1);
    let (_, p) = path_of(&doc, &[(0.0, 0.0), (20.0, 0.0), (20.0, 20.0)], false);
    assert!(closes(
        &p,
        PathEnd::Last,
        Point::new(0.5, 0.5),
        30.0,
        reach()
    ));
    assert!(!closes(
        &p,
        PathEnd::Last,
        Point::new(0.5, 0.5),
        3.0,
        reach()
    ));
    let mut minter = AnchorIdMinter::new(3);
    let stroke = fitted(&[(20.0, 20.0), (0.0, 20.0), (0.0, 0.0)]);
    let plan = plan_continue(
        &p,
        PathEnd::Last,
        &stroke,
        (false, true),
        (false, false),
        &mut minter,
    )
    .unwrap();
    assert!(plan.close);
    doc.close_paths(&[plan.growth]).unwrap();
    let closed = doc.path(p.id).unwrap();
    assert!(closed.closed);
    assert_eq!(
        closed.anchors[0], p.anchors[0],
        "F keeps its kind and handles"
    );
    assert!(
        closed
            .anchors
            .iter()
            .all(|a| a.point != Point::new(0.0, 0.0) || a.id == p.anchors[0].id)
    );
}

#[test]
fn criterion_19_a_redraw_replaces_the_part_between_the_cuts_from_either_side() {
    let doc = Document::new(1);
    let (_, p) = path_of(&doc, &[(0.0, 0.0), (100.0, 0.0)], false);
    let mut minter = AnchorIdMinter::new(3);
    let line = |x: f64, y: f64| near_line(&p, Point::new(x, y), reach().line).unwrap();
    for (from, to, points) in [
        (
            (30.0, 0.5),
            (70.0, 0.5),
            vec![(30.0, 0.5), (50.0, 10.0), (70.0, 0.5)],
        ),
        (
            (70.0, 0.5),
            (30.0, 0.5),
            vec![(70.0, 0.5), (50.0, 10.0), (30.0, 0.5)],
        ),
    ] {
        let stroke = fitted(&points);
        let plan = plan_redraw(
            &p,
            (line(from.0, from.1), line(to.0, to.1)),
            &stroke,
            (false, false),
            &mut minter,
        )
        .unwrap();
        let added = &plan.edit.added;
        assert!((added[0].point.x - 30.0).abs() < 1e-6 && added[0].point.y.abs() < 1e-9);
        let last = added[added.len() - 1].point;
        assert!((last.x - 70.0).abs() < 1e-6 && last.y.abs() < 1e-9);
        assert_eq!(added[0].kind, AnchorKind::Corner);
        assert!(added.iter().any(|a| a.point.y > 5.0), "the bump");
        assert_eq!(
            (plan.edit.after, plan.edit.before),
            (p.anchors[0].id, p.anchors[1].id)
        );
    }
}

#[test]
fn criterion_19_on_a_closed_path_the_shorter_arc_is_replaced() {
    let doc = Document::new(1);
    // A square stands in for the circle: 40 mm sides, the stroke from the middle of the bottom
    // side to the middle of the right side through the inside.
    let (_, p) = path_of(
        &doc,
        &[(0.0, 0.0), (40.0, 0.0), (40.0, 40.0), (0.0, 40.0)],
        true,
    );
    let start = near_line(&p, Point::new(20.0, 0.5), reach().line).unwrap();
    let end = near_line(&p, Point::new(39.5, 20.0), reach().line).unwrap();
    let (a, b, reversed) = replaced_stretch(&p, start, end);
    assert!(!reversed && a.segment == 0 && b.segment == 1);
    let (a, b, reversed) = replaced_stretch(&p, end, start);
    assert!(reversed && a.segment == 0 && b.segment == 1);
    let mut minter = AnchorIdMinter::new(3);
    let stroke = fitted(&[(20.0, 0.5), (30.0, 10.0), (39.5, 20.0)]);
    let plan = plan_redraw(&p, (start, end), &stroke, (false, false), &mut minter).unwrap();
    doc.replace_stretch(&plan.edit).unwrap();
    let redrawn = doc.path(p.id).unwrap();
    assert!(redrawn.closed);
    assert!(
        !redrawn
            .anchors
            .iter()
            .any(|a| a.point == Point::new(40.0, 0.0)),
        "the corner went"
    );
    assert!(
        redrawn
            .anchors
            .iter()
            .any(|a| a.point == Point::new(40.0, 40.0))
    );
}
