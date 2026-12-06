//! `Session`'s X and Y fields of the Node bar: the shown position of the selected nodes and the
//! one `move_anchors` commit a typed value makes (`specs/0172-node-edit-overhaul` criteria 81,
//! 82, 98, ADR notes N11 and N21).

use curvyo_ui_core::{
    NodeAxis, TypedPosition, node_position_texts, shown_node_position, type_position,
};

use super::{Session, Tool};

/// What the X and Y fields show.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NodePositionState {
    /// At least one node is selected (a segment or handle alone does not count).
    pub enabled: bool,
    /// The X text in the display unit, empty when dimmed.
    pub x: String,
    /// The Y text in the display unit, empty when dimmed.
    pub y: String,
    /// How many selected nodes the fields stand for.
    pub count: usize,
}

impl Session {
    /// The shown position of the selected nodes (the centre of their anchors' box).
    #[must_use]
    pub fn node_position_state(&self) -> NodePositionState {
        if self.tool != Tool::Node {
            return NodePositionState::default();
        }
        let paths = self.node_paths();
        let Some((centre, count)) = shown_node_position(&paths, self.node.selection().node_pairs())
        else {
            return NodePositionState::default();
        };
        let (x, y) = node_position_texts(centre, self.display_unit());
        NodePositionState {
            enabled: true,
            x,
            y,
            count,
        }
    }

    /// Types `text` into the `axis` field (`"x"` or `"y"`): `"committed"` (one step "Move
    /// nodes"), `"unchanged"` (the shown text, nothing recorded), `"invalid:number"`,
    /// `"invalid:far"`, or `"refused"` (no node selected, or an operation bar's preview is open).
    pub fn node_position_set(&mut self, axis: &str, text: &str) -> String {
        let axis = match axis {
            "x" => NodeAxis::X,
            "y" => NodeAxis::Y,
            _ => return "refused".to_owned(),
        };
        if self.tool != Tool::Node || self.path_preview_held() {
            return "refused".to_owned();
        }
        let paths = self.node_paths();
        let nodes = self.node.selection().node_pairs().to_vec();
        if shown_node_position(&paths, &nodes).is_none() {
            return "refused".to_owned();
        }
        match type_position(&paths, &nodes, axis, text, self.display_unit()) {
            TypedPosition::NotANumber => "invalid:number".to_owned(),
            TypedPosition::TooFar => "invalid:far".to_owned(),
            TypedPosition::Unchanged => "unchanged".to_owned(),
            TypedPosition::Moves(moves) => {
                let written = self.recording(|this| this.document.move_anchors(&moves).is_ok());
                if written {
                    "committed".to_owned()
                } else {
                    "refused".to_owned()
                }
            }
        }
    }
}
