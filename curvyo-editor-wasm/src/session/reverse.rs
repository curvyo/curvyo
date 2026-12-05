//! `Session`'s Reverse direction command and the Show path direction view flag
//! (`specs/0172-node-edit-overhaul` criteria 20, 28 to 33).

use curvyo_ui_core::reverse_plan;

use super::{Session, Tool};

/// What a Reverse direction press did: how many paths were reversed and what was skipped, for the
/// notice (a clean reverse has none).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReverseOutcome {
    /// Paths reversed (one commit for all of them).
    pub reversed: usize,
    /// Paths skipped for being locked.
    pub locked: usize,
    /// Paths skipped for being hidden.
    pub hidden: usize,
    /// Members that are not plain paths.
    pub not_paths: usize,
}

impl Session {
    /// Whether Reverse direction would act now: the Node or Select tool with a plain path in the
    /// selection (groups searched at any depth).
    #[must_use]
    pub fn reverse_enabled(&self) -> bool {
        if !matches!(self.tool, Tool::Node | Tool::Select) {
            return false;
        }
        let nodes = self.node.selection().node_pairs();
        !reverse_plan(&self.document, self.selection.ids(), nodes)
            .targets
            .is_empty()
    }

    /// Reverses every selected plain path in one commit `reverse_paths`; with nodes selected in a
    /// compound path only the outlines that hold them. Nothing is written when no path is
    /// selected.
    pub fn reverse_direction(&mut self) -> ReverseOutcome {
        self.recording(|this| {
            if !matches!(this.tool, Tool::Node | Tool::Select) {
                return ReverseOutcome::default();
            }
            let nodes = this.node.selection().node_pairs().to_vec();
            let plan = reverse_plan(&this.document, this.selection.ids(), &nodes);
            let mut outcome = ReverseOutcome {
                reversed: 0,
                locked: plan.locked,
                hidden: plan.hidden,
                not_paths: plan.not_paths,
            };
            if plan.targets.is_empty() {
                return outcome;
            }
            match this.document.reverse_outlines(&plan.targets) {
                Ok(()) => outcome.reversed = plan.targets.len(),
                Err(curvyo_document_core::PathEditError::Shared) => {
                    this.history.notice = Some(
                        "Reverse direction is not available for width stops in a shared document. Nothing changed."
                            .to_owned(),
                    );
                }
                Err(_) => {}
            }
            outcome
        })
    }

    /// Whether the path direction view is on (session-only: off at start, never stored).
    #[must_use]
    pub const fn show_direction(&self) -> bool {
        self.show_direction
    }

    /// Switches the path direction view; no document write, no history step.
    pub fn set_show_direction(&mut self, on: bool) {
        self.show_direction = on;
    }
}

impl Session {
    /// The draw list of the path direction view: the editing set of the Node tool or the selected
    /// paths of the Select tool; empty while the view is off. Follows live edits because the
    /// paths it reads are the drawn ones.
    pub(super) fn direction_marks_list(
        &self,
        view: curvyo_document_core::ViewTransform,
        control_paths: &[curvyo_document_core::PathSnapshot],
        node_set: &[curvyo_document_core::PathSnapshot],
    ) -> curvyo_render_core::DrawList {
        if !self.show_direction || !matches!(self.tool, Tool::Node | Tool::Select) {
            return curvyo_render_core::DrawList::default();
        }
        let chosen: Vec<&curvyo_document_core::PathSnapshot> = if self.tool == Tool::Node {
            node_set.iter().collect()
        } else {
            let ids = self.transform_selection_ids();
            control_paths
                .iter()
                .filter(|p| ids.contains(&p.id))
                .collect()
        };
        let outlines: Vec<curvyo_render_core::DirectionOutline> = chosen
            .iter()
            .filter(|path| path.curve_kind.is_bezier())
            .flat_map(|path| {
                path.subpaths()
                    .map(|outline| curvyo_render_core::DirectionOutline {
                        nodes: outline
                            .anchors
                            .iter()
                            .map(|a| (a.point, a.handle_in, a.handle_out))
                            .collect(),
                        closed: outline.closed,
                    })
            })
            .collect();
        let (width, height) = self.viewport.canvas_size();
        let size = if width > 0.0 && height > 0.0 {
            (width, height)
        } else {
            (4096.0, 4096.0)
        };
        let marks = curvyo_render_core::direction_marks(&outlines, view, size);
        curvyo_render_core::build_direction_marks(view, &marks)
    }
}

impl Session {
    /// The start ring within 16 px of `pointer` when the view is on, for the "Starts here" chip
    /// (`0172` criterion 23); `None` during any drag and while the view is off.
    #[must_use]
    pub fn direction_start_near(
        &self,
        pointer: curvyo_document_core::Point,
    ) -> Option<curvyo_document_core::Point> {
        if !self.show_direction
            || !matches!(self.tool, Tool::Node | Tool::Select)
            || self.operation_in_flight()
        {
            return None;
        }
        let view = self.view();
        let limit = 16.0 / view.scale();
        let ids = self.transform_selection_ids();
        let paths = self.node_paths();
        let select = self.tool == Tool::Select;
        let all = if select { self.paths() } else { paths };
        all.iter()
            .filter(|p| p.curve_kind.is_bezier() && (!select || ids.contains(&p.id)))
            .flat_map(|p| {
                p.subpaths()
                    .filter_map(|o| o.anchors.first().map(|a| a.point))
            })
            .find(|start| start.vector_to(pointer).length() <= limit)
    }
}
