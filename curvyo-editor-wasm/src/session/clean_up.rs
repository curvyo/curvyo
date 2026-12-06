//! `Session`'s Clean up: the one `clean_up_paths` commit that merges duplicate nodes and removes
//! stray points (`specs/0172-node-edit-overhaul` criteria 87, 88, 98, ADR note N15).

use curvyo_document_core::NodeId;
use curvyo_ui_core::{clean_up_applies, plan_clean_up};

use super::{Session, Tool};

/// What one Clean up press did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CleanUpOutcome {
    /// One commit was written.
    pub changed: bool,
    /// There was nothing to clean up (no commit): "Nothing to clean up."
    pub nothing: bool,
    /// Objects skipped because they or a holder are locked.
    pub locked: usize,
    /// Objects skipped because they or a holder are hidden.
    pub hidden: usize,
}

impl Session {
    /// Whether the Clean up button is shown: the Node or Select tool, no operation bar, and the
    /// selection holds a Bézier path at any depth.
    #[must_use]
    pub fn clean_up_available(&self) -> bool {
        matches!(self.tool, Tool::Node | Tool::Select)
            && !self.path_preview_held()
            && clean_up_applies(&self.document, self.selection.ids())
    }

    /// Clean up: merges duplicate nodes and removes stray points of the selected paths in one
    /// step "Clean up". With nothing to do no step is written and `nothing` is set; a press with
    /// an operation bar open or no applicable selection does nothing at all.
    pub fn clean_up(&mut self) -> CleanUpOutcome {
        if !self.clean_up_available() {
            return CleanUpOutcome::default();
        }
        let plan = plan_clean_up(&self.document, self.selection.ids());
        let mut outcome = CleanUpOutcome {
            locked: plan.locked,
            hidden: plan.hidden,
            ..CleanUpOutcome::default()
        };
        if plan.is_empty() {
            outcome.nothing = true;
            return outcome;
        }
        outcome.changed = self.recording(|this| {
            let written = this
                .document
                .clean_up_paths(&plan.rewrites, &plan.removal)
                .is_ok();
            if written {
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
}
