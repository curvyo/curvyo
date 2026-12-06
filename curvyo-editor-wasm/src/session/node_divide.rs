//! `Session`'s Insert nodes: the Divide into value and the one `rewrite_outlines` commit that cuts
//! the selected segments (`specs/0172-node-edit-overhaul` criteria 85, 96, 98, ADR note N13).

use curvyo_ui_core::{DIVIDE_PARTS_RANGE, plan_divide};

use super::{Session, Tool};

impl Session {
    /// The Divide into value the bar shows, 2 to 20.
    #[must_use]
    pub fn node_divide_parts(&self) -> usize {
        self.bar_memory.divide_parts
    }

    /// Types `text` into Divide into: `"ok"` (kept for the session), `"invalid:number"` (not a
    /// whole number) or `"invalid:range"` (outside 2 to 20); a rejected text changes nothing.
    pub fn node_divide_set(&mut self, text: &str) -> String {
        let Ok(parts) = text.trim().parse::<usize>() else {
            return "invalid:number".to_owned();
        };
        if !(DIVIDE_PARTS_RANGE.0..=DIVIDE_PARTS_RANGE.1).contains(&parts) {
            return "invalid:range".to_owned();
        }
        self.bar_memory.divide_parts = parts;
        "ok".to_owned()
    }

    /// Insert nodes: cuts every selected segment into Divide-into parts in one step "Insert
    /// nodes", selects the new nodes next to the old selection. The number of new nodes, or
    /// `0` when nothing happened (no segment selected, an operation bar's preview is open).
    pub fn node_insert_nodes(&mut self) -> usize {
        if self.tool != Tool::Node || self.path_preview_held() {
            return 0;
        }
        let paths = self.node_paths();
        let parts = self.bar_memory.divide_parts;
        let selection = self.node.selection().clone();
        let plan = plan_divide(&paths, &selection, parts, &mut self.minter);
        if plan.rewrites.is_empty() {
            return 0;
        }
        let written = self.recording(|this| {
            let ok = this
                .document
                .rewrite_outlines(&plan.rewrites, "insert_nodes")
                .is_ok();
            if ok {
                let mut pairs: Vec<_> = selection.node_pairs().to_vec();
                if let (Some((path, start, end)), true) =
                    (selection.segment_with_path(), pairs.is_empty())
                {
                    pairs = vec![(path, start), (path, end)];
                }
                pairs.extend(plan.new_nodes.iter().copied());
                this.node.select_nodes(pairs);
            }
            ok
        });
        if written { plan.new_nodes.len() } else { 0 }
    }
}
