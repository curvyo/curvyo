//! Memoises the outer contour the Operations view draws of a leaf under a Cut-out with Both, on
//! its exact path and stroke shapes (`specs/0166-stroke-burn` criterion 7): a pan or redraw
//! runs no union.

use std::collections::{HashMap, HashSet};

use curvyo_document_core::{NodeId, ObjectSnapshot};

/// How many results each leaf id keeps, least recently used first out (a clone's members draw
/// under their original's ids, as in `stroke_areas.rs`).
const KEPT_PER_LEAF: usize = 4;

#[derive(Debug)]
struct Entry {
    path: ObjectSnapshot,
    stroke: ObjectSnapshot,
    result: Option<ObjectSnapshot>,
}

/// The memo: the latest results per leaf id, newest last.
#[derive(Debug, Default)]
pub(super) struct CutOutUnions {
    entries: HashMap<NodeId, Vec<Entry>>,
}

impl CutOutUnions {
    /// How many unions leaf `id` holds, for the tests.
    #[cfg(test)]
    pub(in crate::session) fn held(&self, id: NodeId) -> usize {
        self.entries.get(&id).map_or(0, Vec::len)
    }

    /// Forgets every leaf not in `ids`.
    pub(in crate::session) fn retain(&mut self, ids: &HashSet<NodeId>) {
        self.entries.retain(|id, _| ids.contains(id));
    }
}

impl super::Session {
    /// The outer contours of the union of `path`'s and `stroke`'s areas as one path under
    /// `path`'s id (`operations/look_burn.rs`), from the memo while both are unchanged.
    pub(super) fn cut_out_union(
        &self,
        path: &ObjectSnapshot,
        stroke: &ObjectSnapshot,
    ) -> Option<ObjectSnapshot> {
        let mut memo = self.cut_out_unions.borrow_mut();
        let kept = memo.entries.entry(path.id()).or_default();
        if let Some(at) = kept
            .iter()
            .position(|e| e.path == *path && e.stroke == *stroke)
        {
            let entry = kept.remove(at);
            let result = entry.result.clone();
            kept.push(entry);
            return result;
        }
        let result = super::operations::union_shape(path, stroke);
        if kept.len() >= KEPT_PER_LEAF {
            kept.remove(0);
        }
        kept.push(Entry {
            path: path.clone(),
            stroke: stroke.clone(),
            result: result.clone(),
        });
        result
    }
}
