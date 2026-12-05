//! What Reverse direction acts on: the paths and outlines of a selection, and what it skips
//! (`specs/0172-node-edit-overhaul` criteria 28, 31, 33).

use curvyo_document_core::{AnchorId, Document, NodeId};

/// The outlines to reverse and the counts of what was skipped.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReversePlan {
    /// For `Document::reverse_outlines`: each path with the outline numbers to reverse.
    pub targets: Vec<(NodeId, Vec<u32>)>,
    /// Paths skipped because they or a group holding them are locked.
    pub locked: usize,
    /// Paths skipped because they or a group holding them are hidden.
    pub hidden: usize,
    /// Members that are not plain paths (shapes, text, images, clones, editable curves).
    pub not_paths: usize,
}

/// `(locked, hidden)` of `id` or a node that holds it.
pub(crate) fn inert(document: &Document, id: NodeId) -> (bool, bool) {
    let (mut locked, mut hidden) = (false, false);
    let mut current = Some(id);
    let mut steps = 0;
    while let Some(node) = current {
        if let Some(registers) = document.node_registers(node) {
            locked |= registers.locked;
            hidden |= !registers.visible;
        }
        current = document.parent_node(node);
        steps += 1;
        if steps > 64 {
            break;
        }
    }
    (locked, hidden)
}

/// The plan for `selected` objects (groups searched at any depth). With `nodes` selected, a
/// compound path reverses only the outlines that hold one of them; otherwise every outline.
/// With no object selected the paths of `nodes` stand in for the selection.
#[must_use]
pub fn reverse_plan(
    document: &Document,
    selected: &[NodeId],
    nodes: &[(NodeId, AnchorId)],
) -> ReversePlan {
    let mut leaves: Vec<NodeId> = selected
        .iter()
        .flat_map(|&id| document.leaves_of(id))
        .collect();
    if leaves.is_empty() {
        leaves = nodes.iter().map(|&(path, _)| path).collect();
    }
    leaves.dedup();
    let mut plan = ReversePlan::default();
    let mut seen = Vec::new();
    for leaf in leaves {
        if seen.contains(&leaf) {
            continue;
        }
        seen.push(leaf);
        let Some(snapshot) = document.path(leaf).filter(|p| p.curve_kind.is_bezier()) else {
            plan.not_paths += 1;
            continue;
        };
        let (locked, hidden) = inert(document, leaf);
        if locked {
            plan.locked += 1;
            continue;
        }
        if hidden {
            plan.hidden += 1;
            continue;
        }
        let count = u32::try_from(snapshot.subpaths().count()).unwrap_or(u32::MAX);
        let held: Vec<u32> = (0..count)
            .filter(|&outline| {
                snapshot
                    .subpaths()
                    .nth(outline as usize)
                    .is_some_and(|sub| {
                        nodes.iter().any(|&(path, anchor)| {
                            path == leaf && sub.anchors.iter().any(|a| a.id == anchor)
                        })
                    })
            })
            .collect();
        let outlines = if snapshot.is_compound() && !held.is_empty() {
            held
        } else {
            (0..count).collect()
        };
        plan.targets.push((leaf, outlines));
    }
    plan
}

#[cfg(test)]
#[allow(clippy::cast_precision_loss)]
mod tests {
    use curvyo_document_core::{NewAnchor, Point};

    use super::*;

    fn line(document: &Document, base: u64) -> NodeId {
        document.create_path(
            &[
                NewAnchor::corner(AnchorId::new(1, base), Point::new(0.0, 0.0)),
                NewAnchor::corner(AnchorId::new(1, base + 1), Point::new(10.0, 0.0)),
            ],
            false,
        )
    }

    #[test]
    fn paths_are_planned_and_locked_ones_are_counted() {
        let document = Document::new(1);
        let (a, b) = (line(&document, 1), line(&document, 10));
        document.set_node_locked(&[b], true).unwrap();
        let plan = reverse_plan(&document, &[a, b], &[]);
        assert_eq!(plan.targets, vec![(a, vec![0])]);
        assert_eq!((plan.locked, plan.hidden, plan.not_paths), (1, 0, 0));
    }

    #[test]
    fn primitives_alone_give_no_target() {
        let document = Document::new(1);
        let rect = document.create_rect(curvyo_document_core::RectBounds {
            origin: Point::new(0.0, 0.0),
            width: curvyo_document_core::Length::from_mm(5.0),
            height: curvyo_document_core::Length::from_mm(5.0),
        });
        let plan = reverse_plan(&document, &[rect], &[]);
        assert_eq!(plan.targets, vec![]);
        assert_eq!(plan.not_paths, 1);
    }

    #[test]
    fn selected_nodes_restrict_a_compound_path_to_their_outlines() {
        let document = Document::new(1);
        let base = line(&document, 90);
        let square = |first: u64| {
            (
                (0..4)
                    .map(|k| {
                        NewAnchor::corner(AnchorId::new(1, first + k), Point::new(k as f64, 0.0))
                    })
                    .collect::<Vec<_>>(),
                true,
            )
        };
        let path = document
            .replace_with_path(&[base], base, &[square(10), square(20)], "c")
            .unwrap();
        let hole_node = (path, AnchorId::new(1, 21));
        assert_eq!(
            reverse_plan(&document, &[path], &[hole_node]).targets,
            vec![(path, vec![1])]
        );
        assert_eq!(
            reverse_plan(&document, &[path], &[]).targets,
            vec![(path, vec![0, 1])]
        );
    }
}
