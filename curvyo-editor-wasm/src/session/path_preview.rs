//! The preview slot of the Node tool's operation bars: Simplify holds its job, tolerance and the
//! rewrites it would commit, and writes nothing until Apply (`specs/0172-node-edit-overhaul`
//! criteria 34 to 46, 59, 78; ADR 0110 decision 8).

use curvyo_document_core::{DocumentVersion, NodeId, ViewTransform};
use curvyo_geometry_core::{
    DEFAULT_CORNER_DEGREES, Progress, SimplifyJob, SimplifyOptions, Tolerance,
};
use curvyo_render_core::{DrawList, PreviewAnchor};
use curvyo_ui_core::{SimplifyInput, SimplifyPlan};

use super::{Session, Tool};

/// The Simplify tolerance a bar opens with, millimetres (`0172` criterion 35).
pub const DEFAULT_SIMPLIFY_MM: f64 = 0.1;
/// The smallest and the largest tolerance, millimetres.
pub const SIMPLIFY_RANGE_MM: (f64, f64) = (0.001, 10.0);
/// Source segments one step call may spend (about 8 ms of thread CPU time, see the CPU-time test).
pub const STEP_BUDGET_SEGMENTS: usize = 2000;

/// An open Simplify preview.
pub(super) struct PathPreview {
    tool: Tool,
    selection: Vec<NodeId>,
    version: DocumentVersion,
    input: SimplifyInput,
    tolerance_mm: f64,
    job: Option<SimplifyJob>,
    /// The finished job's result, waiting to become the plan.
    results: Option<(
        Vec<curvyo_geometry_core::Simplified>,
        Vec<curvyo_geometry_core::UnchangedReason>,
    )>,
    plan: Option<SimplifyPlan>,
    /// The new outlines to draw, with their closed flag.
    drawn: Vec<(Vec<PreviewAnchor>, bool)>,
}

/// What the bar shows.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SimplifyState {
    /// The bar is open.
    pub open: bool,
    /// The job is still running ("Working...", Apply waits).
    pub working: bool,
    /// The tolerance in millimetres.
    pub tolerance_mm: f64,
    /// Nodes before.
    pub nodes_before: usize,
    /// Nodes after.
    pub nodes_after: usize,
    /// The largest deviation, millimetres.
    pub max_deviation_mm: f64,
    /// Paths that lose no node.
    pub unchanged: usize,
    /// Of those, kept because the area would change.
    pub unchanged_area: usize,
    /// Of those, kept because the result would cross itself.
    pub unchanged_crossing: usize,
    /// Locked paths skipped.
    pub locked: usize,
    /// Hidden paths skipped.
    pub hidden: usize,
    /// Members that are not plain paths.
    pub not_paths: usize,
}

/// What Apply did.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SimplifyApplied {
    /// One commit was written.
    pub applied: bool,
    /// Paths that lose no node.
    pub unchanged: usize,
    /// Locked paths skipped.
    pub locked: usize,
    /// Hidden paths skipped.
    pub hidden: usize,
    /// Members that are not plain paths.
    pub not_paths: usize,
}

impl PathPreview {
    fn restart(&mut self) {
        let tolerance = self
            .tolerance_mm
            .clamp(SIMPLIFY_RANGE_MM.0, SIMPLIFY_RANGE_MM.1);
        self.tolerance_mm = tolerance;
        self.job = Some(SimplifyJob::new(
            self.input.outlines.clone(),
            SimplifyOptions {
                tolerance: Tolerance::from_mm(tolerance),
                corner_degrees: DEFAULT_CORNER_DEGREES,
            },
        ));
        self.plan = None;
        self.results = None;
        self.drawn.clear();
    }
}

impl Session {
    /// The keys of an open operation bar: Escape closes it with nothing written, Enter on the canvas asks the host to apply it, the arrows and
    /// Delete do nothing (`0172` criterion 78); Undo and Redo reach the history key (it closes
    /// the bar), the rest is the table's.
    pub(super) fn path_preview_key(
        &mut self,
        input: &super::keys::KeyInput<'_>,
    ) -> Option<super::KeyOutcome> {
        self.simplify_validate();
        if !self.path_preview_held() {
            return None;
        }
        match input.key {
            "Escape" => {
                self.path_preview_close();
                Some(super::KeyOutcome::Consumed)
            }
            // Enter on the canvas applies; in a field or on a button the DOM keeps its own press.
            "Enter" if !input.dom_blocked => Some(super::KeyOutcome::ApplyBar),
            "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown" | "Delete" | "Backspace" => {
                Some(super::KeyOutcome::Consumed)
            }
            _ => None,
        }
    }

    /// Opens the Simplify bar over the selected paths; `false` (nothing opens) with no path in
    /// the selection or outside the Node and Select tools.
    pub fn simplify_open(&mut self) -> bool {
        self.path_preview_close();
        if !matches!(self.tool, Tool::Node | Tool::Select) || self.centre_lines_is_open() {
            return false;
        }
        let nodes = self.node.selection().node_pairs().to_vec();
        let input = SimplifyInput::collect(&self.document, self.selection.ids(), &nodes);
        if input.is_empty() {
            return false;
        }
        let mut preview = PathPreview {
            tool: self.tool,
            selection: self.selection.ids().to_vec(),
            version: self.document.version(),
            input,
            tolerance_mm: self.bar_memory.simplify_mm,
            job: None,
            results: None,
            plan: None,
            drawn: Vec::new(),
        };
        preview.restart();
        self.simplify = Some(preview);
        true
    }

    /// Whether the Simplify bar is open (after dropping a preview the selection or tool moved
    /// away from).
    pub fn simplify_is_open(&mut self) -> bool {
        self.simplify_validate();
        self.simplify.is_some()
    }

    /// Whether any preview is held, without validating.
    pub(super) fn path_preview_held(&self) -> bool {
        self.simplify.is_some()
            || self.small_paths.is_some()
            || self.smart.is_some()
            || self.corner_round.is_some()
    }

    /// Drops whichever preview is held; nothing is written.
    pub(super) fn path_preview_close(&mut self) {
        self.simplify = None;
        self.small_paths = None;
        self.smart = None;
        self.corner_round = None;
    }

    /// Drops the preview when the tool or the selection is no longer the one it was built for.
    pub(super) fn simplify_validate(&mut self) {
        let stale = self
            .simplify
            .as_ref()
            .is_some_and(|p| p.tool != self.tool || p.selection != self.selection.ids());
        if stale {
            self.simplify = None;
        }
        if self
            .smart
            .as_ref()
            .is_some_and(|p| !p.is_for(self.tool, self.selection.ids()))
        {
            self.smart = None;
        }
        if self
            .small_paths
            .as_ref()
            .is_some_and(|p| !p.is_for(self.tool, self.selection.ids()))
        {
            self.small_paths = None;
        }
        if self
            .corner_round
            .as_ref()
            .is_some_and(|p| !p.is_for(self.tool, self.selection.ids()))
        {
            self.corner_round = None;
        }
    }

    /// Cancel, Escape or closing the bar: the preview goes, nothing is written.
    pub fn simplify_cancel(&mut self) {
        self.simplify = None;
    }

    /// Sets the tolerance (clamped to 0.001 to 10 mm) and starts the job over.
    pub fn simplify_set_tolerance(&mut self, millimetres: f64) {
        self.simplify_validate();
        if let Some(preview) = self.simplify.as_mut()
            && millimetres.is_finite()
        {
            preview.tolerance_mm = millimetres;
            preview.restart();
            self.bar_memory.simplify_mm = preview.tolerance_mm;
        }
    }

    /// Runs one budget of the job; `true` while more is left. Call once per animation frame.
    pub fn simplify_step(&mut self) -> bool {
        self.simplify_validate();
        let Some(preview) = self.simplify.as_mut() else {
            return false;
        };
        if preview.job.is_none() {
            if let Some((results, reasons)) = preview.results.take() {
                let plan = preview
                    .input
                    .plan_with_reasons(&results, &reasons, &mut self.minter);
                preview.drawn.clone_from(&plan.drawn);
                preview.plan = Some(plan);
            }
            return false;
        }
        let Some(job) = preview.job.as_mut() else {
            return false;
        };
        if job.step(STEP_BUDGET_SEGMENTS) == Progress::Working {
            return true;
        }
        // The result is turned into the plan in a call of its own: it mints an id per new node.
        if let Some(job) = preview.job.take() {
            preview.results = job.finish_with_reasons();
            return true;
        }
        true
    }

    /// What the bar shows now.
    pub fn simplify_state(&mut self) -> SimplifyState {
        self.simplify_validate();
        let Some(preview) = &self.simplify else {
            return SimplifyState::default();
        };
        let plan = preview.plan.clone().unwrap_or_default();
        SimplifyState {
            open: true,
            working: preview.job.is_some() || preview.results.is_some(),
            tolerance_mm: preview.tolerance_mm,
            nodes_before: plan.nodes_before,
            nodes_after: plan.nodes_after,
            max_deviation_mm: plan.max_deviation_mm,
            unchanged: plan.unchanged,
            unchanged_area: plan.unchanged_area,
            unchanged_crossing: plan.unchanged_crossing,
            locked: preview.input.locked,
            hidden: preview.input.hidden,
            not_paths: preview.input.not_paths,
        }
    }

    /// Writes the held rewrites as one step "Simplify" and closes the bar. While the job runs it
    /// does nothing; when the document moved on since the preview was built it builds the preview
    /// again and writes nothing.
    pub fn simplify_apply(&mut self) -> SimplifyApplied {
        self.simplify_validate();
        let Some(preview) = self.simplify.as_ref() else {
            return SimplifyApplied::default();
        };
        if preview.job.is_some() || preview.results.is_some() {
            return SimplifyApplied::default();
        }
        if preview.version != self.document.version() {
            let (tool, selection) = (preview.tool, preview.selection.clone());
            let tolerance = preview.tolerance_mm;
            if self.simplify_open()
                && let Some(rebuilt) = self.simplify.as_mut()
            {
                rebuilt.tool = tool;
                rebuilt.selection = selection;
                rebuilt.tolerance_mm = tolerance;
                rebuilt.restart();
            }
            return SimplifyApplied::default();
        }
        let Some(preview) = self.simplify.take() else {
            return SimplifyApplied::default();
        };
        let plan = preview.plan.unwrap_or_default();
        let mut outcome = SimplifyApplied {
            applied: false,
            unchanged: plan.unchanged,
            locked: preview.input.locked,
            hidden: preview.input.hidden,
            not_paths: preview.input.not_paths,
        };
        if plan.rewrites.is_empty() {
            return outcome;
        }
        let rewrites = plan.rewrites;
        outcome.applied = self.recording(|this| {
            let written = this
                .document
                .rewrite_outlines(&rewrites, "simplify_paths")
                .is_ok();
            if written {
                // The nodes are new: the node selection goes.
                this.node.clear_selection();
            }
            written
        });
        outcome
    }

    /// The new outlines of the preview (the black old ones are the artwork itself) and their
    /// node squares.
    pub(super) fn simplify_draw_into(&self, view: ViewTransform, list: &mut DrawList) {
        if let Some(preview) = &self.simplify
            && !preview.drawn.is_empty()
        {
            list.extend(curvyo_render_core::build_node_reduction_preview(
                &preview.drawn,
                view,
            ));
        }
    }
}
