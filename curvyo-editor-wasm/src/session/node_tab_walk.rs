//! `Session`'s Tab and Shift+Tab in the Node tool: select the next or previous node, pan it into
//! view by the smallest amount and announce its place (`specs/0172-node-edit-overhaul` criterion
//! 83, ADR note N12).

use curvyo_ui_core::{REVEAL_MARGIN_PX, TabStep, node_positions, reveal_pan, tab_step};

use super::Session;
use super::keys::KeyOutcome;

impl Session {
    /// Whether the editing set has a node to walk to.
    pub(super) fn node_has_editable_nodes(&self) -> bool {
        self.node_paths()
            .iter()
            .any(|path| path.subpaths().any(|outline| !outline.anchors.is_empty()))
    }

    /// One Tab (`forward`) or Shift+Tab: [`KeyOutcome::NodeStepped`] when another node was
    /// selected, [`KeyOutcome::Consumed`] at the end of an open path, [`KeyOutcome::Ignored`] when
    /// there is nothing to walk.
    pub(super) fn node_tab_walk(&mut self, forward: bool) -> KeyOutcome {
        let paths = self.node_paths();
        let selection = self.node.selection();
        let step = tab_step(&paths, selection.node_pairs(), selection.active(), forward);
        match step {
            TabStep::Nothing => KeyOutcome::Ignored,
            TabStep::End { number, of } => {
                self.announce_node_text(format!("Node {number} of {of}, end of path"));
                KeyOutcome::Consumed
            }
            TabStep::Selected {
                path,
                anchor,
                number,
                of,
                ..
            } => {
                self.node.select_single_node(path, anchor);
                if let Some(point) = node_positions(&paths, &[(path, anchor)])
                    .first()
                    .map(|n| n.2)
                {
                    let size = self.viewport.canvas_size();
                    let screen = self.view().document_to_screen(point);
                    let (dx, dy) = reveal_pan(screen, size, REVEAL_MARGIN_PX);
                    if dx != 0.0 || dy != 0.0 {
                        self.viewport.pan_by_screen_delta(dx, dy);
                    }
                }
                self.announce_node_text(format!("Node {number} of {of}"));
                KeyOutcome::NodeStepped
            }
        }
    }
}
