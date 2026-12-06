//! The segments an Insert nodes press divides and the rewrites that divide them
//! (`specs/0172-node-edit-overhaul` criterion 85, ADR note N13).

use std::collections::HashSet;

use curvyo_document_core::{
    AnchorId, AnchorKind, NewAnchor, NodeId, OutlineRewrite, PathRewrite, PathSnapshot, Vec2,
};
use curvyo_geometry_core::divide_segment;

use crate::anchor_id_minter::AnchorIdMinter;
use crate::selection::NodeSelection;

/// The Divide into field's smallest and largest value.
pub const DIVIDE_PARTS_RANGE: (usize, usize) = (2, 20);

/// What one Insert nodes press does.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DividePlan {
    /// The outlines to rewrite, for `Document::rewrite_outlines`.
    pub rewrites: Vec<PathRewrite>,
    /// The nodes the press adds, in path order.
    pub new_nodes: Vec<(NodeId, AnchorId)>,
    /// The segments divided.
    pub segments: usize,
}

/// One outline's segments to divide, by index of their start node (the last index is the closing
/// segment of a closed outline).
fn selected_segments(selection: &NodeSelection, path: &PathSnapshot) -> Vec<(usize, Vec<usize>)> {
    let chosen: HashSet<AnchorId> = match selection.segment_with_path() {
        Some((id, start, end)) if id == path.id => [start, end].into_iter().collect(),
        _ => selection
            .node_pairs()
            .iter()
            .filter(|(id, _)| *id == path.id)
            .map(|&(_, anchor)| anchor)
            .collect(),
    };
    if chosen.len() < 2 {
        return Vec::new();
    }
    path.subpaths()
        .enumerate()
        .filter_map(|(outline, subpath)| {
            let count = subpath.anchors.len();
            let starts: Vec<usize> = (0..count)
                .filter(|&k| {
                    let closing = k + 1 == count;
                    (!closing || (subpath.closed && count >= 3))
                        && chosen.contains(&subpath.anchors[k].id)
                        && chosen.contains(&subpath.anchors[(k + 1) % count].id)
                })
                .collect();
            (!starts.is_empty()).then_some((outline, starts))
        })
        .collect()
}

/// How many segments the selection divides: the selected segment, or every segment whose two end
/// nodes are both selected, on Bézier paths.
#[must_use]
pub fn divide_segment_count(paths: &[PathSnapshot], selection: &NodeSelection) -> usize {
    paths
        .iter()
        .filter(|path| path.curve_kind.is_bezier())
        .map(|path| {
            selected_segments(selection, path)
                .iter()
                .map(|(_, starts)| starts.len())
                .sum::<usize>()
        })
        .sum()
}

/// The rewrites that cut every selected segment into `parts` parts (clamped to
/// [`DIVIDE_PARTS_RANGE`]). Every old node keeps its id, so the kept ids stay in order; the new
/// nodes get ids from `minter`; the neighbours' handles are shortened (a Symmetric neighbour
/// becomes Asymmetric, as its handles no longer match).
#[must_use]
pub fn plan_divide(
    paths: &[PathSnapshot],
    selection: &NodeSelection,
    parts: usize,
    minter: &mut AnchorIdMinter,
) -> DividePlan {
    let parts = parts.clamp(DIVIDE_PARTS_RANGE.0, DIVIDE_PARTS_RANGE.1);
    let mut plan = DividePlan::default();
    for path in paths.iter().filter(|p| p.curve_kind.is_bezier()) {
        let outlines: Vec<_> = path.subpaths().collect();
        let mut edits = Vec::new();
        for (outline, starts) in selected_segments(selection, path) {
            let anchors = outlines[outline].anchors;
            let count = anchors.len();
            let mut result: Vec<NewAnchor> = anchors.to_vec();
            let mut inserts: Vec<(usize, Vec<NewAnchor>)> = Vec::new();
            for &k in &starts {
                let next = (k + 1) % count;
                let divided = divide_segment(
                    anchors[k].point,
                    anchors[k].handle_out,
                    anchors[next].handle_in,
                    anchors[next].point,
                    parts,
                );
                set_handle(&mut result[k], Some(divided.start_out), None);
                set_handle(&mut result[next], None, Some(divided.end_in));
                let added: Vec<NewAnchor> = divided
                    .nodes
                    .iter()
                    .map(|node| NewAnchor {
                        id: minter.mint(),
                        point: node.point,
                        handle_in: node.handle_in,
                        handle_out: node.handle_out,
                        kind: node.kind,
                    })
                    .collect();
                plan.new_nodes
                    .extend(added.iter().map(|node| (path.id, node.id)));
                inserts.push((k, added));
                plan.segments += 1;
            }
            // Later segments first, so earlier indices stay valid.
            for (k, added) in inserts.into_iter().rev() {
                for (offset, node) in added.into_iter().enumerate() {
                    result.insert(k + 1 + offset, node);
                }
            }
            edits.push(OutlineRewrite {
                outline: u32::try_from(outline).unwrap_or(u32::MAX),
                anchors: result,
            });
        }
        if !edits.is_empty() {
            plan.rewrites.push(PathRewrite {
                path: path.id,
                outlines: edits,
            });
        }
    }
    plan
}

/// Sets a handle of `anchor`; a Symmetric node whose handle changes becomes Asymmetric.
fn set_handle(anchor: &mut NewAnchor, out: Option<Vec2>, into: Option<Vec2>) {
    if let Some(out) = out {
        anchor.handle_out = out;
    }
    if let Some(into) = into {
        anchor.handle_in = into;
    }
    if anchor.kind == AnchorKind::Symmetric {
        anchor.kind = AnchorKind::Asymmetric;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::cast_precision_loss)]
mod tests {
    use curvyo_document_core::{Document, Point};

    use super::*;

    fn open_path(document: &Document, count: u64, closed: bool) -> NodeId {
        let anchors: Vec<NewAnchor> = (0..count)
            .map(|k| NewAnchor::corner(AnchorId::new(1, k + 1), Point::new(30.0 * k as f64, 0.0)))
            .collect();
        document.create_path(&anchors, closed)
    }

    fn selected(path: NodeId, ids: &[u64]) -> NodeSelection {
        let mut selection = NodeSelection::new();
        selection.select_nodes(ids.iter().map(|&k| (path, AnchorId::new(1, k))).collect());
        selection
    }

    /// AC 85: two selected segments with n = 3 add 4 nodes, ids minted, old ids kept in order.
    #[test]
    fn two_segments_with_three_parts_add_four_nodes() {
        let document = Document::new(1);
        let path = open_path(&document, 4, false);
        let paths = vec![document.path(path).unwrap()];
        let mut minter = AnchorIdMinter::new(2);
        let plan = plan_divide(&paths, &selected(path, &[1, 2, 3]), 3, &mut minter);
        assert_eq!((plan.segments, plan.new_nodes.len()), (2, 4));
        document
            .rewrite_outlines(&plan.rewrites, "insert_nodes")
            .unwrap();
        let after = document.path(path).unwrap();
        assert_eq!(after.anchors.len(), 8);
        let xs: Vec<f64> = after.anchors.iter().map(|a| a.point.x).collect();
        assert!(xs.windows(2).all(|w| w[0] < w[1]), "{xs:?}");
    }

    /// A selected segment, a lone node and a closed wrap.
    #[test]
    fn segment_selection_lone_node_and_closed_wrap() {
        let document = Document::new(1);
        let path = open_path(&document, 3, true);
        let paths = vec![document.path(path).unwrap()];
        let mut segment = NodeSelection::new();
        segment.select_segment(path, AnchorId::new(1, 1), AnchorId::new(1, 2));
        assert_eq!(divide_segment_count(&paths, &segment), 1);
        assert_eq!(divide_segment_count(&paths, &selected(path, &[2])), 0);
        assert_eq!(divide_segment_count(&paths, &selected(path, &[3, 1])), 1);
        assert_eq!(divide_segment_count(&paths, &selected(path, &[1, 2, 3])), 3);
    }

    /// A curve's neighbours get shorter handles and the divided outline keeps its length.
    #[test]
    fn neighbour_handles_shorten_on_a_curve() {
        let document = Document::new(1);
        let a = NewAnchor {
            handle_out: Vec2::new(0.0, 10.0),
            kind: AnchorKind::Symmetric,
            ..NewAnchor::corner(AnchorId::new(1, 1), Point::new(0.0, 0.0))
        };
        let b = NewAnchor {
            handle_in: Vec2::new(0.0, 10.0),
            ..NewAnchor::corner(AnchorId::new(1, 2), Point::new(30.0, 0.0))
        };
        let path = document.create_path(&[a, b], false);
        let paths = vec![document.path(path).unwrap()];
        let mut minter = AnchorIdMinter::new(2);
        let plan = plan_divide(&paths, &selected(path, &[1, 2]), 2, &mut minter);
        document
            .rewrite_outlines(&plan.rewrites, "insert_nodes")
            .unwrap();
        let after = document.path(path).unwrap();
        assert_eq!(after.anchors.len(), 3);
        assert!(after.anchors[0].handle_out.y < 10.0);
        assert_eq!(after.anchors[0].kind, AnchorKind::Asymmetric);
        assert_eq!(after.anchors[1].kind, AnchorKind::Asymmetric);
    }
}
