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
                self.node_walk_ring = true;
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

#[cfg(test)]
mod tests {
    use curvyo_document_core::{AnchorId, Document, NewAnchor, Point, pack};

    use super::super::keys::KeyInput;
    use super::super::{Session, Tool};

    /// `0172` UX 18.3: a Tab step rings the active node until the pointer next moves.
    #[test]
    fn a_tab_step_rings_the_active_node_until_the_pointer_moves() {
        let document = Document::new(1);
        let anchors: Vec<NewAnchor> = (0..3)
            .map(|k| {
                NewAnchor::corner(
                    AnchorId::new(1, k + 1),
                    Point::new(20.0 * f64::from(u32::try_from(k + 1).unwrap()), 50.0),
                )
            })
            .collect();
        let path = document.create_path(&anchors, false);
        let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
        session.resize_viewport(1200.0, 800.0);
        session.set_tool(Tool::Node);
        let first = Point::new(20.0, 50.0);
        session.pointer_hover(first, false, false);
        session.pointer_down(first, false);
        session.pointer_up(first, false, false);
        assert_eq!(session.decoration_input().walk_ring, None);
        let tab = KeyInput {
            key: "Tab",
            ..KeyInput::default()
        };
        session.key_down(tab);
        assert_eq!(
            session.decoration_input().walk_ring,
            Some((path, AnchorId::new(1, 2)))
        );
        session.pointer_hover(Point::new(500.0, 500.0), false, false);
        assert_eq!(session.decoration_input().walk_ring, None);
    }
}
