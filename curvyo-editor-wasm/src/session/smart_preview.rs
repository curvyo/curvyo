//! The preview slot of the Smart simplify bar: it builds one removal order per path in frames,
//! replays a prefix of it for every amount and writes nothing until Apply
//! (`specs/0172-node-edit-overhaul` criteria 61 to 65, 71 to 73, 76 to 78; ADR 0110 decisions 4, 8, 9).

use std::ops::Range;

use curvyo_document_core::{DocumentVersion, NodeId, ViewTransform};
use curvyo_geometry_core::{
    Progress, ReductionJob, ReductionOptions, ReductionOrder, SimplifyOutline,
};
use curvyo_render_core::{DrawList, PreviewAnchor};
use curvyo_ui_core::{ReducePlan, SimplifyInput, amount_for_nodes, floor_nodes, removals_for};

use super::{Session, Tool};

/// The amount a bar opens with, percent (`0172` criterion 61).
pub const DEFAULT_SMART_PERCENT: f64 = 30.0;
/// The corner angle range of the field, degrees.
pub const SMART_CORNER_RANGE: (f64, f64) = (5.0, 90.0);
/// Work units one step call may spend (about 8 ms of thread CPU time, see the CPU-time test); a
/// unit is a sample of a stretch.
pub const SMART_STEP_UNITS: usize = 40_000;

/// An open Smart simplify preview.
pub(super) struct SmartPreview {
    tool: Tool,
    selection: Vec<NodeId>,
    version: DocumentVersion,
    input: SimplifyInput,
    groups: Vec<Range<usize>>,
    keep_corners: bool,
    corner_degrees: f64,
    /// The amount in percent; with one path it is the exact one of a whole node count.
    percent: f64,
    /// The orders built so far, one per path in order.
    orders: Vec<ReductionOrder>,
    job: Option<ReductionJob>,
    plan: Option<ReducePlan>,
    drawn: Vec<(Vec<PreviewAnchor>, bool)>,
}

/// What the bar shows: independent facts the bar reads one by one.
#[derive(Debug, Clone, PartialEq, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct SmartState {
    /// The bar is open.
    pub open: bool,
    /// The orders are still being built ("Working...", Apply waits).
    pub working: bool,
    /// The amount in percent.
    pub amount_percent: f64,
    /// Keep corners is on.
    pub keep_corners: bool,
    /// The corner angle in degrees.
    pub corner_degrees: f64,
    /// Nodes before.
    pub nodes_before: usize,
    /// Nodes after.
    pub nodes_after: usize,
    /// The largest deviation, millimetres.
    pub max_deviation_mm: f64,
    /// Nodes left at the highest reachable amount.
    pub reachable_nodes: usize,
    /// Nodes left if every path went down to its floor.
    pub floor_nodes: usize,
    /// Protected corners the amount removes.
    pub corners_removed: usize,
    /// Keep corners is on and every node that could go is a corner.
    pub only_corners: bool,
    /// One path is selected: the Nodes field takes input.
    pub single_path: bool,
    /// No path has a node to spare (fewer than 4 nodes).
    pub too_few: bool,
    /// Paths that lose no node.
    pub unchanged: usize,
    /// Locked paths skipped.
    pub locked: usize,
    /// Hidden paths skipped.
    pub hidden: usize,
    /// Members that are not plain paths.
    pub not_paths: usize,
}

/// What Apply did.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SmartApplied {
    /// One commit was written.
    pub applied: bool,
    /// Protected corners that had to go.
    pub corners_removed: usize,
    /// Paths that lose no node.
    pub unchanged: usize,
    /// Locked paths skipped.
    pub locked: usize,
    /// Hidden paths skipped.
    pub hidden: usize,
    /// Members that are not plain paths.
    pub not_paths: usize,
}

impl SmartPreview {
    /// Whether the preview was built for this tool and selection.
    pub(super) fn is_for(&self, tool: Tool, selection: &[NodeId]) -> bool {
        self.tool == tool && self.selection == selection
    }

    fn options(&self) -> ReductionOptions {
        ReductionOptions {
            corner_degrees: self.corner_degrees,
            keep_corners: self.keep_corners,
        }
    }

    /// Starts the orders over (new settings).
    fn restart(&mut self) {
        self.orders.clear();
        self.job = None;
        self.plan = None;
        self.drawn.clear();
    }

    fn building(&self) -> bool {
        self.orders.len() < self.groups.len()
    }

    fn path_nodes(&self, group: &Range<usize>) -> usize {
        self.input.outlines[group.clone()]
            .iter()
            .map(|o| o.anchors.len())
            .sum()
    }

    /// The snapped amount: with one path the exact percent of a whole node count.
    fn snap(&mut self) {
        self.percent = self.percent.clamp(0.0, 100.0);
        if let [group] = self.groups.as_slice() {
            let nodes = self.path_nodes(group);
            let reach = self.orders.first().map_or(nodes, ReductionOrder::len);
            let k = removals_for(nodes, self.percent, reach);
            self.percent = amount_for_nodes(nodes, nodes - k);
        }
    }

    /// Replays the prefix of every order for the amount.
    fn replay(&mut self, session: &mut Session) {
        self.snap();
        let plan = self
            .input
            .reduce_plan(&self.orders, self.percent, &mut session.minter);
        self.drawn.clone_from(&plan.plan.drawn);
        self.plan = Some(plan);
    }
}

impl Session {
    /// Opens the Smart simplify bar over the selected paths; `false` (nothing opens) with no path
    /// in the selection or outside the Node and Select tools.
    pub fn smart_open(&mut self) -> bool {
        self.path_preview_close();
        if !matches!(self.tool, Tool::Node | Tool::Select) || self.centre_lines_is_open() {
            return false;
        }
        let nodes = self.node.selection().node_pairs().to_vec();
        let input = SimplifyInput::collect(&self.document, self.selection.ids(), &nodes);
        if input.is_empty() {
            return false;
        }
        let groups = input.path_groups();
        let memory = self.bar_memory.clone();
        // A remembered node count applies to one path only; with several the percent it meant.
        let percent = match (memory.smart_nodes, groups.as_slice()) {
            (Some(nodes), [group]) => {
                let total: usize = input.outlines[group.clone()]
                    .iter()
                    .map(|o| o.anchors.len())
                    .sum();
                amount_for_nodes(total, nodes.min(total))
            }
            _ => memory.smart_percent,
        };
        let preview = SmartPreview {
            tool: self.tool,
            selection: self.selection.ids().to_vec(),
            version: self.document.version(),
            input,
            groups,
            keep_corners: memory.smart_keep_corners,
            corner_degrees: memory.smart_corner_degrees,
            percent,
            orders: Vec::new(),
            job: None,
            plan: None,
            drawn: Vec::new(),
        };
        self.smart = Some(preview);
        true
    }

    /// Whether the bar is open (after dropping a preview the selection or tool moved away from).
    pub fn smart_is_open(&mut self) -> bool {
        self.simplify_validate();
        self.smart.is_some()
    }

    /// Cancel, Escape or closing the bar: the preview goes, nothing is written.
    pub fn smart_cancel(&mut self) {
        self.smart = None;
    }

    /// Sets the amount in percent (0 to 100); the plan is replayed from the order at once.
    pub fn smart_set_amount(&mut self, percent: f64) {
        self.simplify_validate();
        if let Some(mut preview) = self.smart.take() {
            if percent.is_finite() {
                preview.percent = percent;
                if !preview.building() {
                    preview.replay(self);
                }
                self.bar_memory.smart_percent = preview.percent;
                self.bar_memory.smart_nodes = None;
            }
            self.smart = Some(preview);
        }
    }

    /// Sets the node count to leave (one path only); the amount follows.
    pub fn smart_set_nodes(&mut self, nodes: usize) {
        self.simplify_validate();
        if let Some(mut preview) = self.smart.take() {
            if let [group] = preview.groups.as_slice() {
                let total = preview.path_nodes(group);
                preview.percent = amount_for_nodes(total, nodes.min(total));
                if !preview.building() {
                    preview.replay(self);
                }
                self.bar_memory.smart_percent = preview.percent;
                self.bar_memory.smart_nodes = Some(nodes.min(total));
            }
            self.smart = Some(preview);
        }
    }

    /// Sets Keep corners and the corner angle (5 to 90); the orders are built again.
    pub fn smart_set_corners(&mut self, keep: bool, degrees: f64) {
        self.simplify_validate();
        if let Some(preview) = self.smart.as_mut()
            && degrees.is_finite()
        {
            preview.keep_corners = keep;
            preview.corner_degrees = degrees.clamp(SMART_CORNER_RANGE.0, SMART_CORNER_RANGE.1);
            preview.restart();
            self.bar_memory.smart_keep_corners = keep;
            self.bar_memory.smart_corner_degrees = preview.corner_degrees;
        }
    }

    /// Runs one budget of the order job; `true` while more is left. Call once per animation frame.
    pub fn smart_step(&mut self) -> bool {
        self.simplify_validate();
        let Some(mut preview) = self.smart.take() else {
            return false;
        };
        if preview.building() {
            if preview.job.is_none() {
                let group = preview.groups[preview.orders.len()].clone();
                let outlines: Vec<SimplifyOutline> = preview.input.outlines[group].to_vec();
                preview.job = Some(ReductionJob::new(outlines, preview.options()));
            }
            if let Some(job) = preview.job.as_mut()
                && job.step(SMART_STEP_UNITS) == Progress::Done
                && let Some(job) = preview.job.take()
            {
                preview.orders.push(job.finish().unwrap_or_default());
            }
        } else if preview.plan.is_none() {
            preview.replay(self);
        }
        let more = preview.building() || preview.plan.is_none();
        self.smart = Some(preview);
        more
    }

    /// What the bar shows now.
    pub fn smart_state(&mut self) -> SmartState {
        self.simplify_validate();
        let Some(preview) = &self.smart else {
            return SmartState::default();
        };
        let reduce = preview.plan.clone().unwrap_or_default();
        let nodes: usize = preview.input.outlines.iter().map(|o| o.anchors.len()).sum();
        let floors: usize = preview
            .input
            .outlines
            .iter()
            .map(|o| floor_nodes(o.anchors.len(), o.closed))
            .sum();
        SmartState {
            open: true,
            working: preview.building() || preview.plan.is_none(),
            amount_percent: preview.percent,
            keep_corners: preview.keep_corners,
            corner_degrees: preview.corner_degrees,
            nodes_before: reduce.plan.nodes_before,
            nodes_after: reduce.plan.nodes_after,
            max_deviation_mm: reduce.plan.max_deviation_mm,
            reachable_nodes: reduce.reachable_nodes,
            floor_nodes: floors,
            corners_removed: reduce.corners_removed,
            only_corners: reduce.only_corners,
            single_path: preview.groups.len() == 1,
            too_few: nodes == floors,
            unchanged: reduce.plan.unchanged,
            locked: preview.input.locked,
            hidden: preview.input.hidden,
            not_paths: preview.input.not_paths,
        }
    }

    /// Writes the held rewrites as one step "Smart simplify" and closes the bar. While the order
    /// is built it does nothing; when the document moved on since the preview was built it builds
    /// the preview again and writes nothing.
    pub fn smart_apply(&mut self) -> SmartApplied {
        self.simplify_validate();
        let Some(preview) = self.smart.as_ref() else {
            return SmartApplied::default();
        };
        if preview.building() || preview.plan.is_none() {
            return SmartApplied::default();
        }
        if preview.version != self.document.version() {
            let (tool, selection) = (preview.tool, preview.selection.clone());
            let (percent, keep, degrees) = (
                preview.percent,
                preview.keep_corners,
                preview.corner_degrees,
            );
            if self.smart_open()
                && let Some(rebuilt) = self.smart.as_mut()
            {
                rebuilt.tool = tool;
                rebuilt.selection = selection;
                rebuilt.percent = percent;
                rebuilt.keep_corners = keep;
                rebuilt.corner_degrees = degrees;
            }
            return SmartApplied::default();
        }
        let Some(preview) = self.smart.take() else {
            return SmartApplied::default();
        };
        let reduce = preview.plan.unwrap_or_default();
        let mut outcome = SmartApplied {
            applied: false,
            corners_removed: reduce.corners_removed,
            unchanged: reduce.plan.unchanged,
            locked: preview.input.locked,
            hidden: preview.input.hidden,
            not_paths: preview.input.not_paths,
        };
        if reduce.plan.rewrites.is_empty() {
            return outcome;
        }
        let rewrites = reduce.plan.rewrites;
        outcome.applied = self.recording(|this| {
            let written = this
                .document
                .rewrite_outlines(&rewrites, "smart_simplify")
                .is_ok();
            if written {
                // The surviving nodes keep their ids, but the selection of nodes goes.
                this.node.clear_selection();
            }
            written
        });
        outcome
    }

    /// The new outlines of the preview (the black old ones are the artwork itself) and their
    /// node squares.
    pub(super) fn smart_draw_into(&self, view: ViewTransform, list: &mut DrawList) {
        if let Some(preview) = &self.smart
            && !preview.drawn.is_empty()
        {
            list.extend(curvyo_render_core::build_node_reduction_preview(
                &preview.drawn,
                view,
            ));
        }
    }
}
