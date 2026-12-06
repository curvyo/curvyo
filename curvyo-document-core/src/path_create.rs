//! A new path object of given outlines and style on the drawing parent (`specs/0158-pen-display`
//! slice 4 criterion 6, ADR 0095 amendment B5): the filled outline of a Calligraphy or Marker
//! stroke.

use crate::document::{Document, OBJECTS_TREE};
use crate::objects::ObjectEditError;
use crate::path_model::{NewAnchor, NodeId, PathEditError};
use crate::replace::{new_anchor_ids, write_path_node};
use crate::style_model::Style;

impl Document {
    /// Creates one path object with `outlines` (the first in the ordinary keys, the others as
    /// extra subpaths) and `style`, at the front of the drawing parent, in one commit labelled
    /// `create_path` (inside a [`Document::batch`] the batch's label names the step).
    ///
    /// # Errors
    /// [`ObjectEditError::NoOutlines`] for no outline or an empty one,
    /// [`ObjectEditError::AnchorIds`] when an anchor id repeats within `outlines`. The ids must
    /// be fresh (minted), as for [`Document::create_path`]; the document is not searched.
    ///
    /// # Panics
    /// Does not panic in practice: creating a node under the drawing parent on a live tree and
    /// writing its fresh meta map cannot fail.
    pub fn create_outlines(
        &self,
        outlines: &[(Vec<NewAnchor>, bool)],
        style: &Style,
    ) -> Result<NodeId, ObjectEditError> {
        // Repeats within the call are refused; fresh ids from a session's minter cannot meet the
        // document's (as `create_path`), so the document is not scanned for them.
        new_anchor_ids(outlines)?;
        let tree = self.loro().get_tree(OBJECTS_TREE);
        let parent = self.drawing_parent(&tree);
        // invariant: creating a node under the root or a live group cannot fail.
        #[allow(clippy::unwrap_used)]
        let node = tree.create(parent).unwrap();
        write_path_node(&tree, node, style, outlines);
        self.commit_with_label("create_path");
        Ok(NodeId::from_parts(node.peer, node.counter))
    }

    /// Adds `outlines` to `path` after its last outline (so outline numbers that operations
    /// record or a text on path names do not move; the path becomes compound if it was not),
    /// in one commit labelled `label`. The anchors keep their positions and handles; the old
    /// ones are not touched (`specs/0175-editing-basics` criterion 33, ADR 0113 decision 6).
    ///
    /// # Errors
    /// [`PathEditError::NoSuchPath`] when `path` is no path of the document,
    /// [`PathEditError::NeedsConversion`] for a Spiro, B-spline or width-profile path, and
    /// [`PathEditError::NotExtendable`] for no outline, an empty outline or an anchor id that
    /// repeats within `outlines`. The ids must be fresh (minted); the document is not searched.
    pub fn add_outlines(
        &self,
        path: NodeId,
        outlines: &[(Vec<NewAnchor>, bool)],
        label: &str,
    ) -> Result<(), PathEditError> {
        let snapshot = self.path(path).ok_or(PathEditError::NoSuchPath)?;
        if !snapshot.curve_kind.is_bezier() || !snapshot.width_points.is_empty() {
            return Err(PathEditError::NeedsConversion);
        }
        new_anchor_ids(outlines).map_err(|_| PathEditError::NotExtendable)?;
        let (meta, _) = self.path_parts(path)?;
        crate::subpath_codec::append_outlines(&meta, outlines);
        self.commit_with_label(label);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::{AnchorId, Document, NewAnchor, NodeId, Point, Style};

    fn square(first: u64, x: f64, size: f64) -> Vec<NewAnchor> {
        [(0.0, 0.0), (size, 0.0), (size, size), (0.0, size)]
            .iter()
            .enumerate()
            .map(|(i, &(dx, dy))| {
                NewAnchor::corner(AnchorId::new(9, first + i as u64), Point::new(x + dx, dy))
            })
            .collect()
    }

    #[test]
    fn a_path_of_two_outlines_takes_the_style_in_one_step() {
        let doc = Document::new(1);
        let mut style = Style::default();
        style.fill.enabled = true;
        style.stroke.enabled = false;
        let before = doc.own_steps().len();
        let id = doc
            .create_outlines(
                &[(square(1, 0.0, 10.0), true), (square(11, 2.0, 4.0), true)],
                &style,
            )
            .unwrap();
        let path = doc.path(id).unwrap();
        assert!(path.closed);
        assert_eq!(path.anchors.len(), 4);
        assert_eq!(path.extra_subpaths.len(), 1);
        assert!(path.style.fill.enabled);
        assert!(!path.style.stroke.enabled);
        assert_eq!(path.width_points.len(), 0);
        assert_eq!(doc.own_steps().len(), before + 1);
    }

    /// Criterion 33: the old nodes stay, the outlines are appended last, one step.
    #[test]
    fn added_outlines_come_last_and_leave_the_old_nodes_alone() {
        let doc = Document::new(1);
        let id = doc
            .create_outlines(&[(square(1, 0.0, 10.0), true)], &Style::default())
            .unwrap();
        let before = doc.path(id).unwrap();
        let steps = doc.own_steps().len();
        doc.add_outlines(id, &[(square(11, 50.0, 4.0), false)], "paste_nodes")
            .unwrap();
        let after = doc.path(id).unwrap();
        assert_eq!(
            after.anchors, before.anchors,
            "the first outline is untouched"
        );
        assert_eq!(after.closed, before.closed);
        assert_eq!(after.extra_subpaths.len(), 1);
        assert!(!after.extra_subpaths[0].closed);
        assert_eq!(after.extra_subpaths[0].anchors[1].point.x, 54.0);
        assert_eq!(doc.own_steps().len(), steps + 1);
        // A second paste goes after the first one: outline numbers do not move.
        doc.add_outlines(id, &[(square(21, 80.0, 4.0), true)], "paste_nodes")
            .unwrap();
        let again = doc.path(id).unwrap();
        assert_eq!(again.extra_subpaths[0], after.extra_subpaths[0]);
        assert_eq!(again.extra_subpaths.len(), 2);
    }

    #[test]
    fn a_non_path_a_repeated_id_and_no_outline_are_refused() {
        let doc = Document::new(1);
        let id = doc
            .create_outlines(&[(square(1, 0.0, 10.0), true)], &Style::default())
            .unwrap();
        let steps = doc.own_steps().len();
        assert!(doc.add_outlines(id, &[], "paste_nodes").is_err());
        assert!(
            doc.add_outlines(
                id,
                &[(square(40, 5.0, 1.0), true), (square(40, 9.0, 1.0), true)],
                "paste_nodes"
            )
            .is_err(),
            "the id repeats within the call"
        );
        let missing = NodeId::from_parts(99, 99);
        assert!(
            doc.add_outlines(missing, &[(square(30, 0.0, 1.0), true)], "paste_nodes")
                .is_err()
        );
        assert_eq!(doc.own_steps().len(), steps, "nothing is written");
    }

    #[test]
    fn empty_outlines_and_repeated_ids_are_refused() {
        let doc = Document::new(1);
        assert!(doc.create_outlines(&[], &Style::default()).is_err());
        let twice = vec![(square(1, 0.0, 1.0), true), (square(1, 5.0, 1.0), true)];
        assert!(doc.create_outlines(&twice, &Style::default()).is_err());
        assert_eq!(doc.object_ids().len(), 0);
    }
}
