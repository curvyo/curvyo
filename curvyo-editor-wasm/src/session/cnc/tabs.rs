//! The tabs of a CNC Profile's items (`specs/0161-cnc-output` criteria 51 and 59, `adrs.md` CN17,
//! CN19): each item's `tabs.<key>` register read through the shared codec with the mill's tab
//! width, by the key of the member the item is assigned through, and the selected items'
//! outlines with the tabs the job lifts over, for the handles.

use std::collections::BTreeMap;

use curvyo_cnc_core::{OpKind, OwnMillTabs, ProfileTabs, TabWidth, outline_spans};
use curvyo_document_core::NodeId;
use curvyo_document_core::own_tabs::{LeafTabs, below_target, outline_ref};
use curvyo_laser_core::job::LeafGeometry;

use super::super::Session;
use super::super::operations::family_effects::family_members;
use super::super::operations::index::IndexedLeaf;
use super::super::operations::tab_outlines::{FamilyWidth, MAX_OUTLINES, TabOutline};
use super::CncPage;

/// The mill's tab width as stored: 1 to 50 mm.
pub(in crate::session) fn width_of_mm(mm: f64) -> Option<TabWidth> {
    TabWidth::new(mm)
}

/// The member of `members` the leaf is assigned through: the nearest key of its chain.
pub(in crate::session) fn target_of<'a>(
    leaf: &'a IndexedLeaf,
    members: &[Vec<NodeId>],
) -> Option<&'a Vec<NodeId>> {
    leaf.chain.iter().find(|key| members.contains(key))
}

/// The own tabs `leaf` with `geometry` runs with in an operation of `members` whose registers
/// are `records` (by member key text); a damaged register is [`LeafTabs::Damaged`].
pub(in crate::session) fn own_tabs_of(
    leaf: &IndexedLeaf,
    members: &[Vec<NodeId>],
    records: &BTreeMap<String, serde_json::Value>,
    geometry: &LeafGeometry,
) -> OwnMillTabs {
    let Some(target) = target_of(leaf, members) else {
        return LeafTabs::Operation;
    };
    let key = curvyo_document_core::member_key_text(target);
    let below: Vec<String> = below_target(&leaf.chain, target)
        .into_iter()
        .map(|node| curvyo_document_core::member_key_text(&[node]))
        .collect();
    let count = u32::try_from(super::job::outlines_of(geometry).len()).unwrap_or(u32::MAX);
    let outlines: Vec<u32> = (0..count).collect();
    LeafTabs::of(records.get(&key), &below, &outlines, width_of_mm)
}

impl Session {
    /// The outlines of the selected items of `page` with their tabs, in the Profile `only` or
    /// each in its first Profile of the list (the job's order), at most [`MAX_OUTLINES`]; two
    /// tabs keep twice the tool's diameter between them on the outline, so the tool mills one
    /// diameter between their lifts (criterion 51, CN19).
    pub(in crate::session) fn cnc_tab_outlines(
        &self,
        page: &CncPage,
        only: Option<NodeId>,
    ) -> Vec<TabOutline> {
        let selected = self.selection.ids();
        if selected.is_empty() {
            return Vec::new();
        }
        let Some(manufacturing) = self.document.manufacturing(page.id) else {
            return Vec::new();
        };
        let is_selected = |node: NodeId| {
            selected.contains(&node)
                || self
                    .document
                    .node_chain(node)
                    .iter()
                    .any(|id| selected.contains(id))
        };
        let leaves = self.output_leaves(&manufacturing);
        let chosen: Vec<usize> = (0..leaves.len())
            .filter(|&i| super::super::output::select_id(&leaves[i]).is_some_and(is_selected))
            .collect();
        if chosen.is_empty() {
            return Vec::new();
        }
        let geometry = self.leaf_geometries(&manufacturing, &leaves);
        let members = family_members(&page.operations, &leaves);
        let mut out = Vec::new();
        let mut taken: Vec<usize> = Vec::new();
        for (op, held) in page.operations.iter().zip(&members) {
            // As on a laser page, only a Profile with Output on shows handles.
            if CncPage::kind_of(op) != Some(OpKind::Profile)
                || !op.output
                || only.is_some_and(|id| id != op.id)
            {
                continue;
            }
            let (settings, _) = page.settings_of(op);
            let diameter = page.tool(&settings.tool).diameter.get();
            let tabs = ProfileTabs {
                count: settings.tab_count,
                width: settings.tab_width,
                skip_inner: settings.tab_skip_inner,
            };
            let records = self.document.operation_tabs(op.id).unwrap_or_default();
            for &index in held {
                if !chosen.contains(&index) || taken.contains(&index) {
                    continue;
                }
                let (leaf, Some(g)) = (&leaves[index], geometry[index].as_ref()) else {
                    continue;
                };
                let Some(target) = target_of(leaf, &op.members) else {
                    continue;
                };
                let own = own_tabs_of(leaf, &op.members, &records, g);
                if matches!(own, LeafTabs::Damaged) {
                    continue;
                }
                if only.is_none() {
                    taken.push(index);
                }
                out.extend(leaf_outlines(
                    page,
                    op.id,
                    (leaf, target, g),
                    &own,
                    (&tabs, diameter),
                ));
                if out.len() >= MAX_OUTLINES {
                    out.truncate(MAX_OUTLINES);
                    return out;
                }
            }
        }
        out
    }
}

/// The tab outlines of one Profile `op`'s `leaf` (assigned through `target`, with `geometry`)
/// with its own tabs `own`, the operation's `tabs` and the tool's `diameter` in mm.
fn leaf_outlines(
    page: &CncPage,
    op: NodeId,
    (leaf, target, geometry): (&IndexedLeaf, &[NodeId], &LeafGeometry),
    own: &OwnMillTabs,
    (tabs, diameter): (&ProfileTabs, f64),
) -> Vec<TabOutline> {
    let key = curvyo_document_core::member_key_text(target);
    let below: Vec<String> = below_target(&leaf.chain, target)
        .into_iter()
        .map(|node| curvyo_document_core::member_key_text(&[node]))
        .collect();
    let outlines = super::job::outlines_of(geometry);
    (0_u32..)
        .zip(outline_spans(&outlines, tabs, own, diameter))
        .map(|(i, (measured, spans))| {
            let widths = own.own(i).map_or_else(
                || vec![None; spans.len()],
                |list| {
                    list.iter()
                        .map(|t| t.width.map(FamilyWidth::Mill))
                        .collect()
                },
            );
            TabOutline {
                op,
                key: key.clone(),
                reference: outline_ref(&below, i),
                measured,
                spans,
                widths,
                own: !matches!(own, LeafTabs::Operation),
                width: FamilyWidth::Mill(tabs.width),
                // Each lift is Width + D on the tool path: 2 D between two tabs leaves D milled.
                min_piece: 2.0 * diameter * 1000.0,
                origin: page.page.origin,
                laser: None,
            }
        })
        .collect()
}
