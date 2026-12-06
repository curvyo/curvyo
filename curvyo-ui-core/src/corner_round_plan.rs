//! The rewrites that round or chamfer the selected corner nodes, and the counts the Round
//! corners bar shows (`specs/0172-node-edit-overhaul` criteria 90 to 94, ADR notes N16 to N18).

use std::collections::HashSet;

use curvyo_document_core::{
    AnchorId, AnchorKind, Document, NewAnchor, NodeId, ObjectSnapshot, OutlineRewrite, PathRewrite,
};
use curvyo_geometry_core::{OutlineTriple, RoundAnchor, RoundingStats, round_outline};

use crate::anchor_id_minter::AnchorIdMinter;

/// The Corner radius field's smallest and largest value, millimetres.
pub const CORNER_RADIUS_RANGE_MM: (f64, f64) = (0.01, 1000.0);
/// The radius a bar opens with, millimetres (criterion 90).
pub const DEFAULT_CORNER_RADIUS_MM: f64 = 2.0;

/// What one Round corners press does.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RoundCornersPlan {
    /// The outlines to rewrite, for `Document::rewrite_outlines`.
    pub rewrites: Vec<PathRewrite>,
    /// The new outlines (changed ones only) with their closed flag, for the preview.
    pub drawn: Vec<(Vec<OutlineTriple>, bool)>,
    /// The counts of the geometry, summed over the outlines.
    pub stats: RoundingStats,
    /// Selected objects that are no plain path (primitives, text, images, ...).
    pub shapes_skipped: usize,
}

impl RoundCornersPlan {
    /// Whether nothing would be rounded ("Nothing to round").
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rewrites.is_empty()
    }
}

/// Whether `nodes` hold a node Round corners could act on: kind Corner, not the end of an open
/// outline.
#[must_use]
pub fn corner_nodes_selected(document: &Document, nodes: &[(NodeId, AnchorId)]) -> bool {
    nodes.iter().any(|&(path, anchor)| {
        document.path(path).is_some_and(|snapshot| {
            snapshot.curve_kind.is_bezier()
                && snapshot.subpaths().any(|outline| {
                    let count = outline.anchors.len();
                    outline.anchors.iter().enumerate().any(|(k, a)| {
                        a.id == anchor
                            && a.kind == AnchorKind::Corner
                            && (if outline.closed {
                                count >= 3
                            } else {
                                k > 0 && k + 1 < count
                            })
                    })
                })
        })
    })
}

/// Rounds (or with `chamfer` chamfers) the corner nodes of `nodes` by `amount_mm` (radius, or
/// the setback). Objects of `selected` that are no Bézier path are counted, not touched. Every
/// kept node keeps its id; the corner's id goes to the trim point on its leaving neighbour, the
/// other new nodes get ids from `minter`.
#[must_use]
pub fn plan_round_corners(
    document: &Document,
    selected: &[NodeId],
    nodes: &[(NodeId, AnchorId)],
    amount_mm: f64,
    chamfer: bool,
    minter: &mut AnchorIdMinter,
) -> RoundCornersPlan {
    let mut plan = RoundCornersPlan::default();
    let mut seen: HashSet<NodeId> = HashSet::new();
    for leaf in selected.iter().flat_map(|&id| document.leaves_of(id)) {
        if seen.insert(leaf)
            && !matches!(document.object(leaf), Some(ObjectSnapshot::Path(p)) if p.curve_kind.is_bezier())
        {
            plan.shapes_skipped += 1;
        }
    }
    let mut paths: Vec<NodeId> = Vec::new();
    for &(path, _) in nodes {
        if !paths.contains(&path) {
            paths.push(path);
        }
    }
    for path_id in paths {
        let Some(path) = document.path(path_id).filter(|p| p.curve_kind.is_bezier()) else {
            continue;
        };
        let chosen: HashSet<AnchorId> = nodes
            .iter()
            .filter(|(id, _)| *id == path_id)
            .map(|&(_, anchor)| anchor)
            .collect();
        let mut edits = Vec::new();
        for (index, outline) in path.subpaths().enumerate() {
            let flags: Vec<bool> = outline
                .anchors
                .iter()
                .map(|a| chosen.contains(&a.id))
                .collect();
            if !flags.contains(&true) {
                continue;
            }
            let anchors: Vec<RoundAnchor> = outline
                .anchors
                .iter()
                .map(|a| (a.point, a.handle_in, a.handle_out, a.kind))
                .collect();
            let result = round_outline(&anchors, outline.closed, &flags, amount_mm, chamfer);
            plan.stats.add(&result.stats);
            if result.stats.rounded == 0 {
                continue;
            }
            plan.drawn.push((
                result
                    .nodes
                    .iter()
                    .map(|n| (n.point, n.handle_in, n.handle_out))
                    .collect(),
                outline.closed,
            ));
            edits.push(OutlineRewrite {
                outline: u32::try_from(index).unwrap_or(u32::MAX),
                anchors: result
                    .nodes
                    .iter()
                    .map(|node| NewAnchor {
                        id: node
                            .source
                            .and_then(|k| outline.anchors.get(k).map(|a| a.id))
                            .unwrap_or_else(|| minter.mint()),
                        point: node.point,
                        handle_in: node.handle_in,
                        handle_out: node.handle_out,
                        kind: node.kind,
                    })
                    .collect(),
            });
        }
        if !edits.is_empty() {
            plan.rewrites.push(PathRewrite {
                path: path_id,
                outlines: edits,
            });
        }
    }
    plan
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use curvyo_document_core::{Point, RectBounds};

    use super::*;

    fn square(document: &Document, first: u64, side: f64) -> NodeId {
        let corners = [(0.0, 0.0), (side, 0.0), (side, side), (0.0, side)];
        let anchors: Vec<NewAnchor> = corners
            .iter()
            .zip(first..)
            .map(|(&(x, y), n)| NewAnchor::corner(AnchorId::new(1, n), Point::new(x, y)))
            .collect();
        document.create_path(&anchors, true)
    }

    fn all(path: NodeId, first: u64, count: u64) -> Vec<(NodeId, AnchorId)> {
        (first..first + count)
            .map(|n| (path, AnchorId::new(1, n)))
            .collect()
    }

    /// AC 90, 93: ids are stable (the first node stays first, the corner's id goes to the second
    /// trim point), new nodes are minted, one rewrite per outline.
    #[test]
    fn ids_stay_and_new_nodes_are_minted() {
        let document = Document::new(1);
        let path = square(&document, 1, 40.0);
        let mut minter = AnchorIdMinter::new(2);
        let plan = plan_round_corners(
            &document,
            &[path],
            &all(path, 1, 4),
            4.0,
            false,
            &mut minter,
        );
        assert_eq!(plan.stats.rounded, 4);
        assert_eq!(plan.rewrites.len(), 1);
        let anchors = &plan.rewrites[0].outlines[0].anchors;
        assert_eq!(anchors.len(), 8);
        assert_eq!(anchors[0].id, AnchorId::new(1, 1));
        let kept: Vec<AnchorId> = anchors
            .iter()
            .map(|a| a.id)
            .filter(|id| (1..=4).any(|n| *id == AnchorId::new(1, n)))
            .collect();
        assert_eq!(
            kept,
            (1..=4).map(|n| AnchorId::new(1, n)).collect::<Vec<_>>()
        );
        document
            .rewrite_outlines(&plan.rewrites, "round_corners")
            .unwrap();
        assert_eq!(document.path(path).unwrap().anchors.len(), 8);
    }

    /// AC 94: a primitive in a mixed selection is counted and left alone.
    #[test]
    fn a_primitive_in_the_selection_is_counted() {
        let document = Document::new(1);
        let path = square(&document, 1, 40.0);
        let rect = document.create_rect(RectBounds::from_corners(
            Point::new(0.0, 0.0),
            Point::new(10.0, 10.0),
        ));
        let mut minter = AnchorIdMinter::new(2);
        let plan = plan_round_corners(
            &document,
            &[path, rect],
            &all(path, 1, 1),
            2.0,
            true,
            &mut minter,
        );
        assert_eq!((plan.shapes_skipped, plan.stats.rounded), (1, 1));
        assert!(!plan.is_empty());
    }

    /// A node that is not selected, a skipped corner and a Smooth neighbour stay.
    #[test]
    fn nothing_selected_or_nothing_to_round_plans_nothing() {
        let document = Document::new(1);
        let path = square(&document, 1, 40.0);
        let mut minter = AnchorIdMinter::new(2);
        let plan = plan_round_corners(&document, &[path], &[], 2.0, false, &mut minter);
        assert!(plan.is_empty());
        assert!(corner_nodes_selected(&document, &all(path, 1, 1)));
        let open = document.create_path(
            &[
                NewAnchor::corner(AnchorId::new(1, 10), Point::new(0.0, 0.0)),
                NewAnchor::corner(AnchorId::new(1, 11), Point::new(5.0, 0.0)),
            ],
            false,
        );
        assert!(!corner_nodes_selected(&document, &all(open, 10, 2)));
        let plan = plan_round_corners(
            &document,
            &[open],
            &all(open, 10, 2),
            2.0,
            false,
            &mut minter,
        );
        assert_eq!((plan.stats.not_corners, plan.stats.rounded), (2, 0));
    }

    /// AC 90: the outlines of a compound path are rounded separately.
    #[test]
    fn compound_members_round_by_outline() {
        let document = Document::new(1);
        let base = square(&document, 1, 10.0);
        let corners = |first: u64, x: f64| -> (Vec<NewAnchor>, bool) {
            let pts = [(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)];
            (
                pts.iter()
                    .zip(first..)
                    .map(|(&(cx, cy), n)| {
                        NewAnchor::corner(AnchorId::new(1, n), Point::new(x + cx, cy + 50.0))
                    })
                    .collect(),
                true,
            )
        };
        let path = document
            .replace_with_path(
                &[base],
                base,
                &[corners(100, 0.0), corners(200, 40.0)],
                "combine_paths",
            )
            .unwrap();
        let mut minter = AnchorIdMinter::new(2);
        let nodes = vec![(path, AnchorId::new(1, 101)), (path, AnchorId::new(1, 201))];
        let plan = plan_round_corners(&document, &[path], &nodes, 2.0, false, &mut minter);
        assert_eq!(plan.stats.rounded, 2);
        assert_eq!(plan.rewrites[0].outlines.len(), 2);
        document
            .rewrite_outlines(&plan.rewrites, "round_corners")
            .unwrap();
    }
}
