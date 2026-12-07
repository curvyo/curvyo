//! The command that replaces the stretch of one outline between two of its nodes (a Pencil
//! stroke that redraws part of a path, `specs/0158-pen-display` slice 3 criterion 19, ADR 0095
//! amendment S5). It checks everything before its first write and ends in exactly one commit
//! labelled `replace_stretch`; the path keeps its id, style, place and the ids of the nodes
//! outside the stretch.

use std::collections::HashSet;

use crate::document::Document;
use crate::path_codec::{anchor_index, anchor_map_at, insert_anchor_at};
use crate::path_extend::write_changed;
use crate::path_model::{AnchorId, AnchorSnapshot, NewAnchor, NodeId, PathEditError, PathSnapshot};
use crate::subpath_codec::anchor_positions;

/// What [`Document::replace_stretch`] does, resolved by the caller.
#[derive(Debug, Clone, PartialEq)]
pub struct StretchEdit {
    /// The path: one outline, Bézier curves.
    pub path: NodeId,
    /// The node the stretch starts after.
    pub after: AnchorId,
    /// The node the stretch ends before: the anchors strictly between `after` and `before` going
    /// forward are removed (round the seam of a closed outline).
    pub before: AnchorId,
    /// New anchors in stored order, placed right after `after`. On a closed outline whose stretch
    /// runs round the seam the outline then starts at `before`, so the anchors are stored as
    /// `before ..= after`, then `added`.
    pub added: Vec<NewAnchor>,
    /// Resolved values of kept anchors that change (the junction nodes); only the fields that
    /// differ are written.
    pub replace: Vec<AnchorSnapshot>,
    /// The path's complete width profile on its new normalised arc length, written in place of
    /// its width points. `None` refuses a path with width points; not empty is refused in a
    /// shared document.
    pub profile: Option<Vec<(AnchorId, f64, f64)>>,
}

impl Document {
    /// Replaces the stretch between `edit.after` and `edit.before` with `edit.added` as one commit
    /// labelled `replace_stretch`.
    ///
    /// # Errors
    /// [`PathEditError::NoSuchPath`] / [`PathEditError::NoSuchAnchor`] if the path or a named node
    /// is gone or a replaced node is removed; [`PathEditError::NotExtendable`] for a compound
    /// path, `after` equal to `before`, or `before` ahead of `after` on an open outline;
    /// [`PathEditError::NeedsConversion`] for non-Bézier curves or width points without
    /// `profile`; [`PathEditError::DuplicateAnchorId`] for an added id used twice or already on
    /// the path; [`PathEditError::TooFewToClose`] if a closed result would have fewer than three
    /// nodes; [`PathEditError::Shared`] / [`PathEditError::InvalidWidthProfile`] for the profile.
    ///
    /// # Panics
    /// Never: the writes name only nodes found in the snapshot read at the start.
    pub fn replace_stretch(&self, edit: &StretchEdit) -> Result<(), PathEditError> {
        let plan = self.check_stretch(edit)?;
        self.write_stretch(edit, &plan)?;
        self.commit_with_label("replace_stretch");
        Ok(())
    }

    /// Resolves and checks `edit` without writing anything.
    fn check_stretch(&self, edit: &StretchEdit) -> Result<StretchPlan, PathEditError> {
        let path = self.path(edit.path).ok_or(PathEditError::NoSuchPath)?;
        if path.is_compound() {
            return Err(PathEditError::NotExtendable);
        }
        let profiled = !path.width_points.is_empty();
        if !path.curve_kind.is_bezier() || (profiled && edit.profile.is_none()) {
            return Err(PathEditError::NeedsConversion);
        }
        let ids: Vec<AnchorId> = path.anchors.iter().map(|a| a.id).collect();
        let find = |id: AnchorId| ids.iter().position(|&x| x == id);
        let (a, b) = (
            find(edit.after).ok_or(PathEditError::NoSuchAnchor)?,
            find(edit.before).ok_or(PathEditError::NoSuchAnchor)?,
        );
        if a == b || (!path.closed && a > b) {
            return Err(PathEditError::NotExtendable);
        }
        let count = ids.len();
        let removed: Vec<usize> = (1..count)
            .map(|k| (a + k) % count)
            .take_while(|&i| i != b)
            .collect();
        let existing: HashSet<AnchorId> = ids.iter().copied().collect();
        let mut seen = HashSet::new();
        if !edit
            .added
            .iter()
            .all(|n| !existing.contains(&n.id) && seen.insert(n.id))
        {
            return Err(PathEditError::DuplicateAnchorId);
        }
        let gone: HashSet<AnchorId> = removed.iter().map(|&i| ids[i]).collect();
        if !edit
            .replace
            .iter()
            .all(|r| existing.contains(&r.id) && !gone.contains(&r.id))
        {
            return Err(PathEditError::NoSuchAnchor);
        }
        if path.closed && count - removed.len() + edit.added.len() < 3 {
            return Err(PathEditError::TooFewToClose);
        }
        if let Some(points) = &edit.profile {
            crate::width_profile::check_replacement(self, points, path.closed)?;
        }
        Ok(StretchPlan { path, gone })
    }

    /// Writes a checked stretch edit: no commit.
    fn write_stretch(&self, edit: &StretchEdit, plan: &StretchPlan) -> Result<(), PathEditError> {
        let (meta, _) = self.path_parts(edit.path)?;
        // invariant: the anchor was found in the snapshot `check_stretch` read.
        #[allow(clippy::unwrap_used)]
        let list = anchor_positions(&meta).at(edit.after).unwrap().list;
        let placement = crate::path_placement::PathPlacement::of(&meta);
        for new in &edit.replace {
            if let (Some(old), Ok(index)) = (plan.path.anchor(new.id), anchor_index(&list, new.id))
            {
                write_changed(&anchor_map_at(&list, index), old, new, placement);
            }
        }
        let mut doomed: Vec<usize> = plan
            .gone
            .iter()
            .filter_map(|&id| anchor_index(&list, id).ok())
            .collect();
        doomed.sort_unstable();
        for index in doomed.into_iter().rev() {
            // invariant: the index was just found in this same list.
            #[allow(clippy::unwrap_used)]
            list.delete(index, 1).unwrap();
        }
        // invariant: `after` is kept, it was checked above.
        #[allow(clippy::unwrap_used)]
        let at = anchor_index(&list, edit.after).unwrap() + 1;
        for (offset, anchor) in edit.added.iter().enumerate() {
            insert_anchor_at(&list, at + offset, anchor, placement);
        }
        if let Some(points) = &edit.profile {
            crate::width_profile::replace_points(self, &meta, points);
        }
        Ok(())
    }
}

/// A stretch edit that passed every check: the path as read and the nodes that go.
struct StretchPlan {
    path: PathSnapshot,
    gone: HashSet<AnchorId>,
}

#[cfg(test)]
#[path = "path_stretch_tests.rs"]
mod tests;
