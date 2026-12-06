//! The preview slot of the Remove small paths bar: it measures the selection once, shows what a
//! threshold takes away (the originals dimmed to 35 %, the removed outlines hollow) and writes
//! nothing until Apply (`specs/0172-node-edit-overhaul` criteria 47 to 55, 59, ADR N6, N8).

use curvyo_document_core::{
    DocumentVersion, NodeId, ObjectSnapshot, Opacity, SmallPathRemoval, ViewTransform,
};
use curvyo_render_core::{DrawList, PreviewAnchor};
use curvyo_ui_core::{SmallPathPlan, SmallPaths};

use super::{Session, Tool};

/// The threshold a bar opens with, millimetres (`0172` criterion 48).
pub const DEFAULT_SMALL_MM: f64 = 0.5;
/// The smallest and the largest threshold, millimetres.
pub const SMALL_RANGE_MM: (f64, f64) = (0.001, 1000.0);
/// What an original under the preview is drawn at (criterion 50).
const DIMMED: f64 = 0.35;

/// An open Remove small paths preview.
pub(super) struct SmallPreview {
    tool: Tool,
    selection: Vec<NodeId>,
    version: DocumentVersion,
    paths: SmallPaths,
    threshold_mm: f64,
    plan: SmallPathPlan,
    /// The removed outlines as preview nodes.
    drawn: Vec<(Vec<PreviewAnchor>, bool)>,
}

/// What the bar shows.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SmallPathsState {
    /// The bar is open.
    pub open: bool,
    /// The threshold in millimetres.
    pub threshold_mm: f64,
    /// Outlines the threshold removes ("Removes 14").
    pub removed: usize,
    /// Outlines measured ("of 212 paths").
    pub total: usize,
    /// Objects left out because they or a holder are locked or hidden.
    pub locked_or_hidden: usize,
    /// Groups that go because no member is left.
    pub groups_emptied: usize,
}

/// What Apply did.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SmallPathsApplied {
    /// One commit was written.
    pub applied: bool,
    /// Objects left out because they or a holder are locked or hidden.
    pub locked_or_hidden: usize,
    /// Groups removed because no member was left.
    pub groups_emptied: usize,
}

impl SmallPreview {
    /// Whether the preview was built for this tool and selection.
    pub(super) fn is_for(&self, tool: Tool, selection: &[NodeId]) -> bool {
        self.tool == tool && self.selection == selection
    }

    fn refresh(&mut self, session: &Session) {
        self.threshold_mm = self.threshold_mm.clamp(SMALL_RANGE_MM.0, SMALL_RANGE_MM.1);
        self.plan = self.paths.plan(&session.document, self.threshold_mm);
        self.drawn.clone_from(&self.plan.drawn);
    }
}

impl Session {
    /// Opens the Remove small paths bar over the selected objects; `false` (nothing opens) with
    /// an empty selection or outside the Node and Select tools.
    pub fn small_paths_open(&mut self) -> bool {
        self.path_preview_close();
        if !matches!(self.tool, Tool::Node | Tool::Select) || self.centre_lines_is_open() {
            return false;
        }
        let paths = SmallPaths::collect(&self.document, self.selection.ids());
        if paths.is_empty() {
            return false;
        }
        let mut preview = SmallPreview {
            tool: self.tool,
            selection: self.selection.ids().to_vec(),
            version: self.document.version(),
            paths,
            threshold_mm: self.bar_memory.small_mm,
            plan: SmallPathPlan::default(),
            drawn: Vec::new(),
        };
        preview.refresh(self);
        self.small_paths = Some(preview);
        true
    }

    /// Whether the bar is open (after dropping a preview the selection or tool moved away from).
    pub fn small_paths_is_open(&mut self) -> bool {
        self.simplify_validate();
        self.small_paths.is_some()
    }

    /// Cancel, Escape or closing the bar: the preview goes, nothing is written.
    pub fn small_paths_cancel(&mut self) {
        self.small_paths = None;
    }

    /// Sets the threshold (clamped to 0.001 to 1000 mm) and measures again.
    pub fn small_paths_set_threshold(&mut self, millimetres: f64) {
        self.simplify_validate();
        if let Some(mut preview) = self.small_paths.take() {
            if millimetres.is_finite() {
                preview.threshold_mm = millimetres;
                preview.refresh(self);
                self.bar_memory.small_mm = preview.threshold_mm;
            }
            self.small_paths = Some(preview);
        }
    }

    /// What the bar shows now.
    pub fn small_paths_state(&mut self) -> SmallPathsState {
        self.simplify_validate();
        let Some(preview) = &self.small_paths else {
            return SmallPathsState::default();
        };
        SmallPathsState {
            open: true,
            threshold_mm: preview.threshold_mm,
            removed: preview.plan.removed,
            total: preview.plan.total,
            locked_or_hidden: preview.paths.locked + preview.paths.hidden,
            groups_emptied: preview.plan.groups_emptied,
        }
    }

    /// Writes the removal as one step "Remove small paths" and closes the bar; the objects that
    /// remain stay selected. When the document moved on since the preview was built it measures
    /// again and writes nothing.
    pub fn small_paths_apply(&mut self) -> SmallPathsApplied {
        self.simplify_validate();
        let Some(preview) = self.small_paths.as_ref() else {
            return SmallPathsApplied::default();
        };
        if preview.version != self.document.version() {
            let (tool, selection, threshold) = (
                preview.tool,
                preview.selection.clone(),
                preview.threshold_mm,
            );
            if self.small_paths_open()
                && let Some(mut rebuilt) = self.small_paths.take()
            {
                rebuilt.tool = tool;
                rebuilt.selection = selection;
                rebuilt.threshold_mm = threshold;
                rebuilt.refresh(self);
                self.small_paths = Some(rebuilt);
            }
            return SmallPathsApplied::default();
        }
        let Some(preview) = self.small_paths.take() else {
            return SmallPathsApplied::default();
        };
        let mut outcome = SmallPathsApplied {
            applied: false,
            locked_or_hidden: preview.paths.locked + preview.paths.hidden,
            groups_emptied: preview.plan.groups_emptied,
        };
        let removal: SmallPathRemoval = preview.plan.removal;
        if removal.objects.is_empty() && removal.outlines.is_empty() {
            outcome.groups_emptied = 0;
            return outcome;
        }
        outcome.applied = self.recording(|this| {
            let written = this.document.remove_small_paths(&removal).is_ok();
            if written {
                // The objects that remain stay selected; the node selection goes.
                let kept: Vec<NodeId> = this
                    .selection
                    .ids()
                    .iter()
                    .copied()
                    .filter(|&id| this.document.contains_node(id))
                    .collect();
                this.selection.set(&kept);
                this.node.clear_selection();
            }
            written
        });
        outcome
    }

    /// The originals the preview removes whole, dimmed to 35 %.
    pub(super) fn small_paths_artwork(&self, objects: &mut [ObjectSnapshot]) {
        let Some(preview) = &self.small_paths else {
            return;
        };
        let dimmed = Opacity::new(DIMMED).unwrap_or(Opacity::OPAQUE);
        for object in objects.iter_mut() {
            if preview.plan.whole.contains(&object.id()) {
                *object = curvyo_render_core::faded(object, dimmed);
            }
        }
    }

    /// Whether the preview dims anything.
    pub(super) fn small_paths_dims(&self) -> bool {
        self.small_paths
            .as_ref()
            .is_some_and(|preview| !preview.plan.whole.is_empty())
    }

    /// The removed outlines, hollow over the dimmed originals.
    pub(super) fn small_paths_draw_into(&self, view: ViewTransform, list: &mut DrawList) {
        if let Some(preview) = &self.small_paths
            && !preview.drawn.is_empty()
        {
            list.extend(curvyo_render_core::build_hollow_outlines(
                &preview.drawn,
                view,
            ));
        }
    }
}
