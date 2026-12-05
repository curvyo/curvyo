//! What Simplify acts on and what it writes: the outlines of a selection, the counts of what is
//! skipped, and the rewrites its result becomes (`specs/0172-node-edit-overhaul` criteria 41-43).

use curvyo_document_core::{
    AnchorId, AnchorKind, Document, NewAnchor, NodeId, OutlineRewrite, PathRewrite,
};
use curvyo_geometry_core::{OutlineTriple, Simplified, SimplifyOutline};

use crate::anchor_id_minter::AnchorIdMinter;
use crate::reverse_plan::inert;

/// Where one geometry outline came from.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Target {
    path: NodeId,
    outline: u32,
    ids: Vec<AnchorId>,
}

/// The outlines to simplify and the counts of what was skipped; built from the document before
/// the geometry job runs, and turned into rewrites when it is done.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SimplifyInput {
    targets: Vec<Target>,
    /// The outlines for the geometry job, parallel to the targets.
    pub outlines: Vec<SimplifyOutline>,
    /// Paths skipped because they or a group holding them are locked.
    pub locked: usize,
    /// Paths skipped because they or a group holding them are hidden.
    pub hidden: usize,
    /// Members that are not plain paths (shapes, text, images, clones, code, generated, editable
    /// curves).
    pub not_paths: usize,
}

/// What a finished simplify comes to.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SimplifyPlan {
    /// For `Document::rewrite_outlines`.
    pub rewrites: Vec<PathRewrite>,
    /// Nodes in the outlines before.
    pub nodes_before: usize,
    /// Nodes in the outlines after (unchanged outlines count as they were).
    pub nodes_after: usize,
    /// The largest distance between an old and a new outline, millimetres.
    pub max_deviation_mm: f64,
    /// Paths that lose no node.
    pub unchanged: usize,
    /// The new outlines (changed ones only) as nodes with relative handles, and whether each is
    /// closed, for the preview.
    pub drawn: Vec<(Vec<OutlineTriple>, bool)>,
}

impl SimplifyInput {
    /// The outlines of the paths in `selected` (groups searched at any depth); with no object
    /// selected, the paths of `nodes` stand in for the selection.
    #[must_use]
    pub fn collect(document: &Document, selected: &[NodeId], nodes: &[(NodeId, AnchorId)]) -> Self {
        let mut leaves: Vec<NodeId> = selected
            .iter()
            .flat_map(|&id| document.leaves_of(id))
            .collect();
        if leaves.is_empty() {
            leaves = nodes.iter().map(|&(path, _)| path).collect();
        }
        let mut input = Self::default();
        let mut seen: Vec<NodeId> = Vec::new();
        for leaf in leaves {
            if seen.contains(&leaf) {
                continue;
            }
            seen.push(leaf);
            let Some(path) = document.path(leaf).filter(|p| p.curve_kind.is_bezier()) else {
                input.not_paths += 1;
                continue;
            };
            let (locked, hidden) = inert(document, leaf);
            if locked {
                input.locked += 1;
                continue;
            }
            if hidden {
                input.hidden += 1;
                continue;
            }
            for (index, outline) in path.subpaths().enumerate() {
                input.targets.push(Target {
                    path: leaf,
                    outline: u32::try_from(index).unwrap_or(u32::MAX),
                    ids: outline.anchors.iter().map(|a| a.id).collect(),
                });
                input.outlines.push(SimplifyOutline {
                    anchors: outline
                        .anchors
                        .iter()
                        .map(|a| (a.point, a.handle_in, a.handle_out))
                        .collect(),
                    closed: outline.closed,
                });
            }
        }
        input
    }

    /// The outlines of each path as a range of `outlines` (the outlines of one path are
    /// consecutive), in selection order.
    #[must_use]
    pub fn path_groups(&self) -> Vec<std::ops::Range<usize>> {
        let mut groups: Vec<std::ops::Range<usize>> = Vec::new();
        let mut last: Option<NodeId> = None;
        for (index, target) in self.targets.iter().enumerate() {
            if last == Some(target.path) {
                if let Some(group) = groups.last_mut() {
                    group.end = index + 1;
                }
            } else {
                groups.push(index..index + 1);
                last = Some(target.path);
            }
        }
        groups
    }

    /// Whether there is any outline to simplify.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.outlines.is_empty()
    }

    /// The rewrites for the geometry `results` (one per outline), minting ids for new nodes.
    #[must_use]
    pub fn plan(&self, results: &[Simplified], minter: &mut AnchorIdMinter) -> SimplifyPlan {
        let mut plan = SimplifyPlan::default();
        let mut changed_paths: Vec<NodeId> = Vec::new();
        let mut paths: Vec<NodeId> = Vec::new();
        for ((target, outline), result) in self.targets.iter().zip(&self.outlines).zip(results) {
            if !paths.contains(&target.path) {
                paths.push(target.path);
            }
            plan.nodes_before += outline.anchors.len();
            let Simplified::Nodes {
                nodes,
                deviation_mm,
            } = result
            else {
                plan.nodes_after += outline.anchors.len();
                continue;
            };
            plan.nodes_after += nodes.len();
            plan.max_deviation_mm = plan.max_deviation_mm.max(*deviation_mm);
            plan.drawn.push((
                nodes
                    .iter()
                    .map(|n| (n.point, n.handle_in, n.handle_out))
                    .collect(),
                outline.closed,
            ));
            let anchors: Vec<NewAnchor> = nodes
                .iter()
                .map(|node| NewAnchor {
                    id: node
                        .source
                        .and_then(|k| target.ids.get(k).copied())
                        .unwrap_or_else(|| minter.mint()),
                    point: node.point,
                    handle_in: node.handle_in,
                    handle_out: node.handle_out,
                    kind: if node.corner {
                        AnchorKind::Corner
                    } else {
                        AnchorKind::Asymmetric
                    },
                })
                .collect();
            let edit = OutlineRewrite {
                outline: target.outline,
                anchors,
            };
            if let Some(rewrite) = plan.rewrites.iter_mut().find(|r| r.path == target.path) {
                rewrite.outlines.push(edit);
            } else {
                plan.rewrites.push(PathRewrite {
                    path: target.path,
                    outlines: vec![edit],
                });
                changed_paths.push(target.path);
            }
        }
        plan.unchanged = paths.len() - changed_paths.len();
        plan
    }
}

#[cfg(test)]
#[allow(clippy::cast_precision_loss)]
mod tests {
    use curvyo_document_core::{Length, Point, RectBounds};
    use curvyo_geometry_core::{SimplifyOptions, Tolerance, simplify_outlines};

    use super::*;

    fn wavy(document: &Document, first: u64, closed: bool) -> NodeId {
        let anchors: Vec<NewAnchor> = (0..200)
            .map(|k| {
                NewAnchor::corner(
                    AnchorId::new(1, first + k),
                    Point::new(k as f64 * 0.1, (k as f64 * 0.1).sin()),
                )
            })
            .collect();
        document.create_path(&anchors, closed)
    }

    fn run(input: &SimplifyInput) -> SimplifyPlan {
        let options = SimplifyOptions {
            tolerance: Tolerance::from_mm(0.05),
            corner_degrees: 35.0,
        };
        let results = simplify_outlines(&input.outlines, options);
        input.plan(&results, &mut AnchorIdMinter::new(9))
    }

    /// AC 41, 42: a group's paths and a compound's outlines are walked, primitives and locked
    /// paths are counted and skipped.
    #[test]
    fn groups_compounds_primitives_and_locked_paths() {
        let document = Document::new(1);
        let (a, b) = (wavy(&document, 1000, false), wavy(&document, 2000, false));
        let rect = document.create_rect(RectBounds {
            origin: Point::new(0.0, 0.0),
            width: Length::from_mm(5.0),
            height: Length::from_mm(5.0),
        });
        let locked = wavy(&document, 3000, false);
        document.set_node_locked(&[locked], true).unwrap();
        let input = SimplifyInput::collect(&document, &[a, b, rect, locked], &[]);
        assert_eq!((input.not_paths, input.locked, input.hidden), (1, 1, 0));
        assert_eq!(input.outlines.len(), 2);
        let plan = run(&input);
        assert_eq!(plan.rewrites.len(), 2);
        assert!(plan.nodes_after < plan.nodes_before);
        assert!(plan.max_deviation_mm <= 0.05 + 1e-6);
        assert_eq!(plan.unchanged, 0);
        // the plan applies in one commit
        let before = document.own_steps().len();
        document
            .rewrite_outlines(&plan.rewrites, "simplify_paths")
            .unwrap();
        assert_eq!(document.own_steps().len(), before + 1);
        assert!(document.path(a).unwrap().anchors.len() < 200);
        assert_eq!(document.path(locked).unwrap().anchors.len(), 200);
    }

    #[test]
    fn a_path_that_cannot_lose_nodes_is_counted_unchanged() {
        let document = Document::new(1);
        let line = document.create_path(
            &[
                NewAnchor::corner(AnchorId::new(1, 1), Point::new(0.0, 0.0)),
                NewAnchor::corner(AnchorId::new(1, 2), Point::new(10.0, 0.0)),
            ],
            false,
        );
        let input = SimplifyInput::collect(&document, &[line], &[]);
        let plan = run(&input);
        assert_eq!(plan.rewrites, vec![]);
        assert_eq!(plan.unchanged, 1);
        assert_eq!((plan.nodes_before, plan.nodes_after), (2, 2));
    }
}
