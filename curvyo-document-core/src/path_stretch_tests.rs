//! Tests of `replace_stretch` and of a growth that carries a profile (`specs/0158-pen-display`
//! slice 3 criteria 14, 16, 18 to 20, 24; ADR 0095 amendment S4, S5).

use super::*;
use crate::path_extend::{PathEnd, PathGrowth};
use crate::units::Point;

fn id(tag: u64, i: u64) -> AnchorId {
    AnchorId::new(tag, i)
}

fn corner(tag: u64, i: u64, x: f64, y: f64) -> NewAnchor {
    NewAnchor::corner(id(tag, i), Point::new(x, y))
}

/// An open line of nodes at x = 0, 10, .. 40 and a closed square A B C D.
fn paths(doc: &Document) -> (NodeId, NodeId) {
    #[allow(clippy::cast_precision_loss)]
    let line: Vec<NewAnchor> = (0..5).map(|i| corner(1, i, i as f64 * 10.0, 0.0)).collect();
    let square = [
        corner(2, 0, 0.0, 0.0),
        corner(2, 1, 10.0, 0.0),
        corner(2, 2, 10.0, 10.0),
        corner(2, 3, 0.0, 10.0),
    ];
    (
        doc.create_path(&line, false),
        doc.create_path(&square, true),
    )
}

fn ids_of(doc: &Document, path: NodeId) -> Vec<AnchorId> {
    doc.path(path)
        .unwrap()
        .anchors
        .iter()
        .map(|a| a.id)
        .collect()
}

fn edit(path: NodeId, after: AnchorId, before: AnchorId, added: Vec<NewAnchor>) -> StretchEdit {
    StretchEdit {
        path,
        after,
        before,
        added,
        replace: Vec::new(),
        profile: None,
    }
}

#[test]
fn an_open_stretch_is_replaced_in_one_commit_keeping_the_other_ids() {
    let doc = Document::new(1);
    let (line, _) = paths(&doc);
    let steps = doc.own_step_count();
    let mut junction = *doc.path(line).unwrap().anchor(id(1, 1)).unwrap();
    junction.point = Point::new(10.0, 1.0);
    let mut change = edit(line, id(1, 1), id(1, 3), vec![corner(9, 0, 20.0, 5.0)]);
    change.replace = vec![junction];
    doc.replace_stretch(&change).unwrap();
    assert_eq!(doc.own_step_count(), steps + 1);
    assert_eq!(
        ids_of(&doc, line),
        vec![id(1, 0), id(1, 1), id(9, 0), id(1, 3), id(1, 4)]
    );
    assert_eq!(
        doc.path(line).unwrap().anchors[1].point,
        Point::new(10.0, 1.0)
    );
    // Backwards on an open path, or a removed node replaced: refused, nothing written.
    let back = edit(line, id(1, 3), id(1, 1), Vec::new());
    assert_eq!(
        doc.replace_stretch(&back),
        Err(PathEditError::NotExtendable)
    );
    let mut gone = edit(line, id(1, 0), id(1, 3), Vec::new());
    gone.replace = vec![*doc.path(line).unwrap().anchor(id(1, 1)).unwrap()];
    assert_eq!(doc.replace_stretch(&gone), Err(PathEditError::NoSuchAnchor));
    let twice = edit(line, id(1, 0), id(1, 3), vec![corner(1, 4, 1.0, 1.0)]);
    assert_eq!(
        doc.replace_stretch(&twice),
        Err(PathEditError::DuplicateAnchorId)
    );
    assert_eq!(doc.own_step_count(), steps + 1);
}

#[test]
fn a_closed_stretch_round_the_seam_starts_the_outline_at_before() {
    let doc = Document::new(1);
    let (_, square) = paths(&doc);
    doc.replace_stretch(&edit(
        square,
        id(2, 3),
        id(2, 1),
        vec![corner(9, 0, -2.0, -2.0)],
    ))
    .unwrap();
    let path = doc.path(square).unwrap();
    assert!(path.closed);
    assert_eq!(
        ids_of(&doc, square),
        vec![id(2, 1), id(2, 2), id(2, 3), id(9, 0)]
    );
}

#[test]
fn width_profiles_are_replaced_with_the_edit_and_refused_when_shared() {
    let doc = Document::new(1);
    let (line, _) = paths(&doc);
    doc.set_width_profiles(&[(line, vec![(id(5, 0), 0.0, 0.5), (id(5, 1), 1.0, 1.0)])])
        .unwrap();
    // A profiled path without a profile in the edit is refused (ADR 0053 decision 4).
    let plain = edit(line, id(1, 1), id(1, 3), Vec::new());
    assert_eq!(
        doc.replace_stretch(&plain),
        Err(PathEditError::NeedsConversion)
    );
    let mut profiled = plain.clone();
    profiled.profile = Some(vec![(id(6, 0), 0.0, 0.25), (id(6, 1), 0.6, 1.5)]);
    doc.replace_stretch(&profiled).unwrap();
    let points = doc.path(line).unwrap().width_points;
    assert_eq!(points.len(), 2);
    assert!(
        points
            .iter()
            .any(|p| p.id == id(6, 1) && (p.multiplier - 1.5).abs() < 1e-12)
    );
    let mut bad = edit(line, id(1, 0), id(1, 3), Vec::new());
    bad.profile = Some(vec![(id(7, 0), 1.5, 1.0)]);
    assert_eq!(
        doc.replace_stretch(&bad),
        Err(PathEditError::InvalidWidthProfile)
    );
    // The same growth through extend_path.
    let growth = |profile| PathGrowth {
        path: line,
        end: PathEnd::Last,
        at: id(1, 4),
        added: vec![corner(8, 0, 60.0, 0.0)],
        absorb: None,
        replace: Vec::new(),
        drop: Vec::new(),
        profile,
    };
    assert_eq!(
        doc.extend_path(&growth(None)),
        Err(PathEditError::NeedsConversion)
    );
    doc.extend_path(&growth(Some(vec![(id(6, 5), 0.5, 2.0)])))
        .unwrap();
    let path = doc.path(line).unwrap();
    assert_eq!(path.width_points.len(), 1);
    assert_eq!(path.anchors.last().unwrap().id, id(8, 0));
    // In a shared document a non-empty profile is refused; an empty one is not.
    let shared = Document::new(2);
    let (line, _) = paths(&shared);
    shared.mark_shared();
    let mut change = edit(line, id(1, 1), id(1, 3), Vec::new());
    change.profile = Some(vec![(id(6, 0), 0.0, 1.0)]);
    assert_eq!(shared.replace_stretch(&change), Err(PathEditError::Shared));
    change.profile = Some(Vec::new());
    shared.replace_stretch(&change).unwrap();
    assert_eq!(shared.path(line).unwrap().width_points.len(), 0);
}
