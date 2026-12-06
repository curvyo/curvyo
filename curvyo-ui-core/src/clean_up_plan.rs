//! What Clean up does to a selection: the node rewrites and the removal of stray outlines and
//! objects, with the counts of what was skipped (`specs/0172-node-edit-overhaul` criteria 87,
//! 88, ADR note N15). The walk and the skip rules are those of Remove small paths.

use std::collections::HashSet;

use curvyo_document_core::{
    Document, NewAnchor, NodeId, ObjectSnapshot, OutlineRewrite, PathRewrite, SmallPathRemoval,
};
use curvyo_geometry_core::{OutlineCleanup, clean_outline};

use crate::reverse_plan::inert;

/// The writes of one Clean up press and what it left out.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CleanUpPlan {
    /// Node merges, for `Document::clean_up_paths`.
    pub rewrites: Vec<PathRewrite>,
    /// Stray outlines and objects, for `Document::clean_up_paths`.
    pub removal: SmallPathRemoval,
    /// Objects skipped because they or a holder are locked.
    pub locked: usize,
    /// Objects skipped because they or a holder are hidden.
    pub hidden: usize,
}

impl CleanUpPlan {
    /// Whether there is nothing to write ("Nothing to clean up.").
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rewrites.is_empty()
            && self.removal.objects.is_empty()
            && self.removal.outlines.is_empty()
    }
}

/// Whether the selection holds anything Clean up could look at: a Bézier path at any depth.
#[must_use]
pub fn clean_up_applies(document: &Document, selected: &[NodeId]) -> bool {
    selected.iter().any(|&id| {
        document.leaves_of(id).into_iter().any(|leaf| {
            matches!(document.object(leaf), Some(ObjectSnapshot::Path(path)) if path.curve_kind.is_bezier())
        })
    })
}

/// Cleans every Bézier path of `selected` (groups searched at any depth; locked and hidden
/// objects counted and left alone).
#[must_use]
pub fn plan_clean_up(document: &Document, selected: &[NodeId]) -> CleanUpPlan {
    let mut plan = CleanUpPlan::default();
    let mut seen: HashSet<NodeId> = HashSet::new();
    for &id in selected {
        for leaf in document.leaves_of(id) {
            if !seen.insert(leaf) {
                continue;
            }
            let (locked, hidden) = inert(document, leaf);
            if locked {
                plan.locked += 1;
                continue;
            }
            if hidden {
                plan.hidden += 1;
                continue;
            }
            if document.is_generated(leaf) || document.guide_marking(&[leaf]).all_guides() {
                continue;
            }
            let Some(ObjectSnapshot::Path(path)) = document.object(leaf) else {
                continue;
            };
            if !path.curve_kind.is_bezier() {
                continue;
            }
            clean_path(&path, &mut plan);
        }
    }
    plan
}

/// The rewrites and removals of one path.
fn clean_path(path: &curvyo_document_core::PathSnapshot, plan: &mut CleanUpPlan) {
    let mut edits = Vec::new();
    let mut strays: Vec<u32> = Vec::new();
    let mut count = 0;
    for (index, outline) in path.subpaths().enumerate() {
        count += 1;
        let number = u32::try_from(index).unwrap_or(u32::MAX);
        let triples: Vec<_> = outline
            .anchors
            .iter()
            .map(|a| (a.point, a.handle_in, a.handle_out))
            .collect();
        match clean_outline(&triples, outline.closed) {
            OutlineCleanup::Unchanged => {}
            OutlineCleanup::Stray => strays.push(number),
            OutlineCleanup::Merged(kept) => {
                let anchors: Vec<NewAnchor> = kept
                    .iter()
                    .map(|node| NewAnchor {
                        handle_in: node.handle_in,
                        handle_out: node.handle_out,
                        ..outline.anchors[node.index]
                    })
                    .collect();
                edits.push(OutlineRewrite {
                    outline: number,
                    anchors,
                });
            }
        }
    }
    if strays.len() == count {
        plan.removal.objects.push(path.id);
        return;
    }
    if !strays.is_empty() {
        plan.removal.outlines.push((path.id, strays));
    }
    if !edits.is_empty() {
        plan.rewrites.push(PathRewrite {
            path: path.id,
            outlines: edits,
        });
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::cast_possible_truncation)]
mod tests {
    use curvyo_document_core::{AnchorId, Point};

    use super::*;

    fn path(document: &Document, first: u64, xs: &[f64], closed: bool) -> NodeId {
        let anchors: Vec<NewAnchor> = xs
            .iter()
            .zip(first..)
            .map(|(&x, n)| NewAnchor::corner(AnchorId::new(1, n), Point::new(x, 0.0)))
            .collect();
        document.create_path(&anchors, closed)
    }

    fn apply(document: &Document, plan: &CleanUpPlan) {
        document
            .clean_up_paths(&plan.rewrites, &plan.removal)
            .unwrap();
    }

    /// AC 87: a duplicate node merges, a stray single-node path goes whole; a second plan on the
    /// result is empty and a second press makes no step.
    #[test]
    fn duplicates_and_strays_go_and_a_second_plan_is_empty() {
        let document = Document::new(1);
        let a = path(&document, 1, &[0.0, 10.0, 10.0, 20.0], false);
        let stray = path(&document, 20, &[5.0], false);
        let selected = [a, stray];
        assert!(clean_up_applies(&document, &selected));
        let plan = plan_clean_up(&document, &selected);
        assert_eq!(plan.removal.objects, vec![stray]);
        assert_eq!(plan.rewrites.len(), 1);
        apply(&document, &plan);
        assert_eq!(document.path(a).unwrap().anchors.len(), 3);
        assert!(document.path(stray).is_none());
        assert!(plan_clean_up(&document, &[a]).is_empty());
    }

    /// AC 87: locked and hidden objects are counted and left alone.
    #[test]
    fn locked_and_hidden_are_counted_and_skipped() {
        let document = Document::new(1);
        let a = path(&document, 1, &[0.0, 10.0, 10.0, 20.0], false);
        let b = path(&document, 20, &[0.0, 10.0, 10.0, 20.0], false);
        let c = path(&document, 40, &[0.0, 10.0, 10.0, 20.0], false);
        document.set_node_locked(&[a], true).unwrap();
        document.set_node_visible(&[b], false).unwrap();
        let plan = plan_clean_up(&document, &[a, b, c]);
        assert_eq!((plan.locked, plan.hidden), (1, 1));
        assert_eq!(plan.rewrites.len(), 1);
        assert_eq!(plan.rewrites[0].path, c);
    }
}
