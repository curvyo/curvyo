//! A new path object of given outlines and style on the drawing parent (`specs/0158-pen-display`
//! slice 4 criterion 6, ADR 0095 amendment B5): the filled outline of a Calligraphy or Marker
//! stroke.

use crate::document::{Document, OBJECTS_TREE};
use crate::objects::ObjectEditError;
use crate::path_model::{NewAnchor, NodeId};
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
}

#[cfg(test)]
mod tests {
    use crate::{AnchorId, Document, NewAnchor, Point, Style};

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

    #[test]
    fn empty_outlines_and_repeated_ids_are_refused() {
        let doc = Document::new(1);
        assert!(doc.create_outlines(&[], &Style::default()).is_err());
        let twice = vec![(square(1, 0.0, 1.0), true), (square(1, 5.0, 1.0), true)];
        assert!(doc.create_outlines(&twice, &Style::default()).is_err());
        assert_eq!(doc.object_ids().len(), 0);
    }
}
