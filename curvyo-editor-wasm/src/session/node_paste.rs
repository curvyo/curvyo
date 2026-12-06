//! Ctrl+C and Ctrl+V of nodes on the session (`specs/0175-editing-basics` criteria 29 to 38,
//! ADR 0113 decisions 5 and 6): the copy of the selected runs, the paste into the object the
//! maker is editing and the paste as a new object. `clipboard_keys.rs` calls in here.

use curvyo_document_core::{AnchorId, NodeId, PathSnapshot, Style};
use curvyo_ui_core::{
    NODE_COPY_NEED_TWO_NOTICE, NODE_COPY_UNSUPPORTED_NOTICE, NodeCopy, PASTE_FAILED_NOTICE,
    READ_ONLY_GROUP_PASTE_NOTICE, nodes_copied_announcement, nodes_pasted_announcement,
    single_nodes_notice, take_node_copy, target_refusal_notice,
};

use super::clipboard::NodesHeld;
use super::keys::KeyOutcome;
use super::{Session, Tool};

/// The step of nodes pasted into a path (`history_names`: "Paste nodes").
const PASTE_NODES_LABEL: &str = "paste_nodes";
/// The step of nodes pasted as a new object ("Paste as new object").
const PASTE_AS_NEW_LABEL: &str = "paste_as_new_object";

impl Session {
    /// Whether Ctrl+C copies nodes now: the Node tool with at least one node selected.
    pub(super) fn copies_nodes(&self) -> bool {
        self.tool == Tool::Node && !self.node.selection().node_pairs().is_empty()
    }

    /// Ctrl+C with nodes selected in the Node tool: the runs of neighbouring selected nodes are
    /// held (criteria 29 to 32). Nothing selected is connected: the clipboard stays as it was.
    pub(super) fn copy_nodes_key(&mut self) -> KeyOutcome {
        let paths = self.node_paths();
        let take = take_node_copy(&paths, self.node.selection().node_pairs());
        if take.copy.subpaths.is_empty() {
            let text = if take.unsupported {
                NODE_COPY_UNSUPPORTED_NOTICE
            } else {
                NODE_COPY_NEED_TWO_NOTICE
            };
            self.say("hint", text, "");
            return KeyOutcome::CopyRefused;
        }
        let marker = self.next_copy_marker();
        let count = take.copy.node_count();
        self.clip.shared.set_nodes(NodesHeld {
            copy: take.copy,
            marker,
        });
        let mut left_out = Vec::new();
        left_out.extend(single_nodes_notice(take.single_nodes));
        if take.unsupported {
            left_out.push(NODE_COPY_UNSUPPORTED_NOTICE.to_owned());
        }
        self.say(
            "status",
            left_out.join(" "),
            nodes_copied_announcement(count),
        );
        KeyOutcome::CopiedMarker
    }

    /// The paste of the held nodes (the `paste` event of Ctrl+V or Ctrl+Shift+V): into the object
    /// the Node tool edits, else as a new object. Returns whether the document changed; a refusal
    /// writes nothing and leaves its notice.
    pub(super) fn paste_nodes(&mut self, copy: &NodeCopy, as_new: bool) -> bool {
        if self.path_preview_held() {
            return false;
        }
        if self.pen_path_unfinished() {
            self.say("hint", super::clipboard_keys::FINISH_PEN, "");
            return false;
        }
        if self.in_read_only_group() {
            self.say("refusal", READ_ONLY_GROUP_PASTE_NOTICE, "");
            return false;
        }
        if !as_new && let Some(target) = self.node_paste_target() {
            return match self.node_target_state(target) {
                TargetState::Refused(text) => {
                    self.say("refusal", text, "");
                    false
                }
                TargetState::Into => self.paste_nodes_into(target, copy),
                TargetState::New => self.paste_nodes_as_new(copy),
            };
        }
        self.paste_nodes_as_new(copy)
    }

    /// The path a Ctrl+V of nodes would add to: the path holding the most recently selected
    /// node, else the topmost selected path of the editing set (E6). `None` outside the Node
    /// tool and with nothing to edit.
    fn node_paste_target(&self) -> Option<NodeId> {
        if self.tool != Tool::Node {
            return None;
        }
        if let Some((path, _)) = self.node.selection().active() {
            return Some(path);
        }
        if let Some(&(path, _)) = self.node.selection().node_pairs().last() {
            return Some(path);
        }
        self.node_paths()
            .iter()
            .rev()
            .map(|path| path.id)
            .find(|&id| self.selection.contains(id))
    }

    fn node_target_state(&self, target: NodeId) -> TargetState {
        let Some(path) = self.document.path(target) else {
            return TargetState::New;
        };
        match self.inert(target) {
            (true, _) => {
                return TargetState::Refused(target_refusal_notice("path", "", "locked"));
            }
            (false, true) => {
                return TargetState::Refused(target_refusal_notice("path", "", "hidden"));
            }
            (false, false) => {}
        }
        if is_plain_bezier(&path) {
            TargetState::Into
        } else {
            TargetState::New
        }
    }

    /// The copied subpaths added to `target` at the copied position, one step "Paste nodes";
    /// the pasted nodes are selected, the last one active.
    fn paste_nodes_into(&mut self, target: NodeId, copy: &NodeCopy) -> bool {
        let outlines = copy.outlines(|| self.minter.mint());
        let pasted = pasted_pairs(target, &outlines);
        let result = self.recording_unguarded(|this| {
            let added = this
                .document
                .add_outlines(target, &outlines, PASTE_NODES_LABEL);
            if added.is_ok() {
                this.node.select_nodes(pasted.clone());
                if let Some(&last) = pasted.last() {
                    this.node.set_active_node(last);
                }
            }
            added
        });
        if result.is_err() {
            self.say("refusal", PASTE_FAILED_NOTICE, "");
            return false;
        }
        self.say("status", "", nodes_pasted_announcement(pasted.len()));
        true
    }

    /// The copied subpaths as one new path object with the Pen's default style at the top of the
    /// active layer, selected; one step "Paste as new object". In the Node tool the tool then
    /// edits it with all its nodes selected.
    fn paste_nodes_as_new(&mut self, copy: &NodeCopy) -> bool {
        if let Some(refusal) = self.target_layer_refusal() {
            self.say("refusal", refusal, "");
            return false;
        }
        self.document.set_draw_parent(self.draw_parent(None));
        let outlines = copy.outlines(|| self.minter.mint());
        let created = self.recording_unguarded(|this| {
            let created = this.document.batch(PASTE_AS_NEW_LABEL, |doc| {
                doc.create_outlines(&outlines, &Style::default())
            });
            if let Ok(id) = created {
                this.selection.select_single(id);
                if this.tool == Tool::Node {
                    this.node.select_nodes(pasted_pairs(id, &outlines));
                }
            }
            created
        });
        match created {
            Ok(_) => {
                self.say("status", "", nodes_pasted_announcement(copy.node_count()));
                true
            }
            Err(_) => {
                self.say("refusal", PASTE_FAILED_NOTICE, "");
                false
            }
        }
    }
}

/// What a paste of nodes does with the path it found to edit.
enum TargetState {
    /// Add the subpaths to it.
    Into,
    /// It cannot take them (Spiro, B-spline, width profile): make a new object.
    New,
    /// It is locked or hidden: nothing is written.
    Refused(String),
}

/// Only a Bézier path without a width profile takes added outlines (E6).
fn is_plain_bezier(path: &PathSnapshot) -> bool {
    path.curve_kind.is_bezier() && path.width_points.is_empty()
}

/// Every node of `outlines` as a selection pair on `path`, in order.
fn pasted_pairs(
    path: NodeId,
    outlines: &[(Vec<curvyo_document_core::NewAnchor>, bool)],
) -> Vec<(NodeId, AnchorId)> {
    outlines
        .iter()
        .flat_map(|(anchors, _)| anchors.iter().map(move |anchor| (path, anchor.id)))
        .collect()
}
