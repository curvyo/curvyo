//! Replacing one object by a primitive in its place (`specs/0158-pen-display` slice 5 criteria 1,
//! 2; ADR 0095 amendment H4): the step "Convert to shape" after a recognised Pencil stroke.

use crate::document::{Document, OBJECTS_TREE};
use crate::objects::ObjectEditError;
use crate::path_model::NodeId;
use crate::paths::tree_id_of;
use crate::primitive_model::Shape;
use crate::replace::{doomed_leaves, refuse_sketches};
use crate::style_model::Style;
use crate::units::Angle;

impl Document {
    /// Replaces `object` by a new primitive of `shape`, turned by `rotation` about its frame's
    /// centre, with `style`, directly after `object` in its parent's stacking order, in **one
    /// commit** labelled `label`. The new primitive has a new id; `object` is deleted. Every
    /// check runs before the first write, so a refusal changes nothing.
    ///
    /// # Errors
    /// [`ObjectEditError::NoSuchObject`] if `object` is not a live leaf;
    /// [`ObjectEditError::InvalidConversion`] if it is a sketch.
    ///
    /// # Panics
    /// Does not panic in practice: every write goes to the node this call creates or to the one
    /// it just resolved.
    pub fn replace_with_primitive(
        &self,
        object: NodeId,
        shape: Shape,
        rotation: Angle,
        style: &Style,
        label: &str,
    ) -> Result<NodeId, ObjectEditError> {
        let tree = self.loro().get_tree(OBJECTS_TREE);
        let doomed = doomed_leaves(&tree, &[object])?;
        refuse_sketches(&tree, &doomed)?;
        let id = self.create_primitive_uncommitted(shape, rotation);
        let new_tree_id = tree_id_of(id);
        // invariant: the node was just created.
        #[allow(clippy::unwrap_used)]
        crate::style_codec::write_style(&tree.get_meta(new_tree_id).unwrap(), style);
        tree.enable_fractional_index(0);
        // invariant: `object` was resolved live above, so its parent takes the new node.
        #[allow(clippy::unwrap_used)]
        tree.mov_after(new_tree_id, doomed[0]).unwrap();
        self.repair_clones_of_removed(&tree, &doomed);
        let parents = crate::group_tree::parents_of(&tree, &doomed);
        // invariant: `object` was confirmed present above.
        #[allow(clippy::unwrap_used)]
        tree.delete(doomed[0]).unwrap();
        // The primitive took the stroke's place in the same parent, so no group empties here; the
        // call keeps this command under the rule every deleting command follows.
        crate::groups::remove_emptied_groups(&tree, &parents);
        self.commit_with_label(label);
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AnchorId, EllipseFrame, NewAnchor, Point};

    fn stroke(doc: &Document) -> NodeId {
        let anchors = [
            NewAnchor::corner(AnchorId::new(1, 1), Point::new(0.0, 0.0)),
            NewAnchor::corner(AnchorId::new(1, 2), Point::new(10.0, 5.0)),
        ];
        doc.create_path(&anchors, false)
    }

    #[test]
    fn the_primitive_takes_the_place_and_the_style() {
        let doc = Document::new(1);
        let below = stroke(&doc);
        let replaced = stroke(&doc);
        let above = stroke(&doc);
        let mut style = Style::default();
        style.stroke.width = crate::Length::from_mm(1.7);
        style.fill.enabled = false;
        let shape = Shape::Ellipse {
            frame: EllipseFrame::from_corners(Point::new(0.0, 0.0), Point::new(20.0, 10.0)),
            arc: None,
            curve: crate::Curve::ELLIPSE_DEFAULT,
            rounded: crate::Rounded::ZERO,
        };
        let id = doc
            .replace_with_primitive(
                replaced,
                shape,
                Angle::from_radians(0.3),
                &style,
                "convert_to_shape",
            )
            .unwrap();
        assert_eq!(doc.object_ids(), vec![below, id, above]);
        let Some(crate::ObjectSnapshot::Primitive(primitive)) = doc.object(id) else {
            panic!("a primitive");
        };
        assert_eq!(primitive.style, style);
        assert!((primitive.rotation.as_radians() - 0.3).abs() < 1e-12);
        assert!(doc.object(replaced).is_none());
    }

    #[test]
    fn a_missing_object_is_refused_and_nothing_changes() {
        let doc = Document::new(1);
        let kept = stroke(&doc);
        let gone = stroke(&doc);
        doc.delete_objects(&[gone]).unwrap();
        let rect = Shape::Rect {
            bounds: crate::RectBounds::from_corners(Point::new(0.0, 0.0), Point::new(5.0, 5.0)),
            corner_radii: crate::CornerRadii::uniform(crate::Length::from_mm(0.0)),
        };
        let before = doc.object_ids();
        assert!(
            doc.replace_with_primitive(
                gone,
                rect,
                Angle::from_radians(0.0),
                &Style::default(),
                "x"
            )
            .is_err()
        );
        assert_eq!(doc.object_ids(), before);
        assert_eq!(before, vec![kept]);
    }
}
