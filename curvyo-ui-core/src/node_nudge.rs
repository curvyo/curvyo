//! The arrow-key nudge of selected nodes: the `move_anchors` moves of one key event, or the
//! refusal when a node would leave the document (`specs/0172-node-edit-overhaul/` criteria 10
//! to 13). Distances and the coordinate limit are the Select tool's nudge (`nudge.rs`).

use curvyo_document_core::{AnchorId, Document, NodeId, PathSnapshot, Point};

use crate::nudge::{NudgeEvent, NudgeOutcome, NudgeRun};
use crate::transform_commit::offset_within_limit;

/// What one arrow event does to the selected nodes.
#[derive(Debug, Clone, PartialEq)]
pub enum NodeNudge {
    /// Each node's id and its new position, ready for `Document::move_anchors`.
    Moves(Vec<(NodeId, AnchorId, Point)>),
    /// A node would leave the document's coordinate limit: nothing moves.
    TooFar,
    /// None of the selected nodes resolves in `paths` (only a segment or a handle is selected,
    /// or the nodes are gone): nothing to move.
    Nothing,
}

/// The positions `nodes` have in `paths` (nodes that no longer resolve are skipped).
#[must_use]
pub fn node_positions(
    paths: &[PathSnapshot],
    nodes: &[(NodeId, AnchorId)],
) -> Vec<(NodeId, AnchorId, Point)> {
    nodes
        .iter()
        .filter_map(|&(path, anchor)| {
            paths
                .iter()
                .find(|p| p.id == path)
                .and_then(|snapshot| snapshot.anchor(anchor))
                .map(|a| (path, anchor, a.point))
        })
        .collect()
}

/// The moves of `event` for `nodes`: every node by the event's distance (1 mm, 10 mm with
/// Shift), its handles going with it because they are stored relative to it. A Spiro path's
/// controls are moved through the inverse of its transform, as the release of a drag does.
#[must_use]
pub fn node_nudge(
    paths: &[PathSnapshot],
    nodes: &[(NodeId, AnchorId)],
    event: NudgeEvent,
) -> NodeNudge {
    let positions = node_positions(paths, nodes);
    let Some((first, rest)) = positions.split_first() else {
        return NodeNudge::Nothing;
    };
    let bounds = rest
        .iter()
        .fold((first.2, first.2), |(min, max), &(_, _, p)| {
            (
                Point::new(min.x.min(p.x), min.y.min(p.y)),
                Point::new(max.x.max(p.x), max.y.max(p.y)),
            )
        });
    if !offset_within_limit(bounds, event.offset()) {
        return NodeNudge::TooFar;
    }
    let offset = event.offset();
    let mut moves = Vec::with_capacity(positions.len());
    for (path, anchor, point) in positions {
        let mut target = point.translated(offset);
        if let Some(matrix) = paths
            .iter()
            .find(|p| p.id == path)
            .and_then(|snapshot| snapshot.spiro_transform.as_deref().copied())
        {
            let Some(inverse) = matrix.inverse_representable() else {
                return NodeNudge::Nothing;
            };
            target = inverse.apply_point(target);
        }
        moves.push((path, anchor, target));
    }
    NodeNudge::Moves(moves)
}

/// Nudges the selected `nodes` by `event` in one `move_anchors` commit and returns the run the
/// event belongs to, as [`crate::nudge`] does for objects: a repeat of a held key continues the
/// run, so the commits of a held key are one history step (`0020` criterion 54).
pub fn nudge_nodes(
    document: &Document,
    paths: &[PathSnapshot],
    nodes: &[(NodeId, AnchorId)],
    event: NudgeEvent,
    previous: Option<&NudgeRun>,
) -> NudgeOutcome {
    let moves = match node_nudge(paths, nodes, event) {
        NodeNudge::Moves(moves) => moves,
        NodeNudge::TooFar => return NudgeOutcome::TooFar,
        NodeNudge::Nothing => return NudgeOutcome::NothingToMove,
    };
    let before = document.version();
    let continues = NudgeRun::continues(previous, event, &before);
    if continues {
        document.continue_step();
    }
    let _ = document.move_anchors(&moves);
    let after = document.version();
    if after == before {
        return NudgeOutcome::NothingToMove;
    }
    NudgeOutcome::Moved {
        run: NudgeRun::after(previous, continues, event, after),
        new_run: !continues,
    }
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::{NewAnchor, Vec2};

    use super::*;
    use crate::nudge::Arrow;

    fn event(arrow: Arrow, shift: bool) -> NudgeEvent {
        NudgeEvent {
            arrow,
            shift,
            fine: false,
            repeat: false,
            time_ms: 0.0,
        }
    }

    fn path_at(document: &Document, points: &[(f64, f64)]) -> (NodeId, Vec<AnchorId>) {
        let ids: Vec<AnchorId> = (1..)
            .map(|n| AnchorId::new(1, n))
            .take(points.len())
            .collect();
        let anchors: Vec<NewAnchor> = ids
            .iter()
            .zip(points)
            .map(|(&id, &(x, y))| NewAnchor::corner(id, Point::new(x, y)))
            .collect();
        (document.create_path(&anchors, false), ids)
    }

    fn snapshots(document: &Document) -> Vec<PathSnapshot> {
        document
            .object_ids()
            .into_iter()
            .filter_map(|id| document.path(id))
            .collect()
    }

    #[test]
    fn right_and_down_are_positive_and_shift_is_ten_millimetres() {
        let document = Document::new(1);
        let (path, ids) = path_at(&document, &[(0.0, 0.0), (10.0, 0.0)]);
        let paths = snapshots(&document);
        let nodes = [(path, ids[0])];
        let moved = |arrow, shift| match node_nudge(&paths, &nodes, event(arrow, shift)) {
            NodeNudge::Moves(m) => m[0].2,
            other => panic!("moves, got {other:?}"),
        };
        assert_eq!(moved(Arrow::Right, false), Point::new(1.0, 0.0));
        assert_eq!(moved(Arrow::Down, false), Point::new(0.0, 1.0));
        assert_eq!(moved(Arrow::Left, true), Point::new(-10.0, 0.0));
        assert_eq!(moved(Arrow::Up, true), Point::new(0.0, -10.0));
    }

    #[test]
    fn a_node_beyond_the_coordinate_limit_refuses_the_whole_nudge() {
        let document = Document::new(1);
        let limit = crate::transform_commit::MAX_COORDINATE_MM;
        let (path, ids) = path_at(&document, &[(0.0, 0.0), (limit - 0.5, 0.0)]);
        let paths = snapshots(&document);
        let nodes = [(path, ids[0]), (path, ids[1])];
        assert_eq!(
            node_nudge(&paths, &nodes, event(Arrow::Right, false)),
            NodeNudge::TooFar
        );
        let before = document.version();
        let outcome = nudge_nodes(&document, &paths, &nodes, event(Arrow::Right, true), None);
        assert_eq!(outcome, NudgeOutcome::TooFar);
        assert_eq!(document.version(), before, "nothing written");
    }

    #[test]
    fn no_node_gives_nothing_and_handles_travel_with_their_node() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let path = document.create_path(
            &[
                NewAnchor {
                    id: a,
                    point: Point::new(5.0, 5.0),
                    handle_in: Vec2::new(-2.0, 0.0),
                    handle_out: Vec2::new(2.0, 0.0),
                    kind: curvyo_document_core::AnchorKind::Corner,
                },
                NewAnchor::corner(AnchorId::new(1, 2), Point::new(50.0, 5.0)),
            ],
            false,
        );
        let paths = snapshots(&document);
        assert_eq!(
            node_nudge(&paths, &[], event(Arrow::Right, false)),
            NodeNudge::Nothing
        );
        let outcome = nudge_nodes(
            &document,
            &paths,
            &[(path, a)],
            event(Arrow::Right, false),
            None,
        );
        assert!(matches!(outcome, NudgeOutcome::Moved { new_run: true, .. }));
        let anchor = document.path(path).expect("exists").anchors[0];
        assert_eq!(anchor.point, Point::new(6.0, 5.0));
        assert_eq!(
            (anchor.handle_in, anchor.handle_out),
            (Vec2::new(-2.0, 0.0), Vec2::new(2.0, 0.0))
        );
    }
}
