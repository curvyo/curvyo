//! `Session`'s Delete, keep shape: the one `rewrite_outlines` commit that removes the selected
//! nodes and refits each joined run (`specs/0172-node-edit-overhaul` criteria 86, 98, ADR note N14).

use curvyo_ui_core::{KEEP_SHAPE_NOTICE_MM, KeepShapeDelete, plan_keep_shape_delete};

use super::{Session, Tool};

impl Session {
    /// Deletes the selected nodes and keeps the shape in one step "Delete nodes, keep shape".
    /// Returns whether the document changed. What the host says is in
    /// [`Session::take_node_delete_notice`].
    pub fn node_delete_keep_shape(&mut self) -> bool {
        self.node_delete_notice.clear();
        if self.tool != Tool::Node || self.path_preview_held() || self.in_read_only_group() {
            return false;
        }
        let paths = self.node_paths();
        let nodes = self.node.selection().node_pairs().to_vec();
        match plan_keep_shape_delete(&paths, &nodes) {
            KeepShapeDelete::Nothing => false,
            KeepShapeDelete::KeptOnly(count) => {
                self.node_delete_notice = format!("kept:{count}");
                false
            }
            KeepShapeDelete::Refused { closed } => {
                self.node_delete_notice =
                    format!("refused:{}", if closed { "closed" } else { "open" });
                false
            }
            KeepShapeDelete::Rewrites {
                rewrites,
                deviation_mm,
                kept_paths,
            } => {
                let written = self.recording(|this| {
                    let ok = this
                        .document
                        .rewrite_outlines(&rewrites, "delete_keep_shape")
                        .is_ok();
                    if ok {
                        this.node.clear_selection();
                    }
                    ok
                });
                let mut parts = Vec::new();
                if written && deviation_mm > KEEP_SHAPE_NOTICE_MM {
                    parts.push(format!("deviation:{deviation_mm:.4}"));
                }
                if written && kept_paths > 0 {
                    parts.push(format!("kept:{kept_paths}"));
                }
                self.node_delete_notice = parts.join(";");
                written
            }
        }
    }

    /// What the last Delete, keep shape asks the host to say, once: codes joined by `;`,
    /// `deviation:<mm>` (the fit missed 0.05 mm), `kept:<n>` (n paths kept their nodes),
    /// `refused:open` or `refused:closed` (a floor of 2 or 3 nodes); empty when nothing.
    pub fn take_node_delete_notice(&mut self) -> String {
        std::mem::take(&mut self.node_delete_notice)
    }
}
