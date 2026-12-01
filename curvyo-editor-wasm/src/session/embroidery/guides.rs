//! The guide lines of the active embroidery page's Guided operations (`specs/0160-embroidery`
//! criterion 82, `adrs.md` EM21, EM26): each area's guide by its groups or nearness, read once for
//! the stitch cache and the plan, with the items the two warn checks select.

use std::collections::HashMap;

use curvyo_document_core::NodeId;
use curvyo_embroidery_core::{ItemOutline, OpKind, assign_guides};

use super::super::Session;
use super::super::operations::family_effects::family_members;
use super::super::output::select_id;
use super::EmbroideryPage;

/// The guides of a page's Guided operations.
#[derive(Debug, Default)]
pub(in crate::session) struct Guides {
    /// The guide of each area, by operation and the area's node.
    pub(in crate::session) by_area: HashMap<(NodeId, NodeId), ItemOutline>,
    /// Per operation: its areas whose group holds several guide lines.
    pub(in crate::session) several: HashMap<NodeId, Vec<NodeId>>,
    /// Per operation: its areas without a guide line.
    pub(in crate::session) none: HashMap<NodeId, Vec<NodeId>>,
}

impl Session {
    /// The guides of `page`'s Guided operations, nothing when it has none.
    pub(in crate::session) fn embroidery_guides(&self, page: &EmbroideryPage) -> Guides {
        let mut out = Guides::default();
        let guided = |op: &curvyo_document_core::OperationSnapshot| {
            EmbroideryPage::kind_of(op) == Some(OpKind::Guided)
        };
        if !page.operations.iter().any(guided) {
            return out;
        }
        let Some(manufacturing) = self.document.manufacturing(page.id) else {
            return out;
        };
        let leaves = self.output_leaves(&manufacturing);
        let geometry = self.leaf_geometries(&manufacturing, &leaves);
        let members = family_members(&page.operations, &leaves);
        for (op, members) in page.operations.iter().zip(&members) {
            if !guided(op) {
                continue;
            }
            let (mut items, nodes) = self.embroidery_items(members, &leaves, &geometry);
            // The groups of each item from the nearest outward, numbered for the assignment.
            let mut groups: Vec<NodeId> = Vec::new();
            let chains: Vec<Vec<usize>> = items
                .iter()
                .map(|item| {
                    let leaf = &leaves[item.stacking as usize];
                    leaf.chain
                        .iter()
                        .skip(1)
                        .flatten()
                        .map(|g| {
                            groups.iter().position(|h| h == g).unwrap_or_else(|| {
                                groups.push(*g);
                                groups.len() - 1
                            })
                        })
                        .collect()
                })
                .collect();
            let checks = assign_guides(&mut items, &chains);
            let node = |i: usize| nodes.get(i).copied().flatten();
            for (item, at) in items.iter().zip(0..) {
                if let (Some(guide), Some(area)) = (&item.guide, node(at)) {
                    out.by_area.insert((op.id, area), guide.clone());
                }
            }
            out.several.insert(
                op.id,
                checks.several.iter().filter_map(|&i| node(i)).collect(),
            );
            out.none
                .insert(op.id, checks.none.iter().filter_map(|&i| node(i)).collect());
        }
        out
    }

    /// The guide of the area `leaf` in operation `op`, as `guides` assigned it.
    pub(in crate::session) fn guide_of(
        guides: &Guides,
        op: NodeId,
        leaf: &super::super::operations::index::IndexedLeaf,
    ) -> Option<ItemOutline> {
        select_id(leaf).and_then(|area| guides.by_area.get(&(op, area)).cloned())
    }
}
