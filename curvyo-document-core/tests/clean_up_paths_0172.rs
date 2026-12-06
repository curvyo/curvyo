//! `Document::clean_up_paths` (`specs/0172-node-edit-overhaul` criterion 87): node rewrites and
//! the removal of strays in one commit; a refusal writes nothing; Undo restores both.

#![allow(clippy::unwrap_used, clippy::cast_possible_truncation)]

use curvyo_document_core::{
    AnchorId, CleanUpError, Document, NewAnchor, NodeId, OutlineRewrite, PathRewrite, Point,
    SmallPathRemoval,
};

fn run(first: u64, xs: &[f64]) -> (Vec<NewAnchor>, bool) {
    (
        xs.iter()
            .zip(first..)
            .map(|(&x, n)| NewAnchor::corner(AnchorId::new(1, n), Point::new(x, 0.0)))
            .collect(),
        false,
    )
}

/// A compound path of an outline with a duplicate node (ids 1 to 4) and a stray (id 10).
fn compound(document: &Document) -> NodeId {
    let base = document.create_path(
        &[
            NewAnchor::corner(AnchorId::new(1, 900), Point::new(900.0, 900.0)),
            NewAnchor::corner(AnchorId::new(1, 901), Point::new(901.0, 900.0)),
        ],
        false,
    );
    document
        .replace_with_path(
            &[base],
            base,
            &[run(1, &[0.0, 10.0, 10.0, 20.0]), run(10, &[5.0, 5.0001])],
            "combine_paths",
        )
        .unwrap()
}

#[test]
fn a_stray_outline_and_a_duplicate_node_go_in_one_step_and_undo_restores_both() {
    let document = Document::new(1);
    let path = compound(&document);
    let steps = document.own_steps().len();
    let before = document.path(path).unwrap();
    let anchors = &before.anchors;
    let rewrite = PathRewrite {
        path,
        outlines: vec![OutlineRewrite {
            outline: 0,
            anchors: vec![anchors[0], anchors[1], anchors[3]],
        }],
    };
    let removal = SmallPathRemoval {
        objects: Vec::new(),
        outlines: vec![(path, vec![1])],
    };
    document
        .clean_up_paths(std::slice::from_ref(&rewrite), &removal)
        .unwrap();
    assert_eq!(document.own_steps().len(), steps + 1);
    let after = document.path(path).unwrap();
    assert_eq!((after.anchors.len(), after.extra_subpaths.len()), (3, 0));
    let last = document.own_steps().last().unwrap().step;
    document.undo_step(last).unwrap();
    let back = document.path(path).unwrap();
    assert_eq!((back.anchors.len(), back.extra_subpaths.len()), (4, 1));
}

#[test]
fn a_failed_check_writes_nothing() {
    let document = Document::new(1);
    let path = compound(&document);
    let steps = document.own_steps().len();
    let anchors = document.path(path).unwrap().anchors;
    let rewrite = PathRewrite {
        path,
        outlines: vec![OutlineRewrite {
            outline: 0,
            anchors: vec![anchors[0], anchors[1], anchors[3]],
        }],
    };
    let overlap = SmallPathRemoval {
        objects: Vec::new(),
        outlines: vec![(path, vec![0])],
    };
    assert_eq!(
        document.clean_up_paths(std::slice::from_ref(&rewrite), &overlap),
        Err(CleanUpError::Overlap)
    );
    let missing = SmallPathRemoval {
        objects: Vec::new(),
        outlines: vec![(path, vec![7])],
    };
    assert!(
        document
            .clean_up_paths(std::slice::from_ref(&rewrite), &missing)
            .is_err()
    );
    assert_eq!(document.own_steps().len(), steps);
    assert_eq!(document.path(path).unwrap().anchors.len(), 4);
}
