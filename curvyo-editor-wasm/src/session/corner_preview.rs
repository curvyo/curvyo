//! The preview slot of the Round corners bar: it plans the rounded or chamfered outlines
//! synchronously, shows them and writes nothing until Apply
//! (`specs/0172-node-edit-overhaul` criteria 90 to 94, 96, 98; ADR notes N16 to N19).

use curvyo_document_core::{AnchorId, DocumentVersion, NodeId, ViewTransform};
use curvyo_render_core::{DrawList, PreviewAnchor};
use curvyo_ui_core::{
    CORNER_RADIUS_RANGE_MM, RoundCornersPlan, corner_nodes_selected, plan_round_corners,
};

use super::{Session, Tool};

/// An open Round corners preview.
pub(super) struct CornerPreview {
    tool: Tool,
    selection: Vec<NodeId>,
    nodes: Vec<(NodeId, AnchorId)>,
    version: DocumentVersion,
    amount_mm: f64,
    chamfer: bool,
    plan: RoundCornersPlan,
    drawn: Vec<(Vec<PreviewAnchor>, bool)>,
}

/// What the bar shows.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CornerState {
    /// The bar is open.
    pub open: bool,
    /// The radius, or with Chamfer the distance, in millimetres.
    pub amount_mm: f64,
    /// Chamfer is on.
    pub chamfer: bool,
    /// Corners the press replaces.
    pub rounded: usize,
    /// Corners whose value had to shrink.
    pub limited: usize,
    /// The smallest reduced value in millimetres.
    pub smallest_limited_mm: f64,
    /// Corners whose fitting value is below 0.001 mm.
    pub too_short: usize,
    /// Selected nodes that are no corner to round.
    pub not_corners: usize,
    /// Selected objects that are no plain path.
    pub shapes_skipped: usize,
}

/// What Apply did.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CornerApplied {
    /// One commit was written.
    pub applied: bool,
    /// Corners replaced.
    pub rounded: usize,
    /// Corners whose value had to shrink.
    pub limited: usize,
    /// The smallest reduced value in millimetres.
    pub smallest_limited_mm: f64,
    /// Corners whose fitting value is below 0.001 mm.
    pub too_short: usize,
    /// Selected nodes that are no corner to round.
    pub not_corners: usize,
    /// Selected objects that are no plain path.
    pub shapes_skipped: usize,
}

impl CornerPreview {
    /// Whether the preview was built for this tool and selection.
    pub(super) fn is_for(&self, tool: Tool, selection: &[NodeId]) -> bool {
        self.tool == tool && self.selection == selection
    }
}

impl Session {
    fn corner_plan(&mut self, preview: &CornerPreview) -> RoundCornersPlan {
        plan_round_corners(
            &self.document,
            &preview.selection,
            &preview.nodes,
            preview.amount_mm,
            preview.chamfer,
            &mut self.minter,
        )
    }

    fn corner_refresh(&mut self, preview: &mut CornerPreview) {
        preview.amount_mm = preview
            .amount_mm
            .clamp(CORNER_RADIUS_RANGE_MM.0, CORNER_RADIUS_RANGE_MM.1);
        preview.plan = self.corner_plan(preview);
        preview.drawn.clone_from(&preview.plan.drawn);
    }

    /// Opens the Round corners bar over the selected corner nodes; `false` (nothing opens) with
    /// no corner node selected or outside the Node tool.
    pub fn corner_round_open(&mut self) -> bool {
        self.path_preview_close();
        if self.tool != Tool::Node || self.centre_lines_is_open() {
            return false;
        }
        let nodes = self.node.selection().node_pairs().to_vec();
        if !corner_nodes_selected(&self.document, &nodes) {
            return false;
        }
        let mut preview = CornerPreview {
            tool: self.tool,
            selection: self.selection.ids().to_vec(),
            nodes,
            version: self.document.version(),
            amount_mm: self.bar_memory.corner_mm,
            chamfer: self.bar_memory.corner_chamfer,
            plan: RoundCornersPlan::default(),
            drawn: Vec::new(),
        };
        self.corner_refresh(&mut preview);
        self.corner_round = Some(preview);
        true
    }

    /// Whether the bar is open (after dropping a preview the selection or tool moved away from).
    pub fn corner_round_is_open(&mut self) -> bool {
        self.simplify_validate();
        self.corner_round.is_some()
    }

    /// Whether a Round corners press could act: a corner node is selected in the Node tool.
    #[must_use]
    pub fn corner_round_available(&self) -> bool {
        self.tool == Tool::Node
            && corner_nodes_selected(&self.document, self.node.selection().node_pairs())
    }

    /// Cancel, Escape or closing the bar: the preview goes, nothing is written.
    pub fn corner_round_cancel(&mut self) {
        self.corner_round = None;
    }

    /// Sets the radius (clamped to 0.01 to 1000 mm) and plans again.
    pub fn corner_round_set_amount(&mut self, millimetres: f64) {
        self.simplify_validate();
        if let Some(mut preview) = self.corner_round.take() {
            if millimetres.is_finite() {
                preview.amount_mm = millimetres;
                self.corner_refresh(&mut preview);
                self.bar_memory.corner_mm = preview.amount_mm;
            }
            self.corner_round = Some(preview);
        }
    }

    /// Switches Chamfer on or off (the number stays) and plans again.
    pub fn corner_round_set_chamfer(&mut self, chamfer: bool) {
        self.simplify_validate();
        if let Some(mut preview) = self.corner_round.take() {
            preview.chamfer = chamfer;
            self.corner_refresh(&mut preview);
            self.bar_memory.corner_chamfer = chamfer;
            self.corner_round = Some(preview);
        }
    }

    /// What the bar shows now.
    pub fn corner_round_state(&mut self) -> CornerState {
        self.simplify_validate();
        let Some(preview) = &self.corner_round else {
            return CornerState::default();
        };
        let stats = preview.plan.stats;
        CornerState {
            open: true,
            amount_mm: preview.amount_mm,
            chamfer: preview.chamfer,
            rounded: stats.rounded,
            limited: stats.limited,
            smallest_limited_mm: stats.smallest_limited_mm,
            too_short: stats.too_short,
            not_corners: stats.not_corners,
            shapes_skipped: preview.plan.shapes_skipped,
        }
    }

    /// Writes the rounding as one step "Round corners" (or "Chamfer corners") and closes the bar.
    /// With nothing to round it writes nothing; when the document moved on since the preview was
    /// built it plans again and writes nothing.
    pub fn corner_round_apply(&mut self) -> CornerApplied {
        self.simplify_validate();
        let Some(preview) = self.corner_round.take() else {
            return CornerApplied::default();
        };
        if preview.version != self.document.version() {
            let (amount, chamfer) = (preview.amount_mm, preview.chamfer);
            if self.corner_round_open()
                && let Some(mut rebuilt) = self.corner_round.take()
            {
                rebuilt.amount_mm = amount;
                rebuilt.chamfer = chamfer;
                self.corner_refresh(&mut rebuilt);
                self.corner_round = Some(rebuilt);
            }
            return CornerApplied::default();
        }
        let plan = self.corner_plan(&preview);
        let mut outcome = CornerApplied {
            applied: false,
            rounded: plan.stats.rounded,
            limited: plan.stats.limited,
            smallest_limited_mm: plan.stats.smallest_limited_mm,
            too_short: plan.stats.too_short,
            not_corners: plan.stats.not_corners,
            shapes_skipped: plan.shapes_skipped,
        };
        if plan.is_empty() {
            return outcome;
        }
        let name = if preview.chamfer {
            "chamfer_corners"
        } else {
            "round_corners"
        };
        outcome.applied = self.recording(|this| {
            this.document
                .rewrite_outlines(&plan.rewrites, name)
                .is_ok()
        });
        outcome
    }

    /// The new outlines of the preview (the black old ones are the artwork itself) and their
    /// node squares.
    pub(super) fn corner_round_draw_into(&self, view: ViewTransform, list: &mut DrawList) {
        if let Some(preview) = &self.corner_round
            && !preview.drawn.is_empty()
        {
            list.extend(curvyo_render_core::build_node_reduction_preview(
                &preview.drawn,
                view,
            ));
        }
    }
}
