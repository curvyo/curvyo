//! The command that gives several paths new nodes in place (Simplify, ADR 0110 decision 7).

use std::collections::{HashMap, HashSet};

use crate::document::Document;
use crate::path_codec::{anchor_map_at, insert_anchor_at};
use crate::path_extend::write_changed;
use crate::path_model::{AnchorId, NewAnchor, NodeId, PathEditError};
use crate::subpath_codec::all_anchor_lists;

/// The new nodes of one outline of a path, the caller's ids already minted.
#[derive(Debug, Clone, PartialEq)]
pub struct OutlineRewrite {
    /// The outline's number in storage order, `0` for the first.
    pub outline: u32,
    /// The nodes in path order. An id the outline holds keeps its node (only the fields that
    /// differ are written, and the kept ids stay in their relative order); other ids are new, and
    /// an id missing from here is deleted.
    pub anchors: Vec<NewAnchor>,
}

/// The outlines of one path to rewrite; open and closed stay as they are.
#[derive(Debug, Clone, PartialEq)]
pub struct PathRewrite {
    /// The path, Bézier curves.
    pub path: NodeId,
    /// The outlines to give new nodes; the others are not touched.
    pub outlines: Vec<OutlineRewrite>,
}

impl Document {
    /// Rewrites the named outlines of the named paths as one commit labelled `label`. Id, style,
    /// transform, name, place in the stack and the width points stay as they are.
    ///
    /// # Errors
    /// Everything is checked before the first write: [`PathEditError::NoSuchPath`] /
    /// [`PathEditError::NoSuchAnchor`] for a path or outline that is gone,
    /// [`PathEditError::NeedsConversion`] for non-Bézier curves,
    /// [`PathEditError::DuplicateAnchorId`] for an id used twice or one that sits on another
    /// outline, [`PathEditError::NotExtendable`] for kept ids in a different order, and
    /// [`PathEditError::TooFewToClose`] for a closed outline with fewer than three nodes (an open
    /// one needs two).
    ///
    /// # Panics
    /// Never: every write names an index found in the snapshot read at the start.
    pub fn rewrite_outlines(
        &self,
        rewrites: &[PathRewrite],
        label: &'static str,
    ) -> Result<(), PathEditError> {
        self.check_rewrites(rewrites)?;
        self.write_rewrites(rewrites)?;
        self.commit_with_label(label);
        Ok(())
    }

    /// Checks `rewrites` against the document without writing (see
    /// [`Document::rewrite_outlines`] for the errors).
    pub(crate) fn check_rewrites(&self, rewrites: &[PathRewrite]) -> Result<(), PathEditError> {
        for rewrite in rewrites {
            let path = self.path(rewrite.path).ok_or(PathEditError::NoSuchPath)?;
            if !path.curve_kind.is_bezier() {
                return Err(PathEditError::NeedsConversion);
            }
            let outlines: Vec<_> = path.subpaths().collect();
            let mut elsewhere: HashSet<AnchorId> = HashSet::new();
            let mut touched: HashSet<usize> = HashSet::new();
            for edit in &rewrite.outlines {
                if !touched.insert(edit.outline as usize) {
                    return Err(PathEditError::DuplicateAnchorId);
                }
                if edit.outline as usize >= outlines.len() {
                    return Err(PathEditError::NoSuchAnchor);
                }
            }
            for (index, outline) in outlines.iter().enumerate() {
                if !touched.contains(&index) {
                    elsewhere.extend(outline.anchors.iter().map(|a| a.id));
                }
            }
            for edit in &rewrite.outlines {
                let old = outlines[edit.outline as usize];
                let minimum = if old.closed { 3 } else { 2 };
                if edit.anchors.len() < minimum {
                    return Err(PathEditError::TooFewToClose);
                }
                let before: HashMap<AnchorId, usize> = old
                    .anchors
                    .iter()
                    .enumerate()
                    .map(|(i, a)| (a.id, i))
                    .collect();
                let mut seen = HashSet::new();
                let mut last_kept: Option<usize> = None;
                for anchor in &edit.anchors {
                    if !seen.insert(anchor.id) || elsewhere.contains(&anchor.id) {
                        return Err(PathEditError::DuplicateAnchorId);
                    }
                    if let Some(&position) = before.get(&anchor.id) {
                        if last_kept.is_some_and(|last| position < last) {
                            return Err(PathEditError::NotExtendable);
                        }
                        last_kept = Some(position);
                    }
                }
                elsewhere.extend(edit.anchors.iter().map(|a| a.id));
                elsewhere.extend(old.anchors.iter().map(|a| a.id));
            }
        }
        Ok(())
    }

    /// Writes rewrites that [`Document::check_rewrites`] accepted, uncommitted.
    pub(crate) fn write_rewrites(&self, rewrites: &[PathRewrite]) -> Result<(), PathEditError> {
        for rewrite in rewrites {
            // invariant: the path was found and is a path above.
            #[allow(clippy::unwrap_used)]
            let snapshot = self.path(rewrite.path).unwrap();
            let (meta, _) = self.path_parts(rewrite.path)?;
            let lists = all_anchor_lists(&meta);
            let placement = crate::path_placement::PathPlacement::of(&meta);
            let outlines: Vec<_> = snapshot.subpaths().collect();
            for edit in &rewrite.outlines {
                let list = &lists[edit.outline as usize];
                let old = outlines[edit.outline as usize];
                let wanted: HashMap<AnchorId, &NewAnchor> =
                    edit.anchors.iter().map(|a| (a.id, a)).collect();
                for (index, anchor) in old.anchors.iter().enumerate() {
                    if let Some(new) = wanted.get(&anchor.id) {
                        write_changed(&anchor_map_at(list, index), anchor, new, placement);
                    }
                }
                for (index, anchor) in old.anchors.iter().enumerate().rev() {
                    if !wanted.contains_key(&anchor.id) {
                        // invariant: the index is below the list's length.
                        #[allow(clippy::unwrap_used)]
                        list.delete(index, 1).unwrap();
                    }
                }
                let kept: HashSet<AnchorId> = old.anchors.iter().map(|a| a.id).collect();
                for (position, anchor) in edit.anchors.iter().enumerate() {
                    if !kept.contains(&anchor.id) {
                        insert_anchor_at(list, position, anchor, placement);
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::unwrap_used,
    clippy::float_cmp
)]
mod tests {
    use super::*;
    use crate::path_model::AnchorKind;
    use crate::units::{Point, Vec2};

    fn line(first: u64, count: u64) -> Vec<NewAnchor> {
        (0..count)
            .map(|k| NewAnchor::corner(AnchorId::new(1, first + k), Point::new(k as f64, 0.0)))
            .collect()
    }

    fn ids(document: &Document, path: NodeId) -> Vec<u64> {
        document
            .path(path)
            .unwrap()
            .anchors
            .iter()
            .map(|a| a.id.as_u128() as u64)
            .collect()
    }

    fn undo(d: &Document) {
        let last = d.own_steps().last().unwrap().step;
        d.undo_step(last).unwrap();
    }

    /// AC 40, 43: kept ids stay, others go or arrive, one undo restores anchors and kinds.
    #[test]
    fn kept_ids_stay_and_one_undo_restores_everything() {
        let document = Document::new(1);
        let path = document.create_path(&line(1, 5), false);
        let before = document.path(path).unwrap();
        let steps = document.own_steps().len();
        let mut kept = before.anchors[0];
        kept.handle_out = Vec2::new(0.5, 0.5);
        kept.kind = AnchorKind::Asymmetric;
        let new = NewAnchor {
            id: AnchorId::new(1, 50),
            point: Point::new(2.0, 0.1),
            handle_in: Vec2::new(-1.0, 0.0),
            handle_out: Vec2::new(1.0, 0.0),
            kind: AnchorKind::Asymmetric,
        };
        let last = before.anchors[4];
        document
            .rewrite_outlines(
                &[PathRewrite {
                    path,
                    outlines: vec![OutlineRewrite {
                        outline: 0,
                        anchors: vec![kept, new, last],
                    }],
                }],
                "simplify_paths",
            )
            .unwrap();
        assert_eq!(ids(&document, path), vec![1, 50, 5]);
        let after = document.path(path).unwrap();
        assert_eq!(after.anchors[0].handle_out, Vec2::new(0.5, 0.5));
        assert_eq!(after.anchors[1].point, Point::new(2.0, 0.1));
        assert_eq!(document.own_steps().len(), steps + 1);
        assert_eq!(document.own_steps().last().unwrap().label, "simplify_paths");
        undo(&document);
        assert_eq!(document.path(path).unwrap().anchors, before.anchors);
    }

    /// A refusal leaves the document untouched, also for the paths before the bad one.
    #[test]
    fn a_refusal_writes_nothing() {
        let document = Document::new(1);
        let first = document.create_path(&line(1, 5), false);
        let second = document.create_path(&line(10, 5), false);
        let before = document.path(first).unwrap();
        let good = PathRewrite {
            path: first,
            outlines: vec![OutlineRewrite {
                outline: 0,
                anchors: vec![before.anchors[0], before.anchors[4]],
            }],
        };
        let one_node = PathRewrite {
            path: second,
            outlines: vec![OutlineRewrite {
                outline: 0,
                anchors: vec![NewAnchor::corner(
                    AnchorId::new(1, 10),
                    Point::new(0.0, 0.0),
                )],
            }],
        };
        assert_eq!(
            document.rewrite_outlines(&[good, one_node], "simplify_paths"),
            Err(PathEditError::TooFewToClose)
        );
        assert_eq!(ids(&document, first), vec![1, 2, 3, 4, 5]);
        assert_eq!(ids(&document, second), vec![10, 11, 12, 13, 14]);
    }

    /// Kept ids in another order, a duplicate id and a wrong outline are refused.
    #[test]
    fn order_duplicates_and_outlines_are_checked() {
        let document = Document::new(1);
        let path = document.create_path(&line(1, 4), false);
        let a = document.path(path).unwrap().anchors;
        let rewrite = |anchors: Vec<NewAnchor>, outline: u32| PathRewrite {
            path,
            outlines: vec![OutlineRewrite { outline, anchors }],
        };
        assert_eq!(
            document.rewrite_outlines(&[rewrite(vec![a[2], a[1]], 0)], "x"),
            Err(PathEditError::NotExtendable)
        );
        assert_eq!(
            document.rewrite_outlines(&[rewrite(vec![a[0], a[0], a[1]], 0)], "x"),
            Err(PathEditError::DuplicateAnchorId)
        );
        assert_eq!(
            document.rewrite_outlines(&[rewrite(vec![a[0], a[1]], 3)], "x"),
            Err(PathEditError::NoSuchAnchor)
        );
        assert_eq!(ids(&document, path), vec![1, 2, 3, 4]);
    }

    /// A closed outline of a compound path rewrites by itself and the other outline is untouched.
    #[test]
    fn a_compound_outline_rewrites_alone_and_width_points_stay() {
        let document = Document::new(1);
        let base = document.create_path(&line(90, 2), false);
        let square = |first: u64| {
            (
                (0..6)
                    .map(|k| {
                        NewAnchor::corner(
                            AnchorId::new(1, first + k),
                            Point::new(k as f64, (k % 2) as f64),
                        )
                    })
                    .collect::<Vec<_>>(),
                true,
            )
        };
        let path = document
            .replace_with_path(&[base], base, &[square(10), square(20)], "combine_paths")
            .unwrap();
        let snapshot = document.path(path).unwrap();
        let hole = snapshot.extra_subpaths[0].anchors.clone();
        document
            .rewrite_outlines(
                &[PathRewrite {
                    path,
                    outlines: vec![OutlineRewrite {
                        outline: 1,
                        anchors: vec![hole[0], hole[2], hole[4]],
                    }],
                }],
                "simplify_paths",
            )
            .unwrap();
        let after = document.path(path).unwrap();
        assert_eq!(after.anchors, snapshot.anchors);
        assert_eq!(after.extra_subpaths[0].anchors.len(), 3);
        assert!(after.extra_subpaths[0].closed);
    }
}
