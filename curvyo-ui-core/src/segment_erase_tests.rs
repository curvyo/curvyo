//! Tests of Segment erase (`specs/0158-pen-display` slice 3 criteria 26 to 28).

use curvyo_document_core::{AnchorId, Document};

use super::*;

fn line(doc: &Document, tag: u64, a: (f64, f64), b: (f64, f64)) -> NodeId {
    doc.create_path(
        &[
            NewAnchor::corner(AnchorId::new(tag, 0), Point::new(a.0, a.1)),
            NewAnchor::corner(AnchorId::new(tag, 1), Point::new(b.0, b.1)),
        ],
        false,
    )
}

fn objects(doc: &Document) -> Vec<ObjectSnapshot> {
    doc.read_objects().objects.to_vec()
}

/// Erases across `xs` (vertical strokes at those x from y −1 to 1) and returns the kept pieces'
/// end x values, or `None` for a whole removal.
fn erase(doc: &Document, target: NodeId, xs: &[f64]) -> Option<Vec<(f64, f64)>> {
    let read = objects(doc);
    let target = erase_target(&read, target).unwrap();
    let mut touched = Vec::new();
    for &x in xs {
        target.touch(
            &[Point::new(x, -1.0), Point::new(x, 1.0)],
            0.5,
            &mut touched,
        );
    }
    match target.removal(&touched) {
        Removal::None => Some(vec![]),
        Removal::Whole => None,
        Removal::Pieces { kept, .. } => {
            let mut minter = AnchorIdMinter::new(9);
            let pieces = target.pieces(&kept, &mut minter);
            Some(
                pieces
                    .iter()
                    .map(|p| (p.anchors[0].point.x, p.anchors[p.anchors.len() - 1].point.x))
                    .collect(),
            )
        }
    }
}

fn crossed(xs: &[f64]) -> (Document, NodeId) {
    let doc = Document::new(1);
    let p = line(&doc, 1, (0.0, 0.0), (100.0, 0.0));
    for (k, &x) in xs.iter().enumerate() {
        line(&doc, 10 + k as u64, (x, -10.0), (x, 10.0));
    }
    (doc, p)
}

fn near(got: &[(f64, f64)], want: &[(f64, f64)]) -> bool {
    got.len() == want.len()
        && got
            .iter()
            .zip(want)
            .all(|(g, w)| (g.0 - w.0).abs() <= 0.01 && (g.1 - w.1).abs() <= 0.01)
}

#[test]
fn criterion_26_the_piece_between_the_nearest_crossings_goes() {
    let (doc, p) = crossed(&[30.0, 70.0]);
    let kept = erase(&doc, p, &[50.0]).unwrap();
    assert!(near(&kept, &[(0.0, 30.0), (70.0, 100.0)]), "{kept:?}");
    // The crossing lines are cut targets of their own, untouched here.
    assert_eq!(erase(&doc, p, &[]).unwrap(), vec![]);
}

#[test]
fn criterion_27_one_side_none_several_places_and_at_a_crossing() {
    let (doc, p) = crossed(&[30.0]);
    assert!(near(&erase(&doc, p, &[60.0]).unwrap(), &[(0.0, 30.0)]));
    let (doc, p) = crossed(&[]);
    assert_eq!(erase(&doc, p, &[60.0]), None, "no cut: the whole path");
    let (doc, p) = crossed(&[20.0, 40.0, 60.0, 80.0]);
    let kept = erase(&doc, p, &[30.0, 70.0]).unwrap();
    assert!(
        near(&kept, &[(0.0, 20.0), (40.0, 60.0), (80.0, 100.0)]),
        "{kept:?}"
    );
    // Exactly at a crossing: both adjoining stretches go.
    let kept = erase(&doc, p, &[40.0]).unwrap();
    assert!(near(&kept, &[(0.0, 20.0), (60.0, 100.0)]), "{kept:?}");
}

#[test]
fn criterion_27_a_closed_path_keeps_the_rest_as_one_open_piece() {
    let doc = Document::new(1);
    let square: Vec<NewAnchor> = [(10.0, -20.0), (90.0, -20.0), (90.0, 20.0), (10.0, 20.0)]
        .iter()
        .enumerate()
        .map(|(i, &(x, y))| NewAnchor::corner(AnchorId::new(2, i as u64), Point::new(x, y)))
        .collect();
    let p = doc.create_path(&square, true);
    line(&doc, 3, (30.0, -30.0), (30.0, 30.0));
    line(&doc, 4, (70.0, -30.0), (70.0, 30.0));
    let read = objects(&doc);
    let target = erase_target(&read, p).unwrap();
    let mut touched = Vec::new();
    target.touch(
        &[Point::new(50.0, 19.0), Point::new(50.0, 21.0)],
        0.5,
        &mut touched,
    );
    let Removal::Pieces { kept, removed } = target.removal(&touched) else {
        panic!();
    };
    assert_eq!(kept.len(), 1);
    assert_eq!(removed.len(), 1);
    let pieces = target.pieces(&kept, &mut AnchorIdMinter::new(9));
    assert_eq!(pieces.len(), 1);
    let ends = (
        pieces[0].anchors[0].point,
        pieces[0].anchors.last().unwrap().point,
    );
    let xs = [ends.0.x, ends.1.x];
    assert!(
        xs.iter().any(|x| (x - 30.0).abs() < 0.01) && xs.iter().any(|x| (x - 70.0).abs() < 0.01)
    );
    // Nothing of the top side between the two crossings stays.
    assert!(
        pieces[0]
            .anchors
            .iter()
            .all(|a| (a.point.y - 20.0).abs() > 1e-9 || a.point.x <= 30.01 || a.point.x >= 69.99)
    );
    // One crossing only: the whole closed path goes.
    let doc = Document::new(1);
    let p = doc.create_path(&square, true);
    line(&doc, 3, (30.0, -30.0), (30.0, 0.0));
    let read = objects(&doc);
    let target = erase_target(&read, p).unwrap();
    let mut touched = Vec::new();
    target.touch(
        &[Point::new(50.0, 19.0), Point::new(50.0, 21.0)],
        0.5,
        &mut touched,
    );
    assert_eq!(target.removal(&touched), Removal::Whole);
}

#[test]
fn criterion_30_only_paths_and_shapes_are_cut() {
    let (doc, p) = crossed(&[30.0]);
    let objects = objects(&doc);
    assert!(segment_cuttable(
        objects.iter().find(|o| o.id() == p).unwrap()
    ));
    assert!(erase_target(&objects, p).is_some());
}
