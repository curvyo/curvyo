//! A multi-pass Pocket's units in a CNC page's job (`specs/0161-cnc-output` criteria 152 to 154,
//! `adrs.md` CN57): each pass's tool as the page resolves it, the units cnc-core makes of them
//! (also with what moves no path held fixed, for the cut cache) and the job operations they run as.

use curvyo_cnc_core::{
    JobOperation, OperationSettings, Tool, grouped_order, pass_operations, pass_units,
};
use curvyo_document_core::NodeId;

use super::CncPage;

/// Where a job operation's moves come from in a multi-pass Pocket: its unit and its item (`None`
/// for every item).
pub(in crate::session) type UnitAt = (usize, Option<usize>);

impl CncPage {
    /// Every pass of the Pocket `s` with its tool as the page runs it (Typed, Tool, Material,
    /// Default, its typed step-down over them); empty for a one-pass Clear Pocket or another kind.
    pub(in crate::session) fn passes_of(
        &self,
        s: &OperationSettings,
    ) -> Vec<(OperationSettings, Tool)> {
        // A lone Edge radius pass runs as one too; a one-pass Clear Pocket as it always has.
        if s.passes.is_empty() && s.pass_kind == curvyo_cnc_core::PassKind::Clear {
            return Vec::new();
        }
        (0..=s.passes.len())
            .filter_map(|k| s.pass_settings(k))
            .map(|p| {
                let tool = self.operation_numbers(&p).tool;
                (p, tool)
            })
            .collect()
    }

    /// The units of the Pocket `s` (CN57, CN58); empty for a one-pass Pocket.
    pub(in crate::session) fn units_of(
        &self,
        s: &OperationSettings,
    ) -> Vec<(OperationSettings, Tool)> {
        let passes = self.passes_of(s);
        if passes.is_empty() {
            return Vec::new();
        }
        pass_units(&passes, s.depth)
    }
}

/// `units` with what moves no path held fixed (CN20, CN25): the feeds, the spindle speed, the
/// safe-range position, the pass's name and step-down, the tool's id, name, step-down and
/// material rows.
pub(in crate::session) fn cut_units(
    units: &[(OperationSettings, Tool)],
) -> Vec<(OperationSettings, Tool)> {
    units
        .iter()
        .map(|(s, t)| {
            let mut s = s.clone();
            s.feed = None;
            s.plunge = None;
            s.rpm = None;
            s.safe_range = None;
            s.pass_name = String::new();
            s.tool = String::new();
            s.step_down = None;
            let mut fixed = Tool::new_of(t.kind, "");
            fixed.diameter = t.diameter;
            fixed.angle = t.angle;
            fixed.tip = t.tip;
            (s, fixed)
        })
        .collect()
}

/// The job operations of a CNC page with what the views read of each.
#[derive(Default)]
pub(in crate::session) struct JobLists {
    /// The job operations in run order.
    pub(in crate::session) operations: Vec<JobOperation>,
    /// Each one's index in the page's list.
    pub(in crate::session) list_index: Vec<usize>,
    /// Each one's items' nodes.
    pub(in crate::session) item_nodes: Vec<Vec<Option<NodeId>>>,
    /// Each one's unit and item of a multi-pass Pocket.
    pub(in crate::session) unit_at: Vec<Option<UnitAt>>,
    /// Each one's pass name, "Pocket 1, Edge".
    pub(in crate::session) labels: Vec<Option<String>>,
}

impl JobLists {
    /// Adds list operation `list` named `name`, run whole, or, with `units`, as its units item by
    /// item (criterion 152), or one per unit with every item when grouped by tool.
    pub(in crate::session) fn push(
        &mut self,
        (list, name): (usize, &str),
        whole: JobOperation,
        nodes: Vec<Option<NodeId>>,
        units: &[(OperationSettings, Tool)],
        group: bool,
    ) {
        if units.is_empty() {
            self.operations.push(whole);
            self.list_index.push(list);
            self.item_nodes.push(nodes);
            self.unit_at.push(None);
            self.labels.push(None);
            return;
        }
        for p in pass_operations(&whole, units, group) {
            let pass = &p.operation.settings.pass_name;
            self.labels.push(Some(format!("{name}, {pass}")));
            self.operations.push(p.operation);
            self.list_index.push(list);
            self.item_nodes.push(p.item.map_or_else(
                || nodes.clone(),
                |i| nodes.get(i).copied().into_iter().collect(),
            ));
            self.unit_at.push(Some((p.unit, p.item)));
        }
    }

    /// Grouped by tool in the Tool order `stored`, never a pass before an earlier pass of its
    /// Pocket (criteria 73, 152, CN57).
    pub(in crate::session) fn group_by_tool(&mut self, stored: &[String]) {
        let keys: Vec<(usize, usize, &str)> = self
            .operations
            .iter()
            .zip(&self.list_index)
            .zip(&self.unit_at)
            .map(|((op, &list), unit)| (list, unit.map_or(0, |u| u.0), op.tool.id.as_str()))
            .collect();
        let order = grouped_order(&keys, stored);
        self.operations = order.iter().map(|&i| self.operations[i].clone()).collect();
        self.list_index = order.iter().map(|&i| self.list_index[i]).collect();
        self.item_nodes = order.iter().map(|&i| self.item_nodes[i].clone()).collect();
        self.unit_at = order.iter().map(|&i| self.unit_at[i]).collect();
        self.labels = order.iter().map(|&i| self.labels[i].clone()).collect();
    }
}

/// `items` keeping only the first of each `key`: a multi-pass Pocket's units name their list
/// operation once.
pub(in crate::session) fn first_each<T>(items: Vec<T>, key: impl Fn(&T) -> usize) -> Vec<T> {
    let mut seen = Vec::new();
    items
        .into_iter()
        .filter(|item| {
            let k = key(item);
            let new = !seen.contains(&k);
            seen.push(k);
            new
        })
        .collect()
}
