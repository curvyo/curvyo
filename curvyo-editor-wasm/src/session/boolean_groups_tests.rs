//! Session-level tests of the boolean operations on groups (`specs/0016-boolean-operations`,
//! addendum "Booleans on groups"): a group is read as its leaves, one undo step per operation.

use curvyo_document_core::{Document, Length, NodeId, Point, RectBounds, pack};
use curvyo_ui_core::BooleanOp;

use super::Session;
use crate::BooleanOutcome;

fn rect(document: &Document, x: f64, y: f64, side: f64) -> NodeId {
    document.create_rect(RectBounds {
        origin: Point::new(x, y),
        width: Length::from_mm(side),
        height: Length::from_mm(side),
    })
}

fn open(document: &Document) -> Session {
    Session::open(2, &pack(document, "0.1.0").unwrap()).unwrap()
}

fn count(session: &Session) -> usize {
    session.document.object_ids().len()
}

fn select(session: &mut Session, ids: &[NodeId]) {
    session.selection.set(ids);
    session.sync_context();
}

fn run(session: &mut Session, op: BooleanOp) -> (BooleanOutcome, usize) {
    let before = session.undo_len();
    let outcome = session.apply_boolean(op);
    (outcome, session.undo_len() - before)
}

/// A big square below, a group of two small squares inside it above: select all.
fn path_and_group() -> (Session, NodeId, [NodeId; 2]) {
    let document = Document::new(1);
    let big = rect(&document, 0.0, 0.0, 40.0);
    let small = [
        rect(&document, 5.0, 5.0, 10.0),
        rect(&document, 25.0, 25.0, 10.0),
    ];
    document.group_objects(&small).unwrap();
    let mut session = open(&document);
    select(&mut session, &[big, small[0], small[1]]);
    (session, big, small)
}

#[test]
fn a_path_minus_a_group_subtracts_everything_in_it_in_one_step() {
    let (mut session, _, _) = path_and_group();
    let (outcome, steps) = run(&mut session, BooleanOp::Difference);
    assert!(matches!(
        outcome,
        BooleanOutcome::Applied {
            operands: 3,
            compound: true,
            ..
        }
    ));
    assert_eq!(steps, 1, "one undo step");
    assert_eq!(count(&session), 1);
    session.undo();
    assert_eq!(count(&session), 3, "undone in one");
}

#[test]
fn a_group_minus_a_path_cuts_each_leaf_and_keeps_the_group() {
    let document = Document::new(1);
    let a = rect(&document, 0.0, 0.0, 20.0);
    let b = rect(&document, 100.0, 0.0, 10.0);
    let group = document.group_objects(&[a, b]).unwrap();
    let cover = rect(&document, 95.0, -5.0, 30.0);
    let cutter = rect(&document, 10.0, 10.0, 30.0);
    let mut session = open(&document);
    select(&mut session, &[a, b, cover, cutter]);
    let (outcome, steps) = run(&mut session, BooleanOp::Difference);
    assert!(
        matches!(outcome, BooleanOutcome::Applied { operands: 4, .. }),
        "{outcome:?}"
    );
    assert_eq!(steps, 1);
    assert_eq!(count(&session), 1, "b is covered, the cutters are gone");
    assert!(session.document.is_group(group), "the group stays in place");
    session.undo();
    assert_eq!(count(&session), 4);
}

#[test]
fn a_nested_group_is_flattened() {
    let document = Document::new(1);
    let big = rect(&document, 0.0, 0.0, 60.0);
    let a = rect(&document, 5.0, 5.0, 10.0);
    let b = rect(&document, 25.0, 25.0, 10.0);
    let inner = document.group_objects(&[a, b]).unwrap();
    let c = rect(&document, 45.0, 5.0, 10.0);
    document.group_objects(&[inner, c]).unwrap();
    let mut session = open(&document);
    select(&mut session, &[big, a, b, c]);
    let (outcome, steps) = run(&mut session, BooleanOp::Difference);
    assert!(
        matches!(
            outcome,
            BooleanOutcome::Applied {
                operands: 4,
                compound: true,
                ..
            }
        ),
        "{outcome:?}"
    );
    assert_eq!(steps, 1);
    assert_eq!(count(&session), 1);
}

#[test]
fn reverse_difference_cuts_the_top_group_by_the_rest() {
    let document = Document::new(1);
    let low = rect(&document, 15.0, 15.0, 10.0);
    let a = rect(&document, 0.0, 0.0, 20.0);
    let b = rect(&document, 100.0, 0.0, 10.0);
    document.group_objects(&[a, b]).unwrap();
    let mut session = open(&document);
    select(&mut session, &[low, a, b]);
    let (outcome, steps) = run(&mut session, BooleanOp::ReverseDifference);
    assert!(
        matches!(outcome, BooleanOutcome::Applied { operands: 3, .. }),
        "{outcome:?}"
    );
    assert_eq!(steps, 1);
    assert_eq!(
        count(&session),
        2,
        "both leaves survive, the low one is gone"
    );
}

#[test]
fn union_intersection_and_exclusion_take_a_group_as_its_leaves() {
    for op in [
        BooleanOp::Union,
        BooleanOp::Intersection,
        BooleanOp::Exclusion,
    ] {
        let document = Document::new(1);
        let a = rect(&document, 0.0, 0.0, 20.0);
        let b = rect(&document, 10.0, 10.0, 20.0);
        document.group_objects(&[a, b]).unwrap();
        let c = rect(&document, 5.0, 5.0, 20.0);
        let mut session = open(&document);
        select(&mut session, &[a, b, c]);
        let (outcome, steps) = run(&mut session, op);
        assert!(
            matches!(outcome, BooleanOutcome::Applied { operands: 3, .. }),
            "{op:?}: {outcome:?}"
        );
        assert_eq!(steps, 1, "{op:?}");
        assert_eq!(count(&session), 1, "{op:?}");
        session.undo();
        assert_eq!(count(&session), 3, "{op:?}");
    }
}

#[test]
fn a_single_group_difference_cuts_its_bottom_leaf_by_the_rest() {
    let document = Document::new(1);
    let a = rect(&document, 0.0, 0.0, 20.0);
    let b = rect(&document, 10.0, 10.0, 20.0);
    document.group_objects(&[a, b]).unwrap();
    let mut session = open(&document);
    select(&mut session, &[a, b]);
    let (outcome, steps) = run(&mut session, BooleanOp::Difference);
    assert!(
        matches!(outcome, BooleanOutcome::Applied { operands: 2, .. }),
        "{outcome:?}"
    );
    assert_eq!(steps, 1);
    assert_eq!(count(&session), 1);
}

/// A group of two disjoint squares intersected with a bar across both: two pieces, not nothing.
#[test]
fn a_group_of_disjoint_shapes_intersected_with_a_bar_gives_two_pieces() {
    let document = Document::new(1);
    let a = rect(&document, 0.0, 0.0, 10.0);
    let b = rect(&document, 30.0, 0.0, 10.0);
    document.group_objects(&[a, b]).unwrap();
    let bar = document.create_rect(RectBounds {
        origin: Point::new(-5.0, 2.0),
        width: Length::from_mm(60.0),
        height: Length::from_mm(4.0),
    });
    let mut session = open(&document);
    select(&mut session, &[a, b, bar]);
    let (outcome, steps) = run(&mut session, BooleanOp::Intersection);
    assert!(
        matches!(outcome, BooleanOutcome::Applied { compound: true, .. }),
        "{outcome:?}"
    );
    assert_eq!(steps, 1);
    assert_eq!(count(&session), 1);
    session.undo();
    assert_eq!(count(&session), 3);
}

/// Group against group: the union of each side is intersected.
#[test]
fn a_group_intersected_with_a_group_uses_the_union_of_each() {
    let document = Document::new(1);
    let a = rect(&document, 0.0, 0.0, 10.0);
    let b = rect(&document, 30.0, 0.0, 10.0);
    document.group_objects(&[a, b]).unwrap();
    let c = rect(&document, 5.0, 5.0, 10.0);
    let d = rect(&document, 35.0, 5.0, 10.0);
    document.group_objects(&[c, d]).unwrap();
    let mut session = open(&document);
    select(&mut session, &[a, b, c, d]);
    let (outcome, steps) = run(&mut session, BooleanOp::Intersection);
    assert!(
        matches!(outcome, BooleanOutcome::Applied { compound: true, .. }),
        "{outcome:?}"
    );
    assert_eq!(steps, 1);
}
