//! Tests of [`super`]: a move of a Bézier or B-spline path writes one placement
//! (`specs/0176-performance-interaction` criteria 7, 10, 11 and 13; ADR s5nn).
#![allow(clippy::unwrap_used)]

use loro::LoroValue;

use crate::document::{OBJECTS_TREE, ROOT_MAP};
use crate::paths::tree_id_of;
use crate::{
    AnchorId, Angle, CameFrom, CurveKind, Document, FragmentTarget, NewAnchor, NodeId,
    ObjectSnapshot, Point, Vec2,
};

/// A closed ring of `count` corner nodes around `(x, 0)`, anchor ids from `first`.
fn ring(d: &Document, first: u64, x: f64, count: u64) -> NodeId {
    let anchors: Vec<_> = (0..count)
        .map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let angle = std::f64::consts::TAU * n as f64 / count as f64;
            NewAnchor::corner(
                AnchorId::new(1, first + n),
                Point::new(x + 3.0 * libm::cos(angle), 3.0 * libm::sin(angle)),
            )
        })
        .collect();
    d.create_path(&anchors, true)
}

fn points(d: &Document, id: NodeId) -> Vec<(f64, f64)> {
    d.path(id)
        .unwrap()
        .all_anchors()
        .map(|a| (a.point.x, a.point.y))
        .collect()
}

fn shifted(points: &[(f64, f64)], dx: f64, dy: f64) -> Vec<(f64, f64)> {
    points.iter().map(|&(x, y)| (x + dx, y + dy)).collect()
}

fn stored_placement(d: &Document, id: NodeId) -> Option<LoroValue> {
    let meta = d
        .loro()
        .get_tree(OBJECTS_TREE)
        .get_meta(tree_id_of(id))
        .unwrap();
    meta.get(crate::path_placement::KEY)
        .map(|v| v.get_deep_value())
}

fn ops(d: &Document) -> usize {
    d.loro().len_ops()
}

fn peer(d: &Document, id: u64) -> Document {
    Document::from_loro_snapshot(id, &d.export_loro_snapshot().unwrap()).unwrap()
}

fn merge(a: &Document, b: &Document) {
    let from_b = b.loro().export(loro::ExportMode::all_updates()).unwrap();
    let from_a = a.loro().export(loro::ExportMode::all_updates()).unwrap();
    a.loro().import(&from_b).unwrap();
    b.loro().import(&from_a).unwrap();
}

/// Criterion 7 and the op-count guard of ADR s5nn Decision 9: one operation per moved path,
/// whatever its node count, and the read shows the moved anchors in page coordinates.
#[test]
fn a_move_writes_one_operation_per_path_whatever_its_node_count() {
    let d = Document::new(1);
    let small = ring(&d, 0, 0.0, 3);
    let large = ring(&d, 100, 20.0, 400);
    let before = (points(&d, small), points(&d, large));
    let count = ops(&d);
    d.translate_objects(&[small, large], Vec2::new(2.5, -1.25))
        .unwrap();
    assert_eq!(ops(&d) - count, 2, "one placement per path");
    assert_eq!(points(&d, small), shifted(&before.0, 2.5, -1.25));
    assert_eq!(points(&d, large), shifted(&before.1, 2.5, -1.25));
    assert_eq!(d.path(large).unwrap().spiro_transform, None, "flattened");
}

/// Criterion 10: 100 moves and 100 undos return every anchor to where it was within 1e-9 mm.
#[test]
fn a_hundred_moves_and_their_undos_return_every_anchor() {
    let d = Document::new(1);
    let id = ring(&d, 0, 0.0, 7);
    let start = points(&d, id);
    let mut steps = Vec::new();
    for k in 0..100 {
        d.translate_objects(&[id], Vec2::new(0.1 * f64::from(k), -0.37))
            .unwrap();
        steps.push(d.own_steps().last().unwrap().step);
    }
    for step in steps.into_iter().rev() {
        d.undo_step(step).unwrap();
    }
    for (now, then) in points(&d, id).iter().zip(&start) {
        assert!((now.0 - then.0).abs() <= 1e-9 && (now.1 - then.1).abs() <= 1e-9);
    }
}

/// Frage 3arh default B: while the document is shared a move writes the anchors, never a
/// placement.
#[test]
fn a_shared_document_moves_the_anchors() {
    let d = Document::new(1);
    let id = ring(&d, 0, 0.0, 4);
    let before = points(&d, id);
    d.mark_shared();
    let count = ops(&d);
    d.translate_objects(&[id], Vec2::new(1.0, 0.0)).unwrap();
    assert_eq!(ops(&d) - count, 4, "every anchor");
    assert_eq!(stored_placement(&d, id), None);
    assert_eq!(points(&d, id), shifted(&before, 1.0, 0.0));
}

/// ADR s5nn Decision 6: the first placement write raises the root format in a reserved commit
/// before the edit, and an undo of the move keeps it.
#[test]
fn the_first_placement_raises_the_root_format_and_undo_keeps_it() {
    let d = Document::new(1);
    let id = ring(&d, 0, 0.0, 4);
    let root = d.loro().get_map(ROOT_MAP);
    root.insert(
        crate::document::KEY_FORMAT_VERSION,
        crate::CURRENT_FORMAT_VERSION - 1,
    )
    .unwrap();
    d.commit_migration(|_| {});
    d.translate_objects(&[id], Vec2::new(1.0, 0.0)).unwrap();
    let version = || {
        root.get(crate::document::KEY_FORMAT_VERSION)
            .unwrap()
            .get_deep_value()
    };
    assert_eq!(
        version(),
        LoroValue::I64(i64::from(crate::CURRENT_FORMAT_VERSION))
    );
    let step = d.own_steps().last().unwrap().step;
    d.undo_step(step).unwrap();
    assert_eq!(
        version(),
        LoroValue::I64(i64::from(crate::CURRENT_FORMAT_VERSION))
    );
}

/// Align and Distribute write their moves as results: a result that only translates a path is
/// one placement write too (**(Proposal)**, ADR s5nn left that writer unverified).
#[test]
fn a_translated_result_writes_one_placement() {
    let d = Document::new(1);
    let id = ring(&d, 0, 0.0, 50);
    let moved = d.object(id).unwrap().translated(Vec2::new(-4.0, 3.0));
    let count = ops(&d);
    d.transform_objects(std::slice::from_ref(&moved), false)
        .unwrap();
    assert_eq!(ops(&d) - count, 1);
    assert_eq!(d.object(id).unwrap(), moved);
}

/// Criterion 11: rotate, a node drag and Join read page coordinates and write the path's local
/// frame; the placement stays and the result is the one of an unmoved path at the same place.
#[test]
fn commands_on_a_moved_path_give_the_result_of_an_unmoved_one() {
    let offset = Vec2::new(10.0, 5.0);
    let moved = Document::new(1);
    let a = ring(&moved, 0, 0.0, 5);
    moved.translate_objects(&[a], offset).unwrap();
    let plain = Document::new(1);
    let b = plain.create_path(
        &moved
            .path(a)
            .unwrap()
            .anchors
            .iter()
            .map(|n| NewAnchor::corner(n.id, n.point))
            .collect::<Vec<_>>(),
        true,
    );
    for d in [&moved, &plain] {
        let id = d.object_ids()[0];
        let turned = d
            .object(id)
            .unwrap()
            .rotated(Point::new(3.0, 4.0), Angle::from_radians(0.25));
        d.rotate_object(&turned).unwrap();
        d.move_anchors(&[(id, AnchorId::new(1, 2), Point::new(7.0, 8.0))])
            .unwrap();
    }
    let read = |d: &Document, id| points(d, id);
    for (p, q) in read(&moved, a).iter().zip(read(&plain, b)) {
        assert!((p.0 - q.0).abs() <= 1e-9 && (p.1 - q.1).abs() <= 1e-9);
    }
    assert!(stored_placement(&moved, a).is_some(), "the placement stays");
}

/// Join of two paths moved by different placements: the second path's nodes land in the first
/// path's frame where they were on the page.
#[test]
fn join_of_two_moved_paths_keeps_every_node_on_the_page() {
    let d = Document::new(1);
    let anchors = |first: u64, x: f64| {
        [
            NewAnchor::corner(AnchorId::new(1, first), Point::new(x, 0.0)),
            NewAnchor::corner(AnchorId::new(1, first + 1), Point::new(x + 5.0, 0.0)),
        ]
    };
    let a = d.create_path(&anchors(1, 0.0), false);
    let b = d.create_path(&anchors(11, 20.0), false);
    d.translate_objects(&[a], Vec2::new(1.0, 2.0)).unwrap();
    d.translate_objects(&[b], Vec2::new(-3.0, 4.0)).unwrap();
    let expected: Vec<_> = points(&d, a).into_iter().chain(points(&d, b)).collect();
    let (joined, _) = d
        .join_endpoints(a, AnchorId::new(1, 2), b, AnchorId::new(1, 11))
        .unwrap();
    let after = points(&d, joined);
    assert_eq!(after[0], expected[0]);
    assert_eq!(after[after.len() - 1], expected[3]);
}

/// A copy from another document starts without a placement where the source shows it.
#[test]
fn an_inserted_fragment_comes_without_a_placement() {
    let source = Document::new(1);
    let id = ring(&source, 0, 0.0, 4);
    source
        .translate_objects(&[id], Vec2::new(6.0, 0.0))
        .unwrap();
    let fragment = source.extract_fragment(&[id], None).unwrap();
    let target = Document::new(2);
    let page = target.pages()[0].id.clone();
    let ids: Vec<_> = (0..fragment.anchor_count() as u64)
        .map(|k| AnchorId::new(2, 50 + k))
        .collect();
    target
        .insert_fragment(
            &fragment,
            FragmentTarget::Elements {
                page: &page,
                offset: Vec2::new(0.0, 1.0),
            },
            &CameFrom {
                document: "Source".to_owned(),
                page: "Page 1".to_owned(),
                page_id: "page".to_owned(),
                item: None,
                at: crate::came_from::UnixMillis::new(0),
                online: None,
            },
            &ids,
        )
        .unwrap();
    let copy = target.object_ids()[0];
    assert_eq!(stored_placement(&target, copy), None);
    assert_eq!(
        points(&target, copy),
        shifted(&points(&source, id), 0.0, 1.0)
    );
}

/// A move far beyond the entry limit writes the anchors: a placement there would be damage.
#[test]
fn a_move_beyond_the_entry_limit_writes_the_anchors() {
    let d = Document::new(1);
    let id = ring(&d, 0, 0.0, 3);
    d.translate_objects(&[id], Vec2::new(2e7, 0.0)).unwrap();
    assert_eq!(stored_placement(&d, id), None);
    let bytes = crate::pack(&d, "0.1.0").unwrap();
    assert!(crate::unpack(2, &bytes).is_ok());
}

/// Criterion 13 and ADR s5nn Decision 5: a move merges with a concurrent node drag, anchor insert
/// or rotate; two concurrent moves end in one of them, never a blend.
#[test]
fn a_move_merges_with_a_node_drag_and_two_moves_end_in_one() {
    let a = Document::new(1);
    let id = ring(&a, 0, 0.0, 4);
    let start = points(&a, id);
    let b = peer(&a, 2);
    a.translate_objects(&[id], Vec2::new(10.0, 0.0)).unwrap();
    b.move_anchors(&[(id, AnchorId::new(1, 1), Point::new(0.0, 9.0))])
        .unwrap();
    merge(&a, &b);
    let mut expected = shifted(&start, 10.0, 0.0);
    expected[1] = (10.0, 9.0);
    assert_eq!(points(&a, id), expected, "the drag moves with the path");
    assert_eq!(points(&b, id), expected);

    let c = peer(&a, 3);
    a.translate_objects(&[id], Vec2::new(1.0, 0.0)).unwrap();
    c.translate_objects(&[id], Vec2::new(0.0, 2.0)).unwrap();
    merge(&a, &c);
    let one = shifted(&expected, 1.0, 0.0);
    let other = shifted(&expected, 0.0, 2.0);
    let merged = points(&a, id);
    assert_eq!(merged, points(&c, id));
    assert!(
        merged == one || merged == other,
        "one move wins: {merged:?}"
    );
}

#[test]
fn a_move_merges_with_an_anchor_insert_and_a_rotate() {
    let a = Document::new(1);
    let id = ring(&a, 0, 0.0, 4);
    let b = peer(&a, 2);
    let c = peer(&a, 3);
    a.translate_objects(&[id], Vec2::new(10.0, 0.0)).unwrap();
    b.insert_anchor(
        id,
        AnchorId::new(1, 0),
        NewAnchor::corner(AnchorId::new(2, 9), Point::new(1.0, 1.0)),
        Vec2::ZERO,
        Vec2::ZERO,
    )
    .unwrap();
    merge(&a, &b);
    let inserted = a.path(id).unwrap().anchor(AnchorId::new(2, 9)).copied();
    assert_eq!(inserted.unwrap().point, Point::new(11.0, 1.0));

    let turned = c
        .object(id)
        .unwrap()
        .rotated(Point::new(0.0, 0.0), Angle::from_radians(0.5));
    c.rotate_object(&turned).unwrap();
    merge(&a, &c);
    let ObjectSnapshot::Path(turned) = turned else {
        panic!("a path")
    };
    let expected = turned.anchors[0].point.translated(Vec2::new(10.0, 0.0));
    let now = a.path(id).unwrap().anchors[0].point;
    assert!((now.x - expected.x).abs() <= 1e-9 && (now.y - expected.y).abs() <= 1e-9);
    assert_eq!(a.path(id).unwrap().curve_kind, CurveKind::Bezier);
}

/// A Spiro path moved beyond the entry limit still opens: its placement keeps the rule of ADR
/// 0053, under which older files were saved.
#[test]
fn a_far_spiro_move_still_opens() {
    let d = Document::new(1);
    let id = d
        .create_editable_curve(
            &[
                NewAnchor::corner(AnchorId::new(1, 1), Point::new(0.0, 0.0)),
                NewAnchor::corner(AnchorId::new(1, 2), Point::new(1.0, 0.0)),
            ],
            false,
            CurveKind::Spiro,
        )
        .unwrap();
    d.translate_objects(&[id], Vec2::new(2e7, 0.0)).unwrap();
    let bytes = crate::pack(&d, "0.1.0").unwrap();
    assert!(crate::unpack(2, &bytes).is_ok());
}

/// The root format is raised before a command's first write: on a file of format 104, a move of
/// a placed page and a path writes the same step as on a file of this build; no write of it lands
/// in the reserved migration commit.
#[test]
fn the_root_bump_precedes_a_placed_page_move() {
    let step_ops = |older: bool| {
        let d = Document::new(1);
        let drawing = d.pages()[0].id.clone();
        let laser = d
            .add_output_page(crate::NewOutputPage {
                process: "curvyo.laser",
                label: "Laser",
                profile: None,
                work_area: crate::DocumentSize::from_mm(400.0, 300.0),
            })
            .unwrap();
        let placed = d
            .place_page(
                &laser.id,
                &drawing,
                crate::Affine::translation(Vec2::new(10.0, 10.0)),
            )
            .unwrap();
        let path = ring(&d, 0, 0.0, 4);
        if older {
            let root = d.loro().get_map(ROOT_MAP);
            root.insert(
                crate::document::KEY_FORMAT_VERSION,
                crate::CURRENT_FORMAT_VERSION - 1,
            )
            .unwrap();
            d.loro().commit();
        }
        d.translate_objects(&[placed, path], Vec2::new(5.0, 0.0))
            .unwrap();
        let peer = d.loro().peer_id();
        let end = d.loro().oplog_vv().get(&peer).copied().unwrap();
        let step = d.loro().get_change(loro::ID::new(peer, end - 1)).unwrap();
        assert!(step.message().starts_with("translate_objects"));
        (step.len, d.object(placed))
    };
    assert_eq!(step_ops(true), step_ops(false));
}
