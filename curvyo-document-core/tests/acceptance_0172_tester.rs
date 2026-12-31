//! Independent tester acceptance tests for `specs/0172-node-edit-overhaul` criteria 29 to 33
//! (Reverse direction) and 48 to 56 (Remove small paths), written from the specification and the
//! public API before the implementation was read.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::many_single_char_names,
    clippy::too_many_lines,
    clippy::float_cmp,
    clippy::doc_markdown,
    missing_docs
)]

use curvyo_document_core::{
    AnchorId, AnchorKind, Document, DocumentSize, ItemRecord, NewAnchor, NewOperation,
    NewOutputPage, NodeId, Point, SmallPathRemoval, Vec2, member_key_text, reversed_anchors,
};
use serde_json::json;

fn id(n: u64) -> AnchorId {
    AnchorId::new(7, n)
}

fn anchor(
    n: u64,
    x: f64,
    y: f64,
    hin: (f64, f64),
    hout: (f64, f64),
    kind: AnchorKind,
) -> NewAnchor {
    NewAnchor {
        id: id(n),
        point: Point::new(x, y),
        handle_in: Vec2::new(hin.0, hin.1),
        handle_out: Vec2::new(hout.0, hout.1),
        kind,
    }
}

fn corner(n: u64, x: f64, y: f64) -> NewAnchor {
    NewAnchor::corner(id(n), Point::new(x, y))
}

fn undo_last(document: &Document) {
    let step = document.own_steps().last().unwrap().step;
    document.undo_step(step).unwrap();
}

fn same(a: &[NewAnchor], b: &[NewAnchor], tol: f64) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(p, q)| {
            p.id == q.id
                && p.kind == q.kind
                && (p.point.x - q.point.x).abs() <= tol
                && (p.point.y - q.point.y).abs() <= tol
                && (p.handle_in.x - q.handle_in.x).abs() <= tol
                && (p.handle_in.y - q.handle_in.y).abs() <= tol
                && (p.handle_out.x - q.handle_out.x).abs() <= tol
                && (p.handle_out.y - q.handle_out.y).abs() <= tol
        })
}

type P = (f64, f64);

/// Points of the outline in traversal order sampled per segment (the path as drawn).
fn sample(anchors: &[NewAnchor], closed: bool, per: usize) -> Vec<P> {
    let n = anchors.len();
    let segs = if closed { n } else { n - 1 };
    let mut out = Vec::new();
    for i in 0..segs {
        let (a, b) = (&anchors[i], &anchors[(i + 1) % n]);
        let p0 = (a.point.x, a.point.y);
        let p1 = (a.point.x + a.handle_out.x, a.point.y + a.handle_out.y);
        let p2 = (b.point.x + b.handle_in.x, b.point.y + b.handle_in.y);
        let p3 = (b.point.x, b.point.y);
        for j in 0..=per {
            let t = j as f64 / per as f64;
            let u = 1.0 - t;
            let w = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            out.push((
                w.0 * p0.0 + w.1 * p1.0 + w.2 * p2.0 + w.3 * p3.0,
                w.0 * p0.1 + w.1 * p1.1 + w.2 * p2.1 + w.3 * p3.1,
            ));
        }
    }
    out
}

fn curvy_open() -> Vec<NewAnchor> {
    vec![
        anchor(1, 0.0, 0.0, (0.0, 0.0), (5.0, 8.0), AnchorKind::Asymmetric),
        anchor(
            2,
            20.0,
            5.0,
            (-6.0, -4.0),
            (7.0, 2.0),
            AnchorKind::Symmetric,
        ),
        anchor(3, 40.0, -3.0, (-9.0, 1.0), (0.0, 0.0), AnchorKind::Corner),
        anchor(
            4,
            55.0,
            12.0,
            (-3.0, -7.0),
            (4.0, 4.0),
            AnchorKind::Asymmetric,
        ),
    ]
}

fn curvy_closed() -> Vec<NewAnchor> {
    vec![
        anchor(1, 0.0, 0.0, (-5.0, 3.0), (5.0, -3.0), AnchorKind::Symmetric),
        anchor(
            2,
            30.0,
            0.0,
            (-4.0, -3.0),
            (6.0, 5.0),
            AnchorKind::Asymmetric,
        ),
        anchor(3, 30.0, 30.0, (0.0, 0.0), (-8.0, 2.0), AnchorKind::Corner),
        anchor(
            4,
            0.0,
            30.0,
            (6.0, 1.0),
            (-2.0, -6.0),
            AnchorKind::Asymmetric,
        ),
        anchor(
            5,
            -6.0,
            15.0,
            (0.0, 4.0),
            (0.0, -4.0),
            AnchorKind::Symmetric,
        ),
    ]
}

// ---------------------------------------------------------------------------------------------
// Criteria 29, 30, 33: reversed_anchors and the command
// ---------------------------------------------------------------------------------------------

#[test]
fn ac29_open_path_order_handles_swap_and_kinds_stay_on_their_node() {
    let a = vec![
        corner(1, 0.0, 0.0),
        corner(2, 10.0, 0.0),
        corner(3, 10.0, 10.0),
    ];
    let r = reversed_anchors(&a);
    let ids: Vec<_> = r.iter().map(|x| x.id).collect();
    assert_eq!(ids, vec![id(3), id(2), id(1)]);

    let open = curvy_open();
    let r = reversed_anchors(&open);
    assert_eq!(r.len(), 4);
    for (k, node) in r.iter().enumerate() {
        let src = &open[3 - k];
        assert_eq!(node.id, src.id);
        assert_eq!(node.kind, src.kind, "kind stays on the physical node");
        assert_eq!(node.point, src.point);
        assert_eq!(node.handle_in, src.handle_out, "handles swap");
        assert_eq!(node.handle_out, src.handle_in, "handles swap");
    }
}

#[test]
fn ac30_closed_path_keeps_its_first_node_and_reverses_the_rest() {
    let sq = vec![
        corner(1, 0.0, 0.0),
        corner(2, 10.0, 0.0),
        corner(3, 10.0, 10.0),
        corner(4, 0.0, 10.0),
    ];
    // The command is what the maker meets: a closed path through the document.
    let d = Document::new(1);
    let path = d.create_path(&sq, true);
    d.reverse_outlines(&[(path, vec![0])]).unwrap();
    let after = d.path(path).unwrap();
    assert!(after.closed);
    let ids: Vec<_> = after.anchors.iter().map(|x| x.id).collect();
    assert_eq!(ids, vec![id(1), id(4), id(3), id(2)], "A D C B");
    assert_eq!(after.anchors[0].point, Point::new(0.0, 0.0));
}

#[test]
fn ac29_ac30_the_drawn_shape_is_identical_for_open_and_closed() {
    for (anchors, closed) in [(curvy_open(), false), (curvy_closed(), true)] {
        let d = Document::new(1);
        let path = d.create_path(&anchors, closed);
        let before = sample(&d.path(path).unwrap().anchors, closed, 50);
        d.reverse_outlines(&[(path, vec![0])]).unwrap();
        let p = d.path(path).unwrap();
        assert_eq!(p.closed, closed);
        let after = sample(&p.anchors, closed, 50);
        // Every point of the old outline is a point of the new outline within 1e-9: compare as sets
        // by nearest sample on the same parameter grid (the grid is symmetric per segment).
        for q in &before {
            let best = after
                .iter()
                .map(|s| libm::hypot(s.0 - q.0, s.1 - q.1))
                .fold(f64::INFINITY, f64::min);
            assert!(best < 1e-9, "closed {closed}: point {q:?} moved by {best}");
        }
    }
}

#[test]
fn ac33_double_reverse_is_identity_and_undo_restores_exactly() {
    for (anchors, closed) in [(curvy_open(), false), (curvy_closed(), true)] {
        let d = Document::new(1);
        let path = d.create_path(&anchors, closed);
        let original = d.path(path).unwrap().anchors;
        d.reverse_outlines(&[(path, vec![0])]).unwrap();
        assert!(!same(&d.path(path).unwrap().anchors, &original, 1e-12) || anchors.len() < 2);
        d.reverse_outlines(&[(path, vec![0])]).unwrap();
        assert!(
            same(&d.path(path).unwrap().anchors, &original, 1e-12),
            "closed {closed}"
        );
        // One undo per reverse.
        let steps = d.own_steps().len();
        d.reverse_outlines(&[(path, vec![0])]).unwrap();
        assert_eq!(d.own_steps().len(), steps + 1, "one step");
        undo_last(&d);
        assert!(same(&d.path(path).unwrap().anchors, &original, 1e-12));
    }
}

#[test]
fn ac29_several_paths_are_one_atomic_step() {
    let d = Document::new(1);
    let a = d.create_path(&curvy_open(), false);
    let b = d.create_path(
        &[
            corner(21, 0.0, 50.0),
            corner(22, 10.0, 50.0),
            corner(23, 20.0, 60.0),
        ],
        false,
    );
    let steps = d.own_steps().len();
    d.reverse_outlines(&[(a, vec![0]), (b, vec![0])]).unwrap();
    assert_eq!(d.own_steps().len(), steps + 1);
    assert_eq!(d.path(b).unwrap().anchors[0].id, id(23));
    undo_last(&d);
    assert_eq!(d.path(a).unwrap().anchors[0].id, id(1));
    assert_eq!(d.path(b).unwrap().anchors[0].id, id(21));
}

// ---------------------------------------------------------------------------------------------
// Criterion 31: compound paths
// ---------------------------------------------------------------------------------------------

fn square(first: u64, x: f64, size: f64, reverse: bool) -> (Vec<NewAnchor>, bool) {
    let mut c = vec![
        corner(first, x, 0.0),
        corner(first + 1, x + size, 0.0),
        corner(first + 2, x + size, size),
        corner(first + 3, x, size),
    ];
    if reverse {
        c = vec![c[0], c[3], c[2], c[1]];
    }
    (c, true)
}

fn compound(d: &Document) -> NodeId {
    let base = d.create_path(&[corner(1, 900.0, 900.0), corner(2, 901.0, 900.0)], false);
    d.replace_with_path(
        &[base],
        base,
        &[square(100, 0.0, 50.0, false), square(200, 10.0, 20.0, true)],
        "combine_paths",
    )
    .unwrap()
}

#[test]
fn ac31_only_the_named_outline_of_a_compound_is_reversed_and_starts_stay() {
    let d = Document::new(1);
    let path = compound(&d);
    let before = d.path(path).unwrap();
    let outer: Vec<AnchorId> = before
        .subpaths()
        .next()
        .unwrap()
        .anchors
        .iter()
        .map(|a| a.id)
        .collect();
    let hole: Vec<AnchorId> = before
        .subpaths()
        .nth(1)
        .unwrap()
        .anchors
        .iter()
        .map(|a| a.id)
        .collect();
    d.reverse_outlines(&[(path, vec![1])]).unwrap();
    let after = d.path(path).unwrap();
    let outer_after: Vec<AnchorId> = after
        .subpaths()
        .next()
        .unwrap()
        .anchors
        .iter()
        .map(|a| a.id)
        .collect();
    let hole_after: Vec<AnchorId> = after
        .subpaths()
        .nth(1)
        .unwrap()
        .anchors
        .iter()
        .map(|a| a.id)
        .collect();
    assert_eq!(outer_after, outer, "outline 0 untouched");
    assert_eq!(
        hole_after[0], hole[0],
        "a closed outline keeps its first node"
    );
    let mut tail: Vec<_> = hole[1..].to_vec();
    tail.reverse();
    assert_eq!(&hole_after[1..], &tail[..]);
    assert!(after.subpaths().all(|s| s.closed));
    // Both outlines at once, then twice: identity.
    d.reverse_outlines(&[(path, vec![0, 1])]).unwrap();
    d.reverse_outlines(&[(path, vec![0, 1])]).unwrap();
    let again = d.path(path).unwrap();
    assert_eq!(
        again.subpaths().nth(1).unwrap().anchors,
        after.subpaths().nth(1).unwrap().anchors
    );
}

// ---------------------------------------------------------------------------------------------
// Criterion 32: width profile mirrors, tabs stay where they are
// ---------------------------------------------------------------------------------------------

#[test]
fn ac32_width_stops_mirror_along_arc_length_and_keep_their_width() {
    let d = Document::new(1);
    let path = d.create_path(&curvy_open(), false);
    d.set_width_point(path, id(900), 0.1, 0.2).unwrap();
    d.set_width_point(path, id(901), 0.8, 0.8).unwrap();
    d.reverse_outlines(&[(path, vec![0])]).unwrap();
    let mut points = d.width_points(path).unwrap();
    points.sort_by(|a, b| a.position.total_cmp(&b.position));
    assert_eq!(points.len(), 2);
    assert!(
        (points[0].position - 0.2).abs() < 1e-9,
        "0.8 became {}",
        points[0].position
    );
    assert!((points[0].multiplier - 0.8).abs() < 1e-12);
    assert!(
        (points[1].position - 0.9).abs() < 1e-9,
        "0.1 became {}",
        points[1].position
    );
    assert!((points[1].multiplier - 0.2).abs() < 1e-12);
    // Twice is the identity within 1e-9.
    d.reverse_outlines(&[(path, vec![0])]).unwrap();
    let mut points = d.width_points(path).unwrap();
    points.sort_by(|a, b| a.position.total_cmp(&b.position));
    assert!((points[0].position - 0.1).abs() < 1e-9 && (points[1].position - 0.8).abs() < 1e-9);
}

#[test]
fn ac32_tabs_stay_at_the_same_place_in_the_plane() {
    let d = Document::new(1);
    // A closed 25 mm square: 100 mm long. A tab at 12 mm along A to B (10 000 000 units per mm).
    let path = d.create_path(&square(1, 0.0, 25.0, false).0, true);
    let page = d
        .add_output_page(NewOutputPage {
            process: "curvyo.laser",
            label: "Laser",
            profile: None,
            work_area: DocumentSize::from_mm(400.0, 300.0),
        })
        .unwrap();
    let manufacturing = d
        .pages()
        .into_iter()
        .find(|p| p.id == page.id)
        .unwrap()
        .kind
        .manufacturing()
        .unwrap();
    let operation = d
        .add_operation(
            manufacturing,
            &NewOperation {
                kind: "cut",
                name: "Cut 1",
                settings: None,
            },
            0,
            &[vec![path]],
        )
        .unwrap();
    let key = member_key_text(&[path]);
    let map = |v: serde_json::Value| v.as_object().unwrap().clone();
    let tabs = map(json!({"0": [{"at": 120_000_000u64}, {"at": 300_000_000u64}]}));
    d.write_operation_records(
        operation,
        &[(ItemRecord::Tabs, key.clone(), Some(tabs.clone()))],
        "records",
    )
    .unwrap();
    d.reverse_outlines(&[(path, vec![0])]).unwrap();
    let read = || {
        d.operation_records(operation, ItemRecord::Tabs).unwrap()[&key]
            .as_object()
            .unwrap()
            .clone()
    };
    let at: Vec<u64> = read()["0"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["at"].as_u64().unwrap())
        .collect();
    assert_eq!(
        at,
        vec![700_000_000, 880_000_000],
        "positions mirrored and re-sorted"
    );
    d.reverse_outlines(&[(path, vec![0])]).unwrap();
    assert_eq!(read(), tabs, "reverse twice restores the tabs");
}

// ---------------------------------------------------------------------------------------------
// Criteria 49 to 55: remove small paths (command level)
// ---------------------------------------------------------------------------------------------

fn rect_path(d: &Document, first: u64, x: f64, y: f64, w: f64, h: f64) -> NodeId {
    d.create_path(
        &[
            corner(first, x, y),
            corner(first + 1, x + w, y),
            corner(first + 2, x + w, y + h),
            corner(first + 3, x, y + h),
        ],
        true,
    )
}

#[test]
fn ac55_removed_objects_come_back_in_their_stack_place_with_one_undo() {
    let d = Document::new(1);
    let a = rect_path(&d, 10, 0.0, 0.0, 0.2, 0.2);
    let b = rect_path(&d, 20, 5.0, 0.0, 30.0, 30.0);
    let c = rect_path(&d, 30, 50.0, 0.0, 0.2, 0.2);
    let order = d.object_ids();
    let steps = d.own_steps().len();
    d.remove_small_paths(&SmallPathRemoval {
        objects: vec![a, c],
        outlines: vec![],
    })
    .unwrap();
    assert_eq!(d.own_steps().len(), steps + 1);
    assert_eq!(d.object_ids(), vec![b]);
    undo_last(&d);
    assert_eq!(d.object_ids(), order);
    assert!(d.path(a).is_some() && d.path(c).is_some());
}

#[test]
fn ac51_a_compound_keeps_ids_and_the_remaining_outlines_in_order() {
    let d = Document::new(1);
    let base = d.create_path(&[corner(1, 900.0, 900.0), corner(2, 901.0, 900.0)], false);
    let path = d
        .replace_with_path(
            &[base],
            base,
            &[
                square(100, 0.0, 50.0, false),
                square(200, 10.0, 0.2, false),
                square(300, 30.0, 10.0, false),
            ],
            "combine_paths",
        )
        .unwrap();
    d.remove_small_paths(&SmallPathRemoval {
        objects: vec![],
        outlines: vec![(path, vec![1])],
    })
    .unwrap();
    let p = d.path(path).unwrap();
    let firsts: Vec<AnchorId> = p.subpaths().map(|s| s.anchors[0].id).collect();
    assert_eq!(firsts, vec![id_n(100), id_n(300)]);
    assert!(p.is_compound(), "stays a compound path");
    // Remove the first outline of what is left, then the last one is the only one: no silent
    // conversion (the object remains the same node).
    d.remove_small_paths(&SmallPathRemoval {
        objects: vec![],
        outlines: vec![(path, vec![0])],
    })
    .unwrap();
    let p = d.path(path).unwrap();
    assert_eq!(p.subpaths().count(), 1);
    assert_eq!(p.anchors[0].id, id_n(300));
}

fn id_n(n: u64) -> AnchorId {
    id(n)
}
