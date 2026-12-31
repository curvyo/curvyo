//! What Remove small paths measures and removes: the bounding-box diagonal of each outline of a
//! selection, and the set a threshold takes away (`specs/0172-node-edit-overhaul` criteria 47 to
//! 56, ADR N6).
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use std::collections::HashSet;

use curvyo_document_core::{
    CurveKind, Document, NodeId, ObjectSnapshot, SmallPathRemoval, drawing_outline_of_rotated,
};
use curvyo_geometry_core::OutlineTriple;
use kurbo::Point as KPoint;

use crate::evaluate_path::evaluate_path;
use crate::object_bounds::anchors_bounds;
use crate::reverse_plan::inert;

/// A diagonal within this of the threshold counts as equal and stays (criterion 56).
const EQUAL_MM: f64 = 1e-9;

/// One measured object: the diagonal of each of its outlines, millimetres.
#[derive(Debug, Clone, PartialEq)]
struct Measured {
    leaf: NodeId,
    diagonals: Vec<f64>,
    /// Outlines can be dropped one by one (Bézier paths); else the object goes whole or stays.
    by_outline: bool,
}

/// A group that holds measured objects, with all its leaves and its parent group.
#[derive(Debug, Clone, PartialEq)]
struct Held {
    group: NodeId,
    parent: Option<NodeId>,
    leaves: Vec<NodeId>,
}

/// The measured selection; the threshold is applied by [`SmallPaths::plan`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SmallPaths {
    measured: Vec<Measured>,
    held: Vec<Held>,
    /// Selected groups that have no member.
    empty_groups: Vec<NodeId>,
    /// Anything of the selection is there at all (objects or empty groups).
    selected_any: bool,
    /// Outlines measured ("of 212 paths").
    pub total: usize,
    /// Objects skipped because they or a group or layer holding them is locked.
    pub locked: usize,
    /// Objects skipped because they or a group or layer holding them is hidden.
    pub hidden: usize,
}

/// What a threshold removes, for the preview, the counts and `Document::remove_small_paths`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SmallPathPlan {
    /// For `Document::remove_small_paths`.
    pub removal: SmallPathRemoval,
    /// Outlines removed ("Removes 14").
    pub removed: usize,
    /// Outlines measured ("of 212 paths").
    pub total: usize,
    /// Groups removed because no member is left, the outermost of each chain.
    pub groups_emptied: usize,
    /// The objects removed whole (the preview dims them).
    pub whole: Vec<NodeId>,
    /// The removed outlines as nodes with relative handles and whether each is closed, for the
    /// preview.
    pub drawn: Vec<(Vec<OutlineTriple>, bool)>,
}

/// The diagonal of the box of one outline's curves (true extent), millimetres.
fn diagonal(
    anchors: &[(
        curvyo_document_core::Point,
        curvyo_document_core::Vec2,
        curvyo_document_core::Vec2,
    )],
    closed: bool,
) -> f64 {
    let (min, max) = anchors_bounds(anchors, closed);
    KPoint::new(min.x, min.y).distance(KPoint::new(max.x, max.y))
}

/// The diagonals of an object's outlines, or `None` when it is not measured (text, images, code,
/// generated objects, clones, guides, curves that cannot be evaluated).
fn measure(document: &Document, leaf: NodeId) -> Option<Measured> {
    if document.is_generated(leaf) || document.guide_marking(&[leaf]).all_guides() {
        return None;
    }
    match document.object(leaf)? {
        ObjectSnapshot::Path(path) => {
            let by_outline = path.curve_kind == CurveKind::Bezier;
            let evaluated = evaluate_path(&path).ok()?;
            let diagonals: Vec<f64> = evaluated
                .subpaths()
                .map(|outline| {
                    let anchors: Vec<_> = outline
                        .anchors
                        .iter()
                        .map(|a| (a.point, a.handle_in, a.handle_out))
                        .collect();
                    diagonal(&anchors, outline.closed)
                })
                .collect();
            (!diagonals.is_empty()).then_some(Measured {
                leaf,
                diagonals,
                by_outline,
            })
        }
        object @ ObjectSnapshot::Primitive(_) => {
            let ObjectSnapshot::Primitive(primitive) = &object else {
                return None;
            };
            let outline = drawing_outline_of_rotated(&primitive.shape, object.rotation());
            let anchors: Vec<_> = outline
                .iter()
                .map(|a| (a.point, a.handle_in, a.handle_out))
                .collect();
            Some(Measured {
                leaf,
                diagonals: vec![diagonal(&anchors, outline.closed)],
                by_outline: false,
            })
        }
        _ => None,
    }
}

impl SmallPaths {
    /// Measures the objects of `selected` (groups searched at any depth, locked and hidden ones
    /// counted and left out).
    #[must_use]
    pub fn collect(document: &Document, selected: &[NodeId]) -> Self {
        let mut out = Self::default();
        let mut seen: HashSet<NodeId> = HashSet::new();
        let mut group_ids: Vec<NodeId> = Vec::new();
        for &id in selected {
            let leaves = document.leaves_of(id);
            if leaves.is_empty() && document.is_group(id) && !document.is_layer(id) {
                out.selected_any = true;
                let (locked, hidden) = inert(document, id);
                if locked {
                    out.locked += 1;
                } else if hidden {
                    out.hidden += 1;
                } else {
                    out.empty_groups.push(id);
                }
                continue;
            }
            for leaf in leaves {
                if !seen.insert(leaf) {
                    continue;
                }
                out.selected_any = true;
                let (locked, hidden) = inert(document, leaf);
                if locked {
                    out.locked += 1;
                    continue;
                }
                if hidden {
                    out.hidden += 1;
                    continue;
                }
                let Some(measured) = measure(document, leaf) else {
                    continue;
                };
                out.total += measured.diagonals.len();
                for group in document.ancestor_groups(leaf) {
                    if !group_ids.contains(&group) && !document.is_layer(group) {
                        group_ids.push(group);
                    }
                }
                out.measured.push(measured);
            }
        }
        out.held = group_ids
            .into_iter()
            .map(|group| Held {
                group,
                parent: document
                    .parent_node(group)
                    .filter(|&parent| document.is_group(parent) && !document.is_layer(parent)),
                leaves: document.leaves_of(group),
            })
            .collect();
        out
    }

    /// Whether the selection holds nothing at all (the bar does not open).
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        !self.selected_any
    }

    /// What a threshold of `millimetres` removes: an outline goes when the diagonal of its box is
    /// strictly less; an object goes when every outline does; a group goes when it is left with no
    /// member (or has none to begin with).
    #[must_use]
    pub fn plan(&self, document: &Document, millimetres: f64) -> SmallPathPlan {
        let mut plan = SmallPathPlan {
            total: self.total,
            ..SmallPathPlan::default()
        };
        let mut gone: HashSet<NodeId> = HashSet::new();
        for measured in &self.measured {
            let small: Vec<u32> = measured
                .diagonals
                .iter()
                .enumerate()
                .filter(|&(_, &d)| d < millimetres - EQUAL_MM)
                .map(|(i, _)| u32::try_from(i).unwrap_or(u32::MAX))
                .collect();
            if small.is_empty() {
                continue;
            }
            let everything = small.len() == measured.diagonals.len();
            if everything {
                plan.removal.objects.push(measured.leaf);
                plan.whole.push(measured.leaf);
                gone.insert(measured.leaf);
            } else if measured.by_outline {
                plan.removal.outlines.push((measured.leaf, small.clone()));
            } else {
                // A curve that cannot drop one outline stays unless every outline is small.
                continue;
            }
            plan.removed += small.len();
            plan.drawn
                .extend(Self::drawn_of(document, measured, &small));
        }
        let emptied: HashSet<NodeId> = self
            .held
            .iter()
            .filter(|held| {
                !held.leaves.is_empty() && held.leaves.iter().all(|leaf| gone.contains(leaf))
            })
            .map(|held| held.group)
            .collect();
        plan.groups_emptied = self
            .held
            .iter()
            .filter(|held| emptied.contains(&held.group))
            .filter(|held| held.parent.is_none_or(|parent| !emptied.contains(&parent)))
            .count()
            + self.empty_groups.len();
        plan.removal.objects.extend(&self.empty_groups);
        plan
    }

    /// The outlines `which` of `measured` as preview nodes.
    fn drawn_of(
        document: &Document,
        measured: &Measured,
        which: &[u32],
    ) -> Vec<(Vec<OutlineTriple>, bool)> {
        let triples = |anchors: &[(_, _, _)]| -> Vec<OutlineTriple> { anchors.to_vec() };
        match document.object(measured.leaf) {
            Some(ObjectSnapshot::Path(path)) => {
                let Ok(path) = evaluate_path(&path) else {
                    return Vec::new();
                };
                path.subpaths()
                    .enumerate()
                    .filter(|(i, _)| which.contains(&u32::try_from(*i).unwrap_or(u32::MAX)))
                    .map(|(_, outline)| {
                        let anchors: Vec<_> = outline
                            .anchors
                            .iter()
                            .map(|a| (a.point, a.handle_in, a.handle_out))
                            .collect();
                        (triples(&anchors), outline.closed)
                    })
                    .collect()
            }
            Some(object @ ObjectSnapshot::Primitive(_)) => {
                let ObjectSnapshot::Primitive(primitive) = &object else {
                    return Vec::new();
                };
                let outline = drawing_outline_of_rotated(&primitive.shape, object.rotation());
                let anchors: Vec<_> = outline
                    .iter()
                    .map(|a| (a.point, a.handle_in, a.handle_out))
                    .collect();
                vec![(triples(&anchors), outline.closed)]
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::{AnchorId, Length, NewAnchor, Point, RectBounds, Vec2};

    use super::*;

    fn square(document: &Document, first: u64, x: f64, size: f64) -> NodeId {
        let corners = [(0.0, 0.0), (size, 0.0), (size, size), (0.0, size)];
        let anchors: Vec<NewAnchor> = corners
            .iter()
            .zip(first..)
            .map(|(&(cx, cy), n)| NewAnchor::corner(AnchorId::new(1, n), Point::new(x + cx, cy)))
            .collect();
        document.create_path(&anchors, true)
    }

    fn plan_of(document: &Document, selected: &[NodeId], mm: f64) -> SmallPathPlan {
        SmallPaths::collect(document, selected).plan(document, mm)
    }

    /// AC 56: 0.3 and 0.4 mm squares and a 200 mm line at 0.5 mm: only the first goes.
    #[test]
    fn only_the_speck_goes() {
        let document = Document::new(1);
        let a = square(&document, 10, 0.0, 0.3);
        let b = square(&document, 20, 5.0, 0.4);
        let line = document.create_path(
            &[
                NewAnchor::corner(AnchorId::new(1, 30), Point::new(0.0, 20.0)),
                NewAnchor {
                    handle_in: Vec2::new(-30.0, 0.01),
                    handle_out: Vec2::new(30.0, 0.01),
                    ..NewAnchor::corner(AnchorId::new(1, 31), Point::new(200.0, 20.0))
                },
            ],
            false,
        );
        let plan = plan_of(&document, &[a, b, line], 0.5);
        assert_eq!(plan.removal.objects, vec![a]);
        assert_eq!((plan.removed, plan.total), (1, 3));
        assert_eq!(plan.drawn.len(), 1);
    }

    /// AC 49, 56: the diagonal equal to the threshold within 1e-9 mm stays; a single node goes at
    /// any threshold.
    #[test]
    fn strictly_less_and_single_nodes() {
        let document = Document::new(1);
        let b = square(&document, 20, 5.0, 0.4);
        let diagonal = libm::hypot(0.4_f64, 0.4);
        assert_eq!(plan_of(&document, &[b], diagonal).removal.objects, vec![]);
        assert_eq!(
            plan_of(&document, &[b], diagonal + 1e-9).removal.objects,
            vec![]
        );
        assert_eq!(
            plan_of(&document, &[b], diagonal + 1e-6).removal.objects,
            vec![b]
        );
        let dot = document.create_path(
            &[NewAnchor::corner(
                AnchorId::new(1, 60),
                Point::new(1.0, 1.0),
            )],
            false,
        );
        assert_eq!(plan_of(&document, &[dot], 0.001).removal.objects, vec![dot]);
    }

    /// AC 49: curves are measured by their true extent, not their control points.
    #[test]
    fn curves_use_their_true_extent() {
        let document = Document::new(1);
        let bump = document.create_path(
            &[
                NewAnchor {
                    handle_out: Vec2::new(0.0, 30.0),
                    ..NewAnchor::corner(AnchorId::new(1, 1), Point::new(0.0, 0.0))
                },
                NewAnchor {
                    handle_in: Vec2::new(0.0, 30.0),
                    ..NewAnchor::corner(AnchorId::new(1, 2), Point::new(0.1, 0.0))
                },
            ],
            false,
        );
        // the control points reach 30 mm but the curve only about 22 mm: not small at 10 mm
        assert_eq!(plan_of(&document, &[bump], 10.0).removal.objects, vec![]);
        assert_eq!(
            plan_of(&document, &[bump], 30.0).removal.objects,
            vec![bump]
        );
    }

    /// AC 51: each outline of a compound is measured; one left stays compound; all small removes
    /// the object.
    #[test]
    fn compound_outlines_are_measured_one_by_one() {
        let document = Document::new(1);
        let base = document.create_path(
            &[
                NewAnchor::corner(AnchorId::new(1, 1), Point::new(900.0, 900.0)),
                NewAnchor::corner(AnchorId::new(1, 2), Point::new(901.0, 900.0)),
            ],
            false,
        );
        let anchors = |first, x, size| {
            let corners = [(0.0, 0.0), (size, 0.0), (size, size), (0.0, size)];
            (
                corners
                    .iter()
                    .zip(first..)
                    .map(|(&(cx, cy), n)| {
                        NewAnchor::corner(AnchorId::new(1, n), Point::new(x + cx, cy))
                    })
                    .collect::<Vec<_>>(),
                true,
            )
        };
        let path = document
            .replace_with_path(
                &[base],
                base,
                &[
                    anchors(100, 0.0, 50.0),
                    anchors(200, 10.0, 0.2),
                    anchors(300, 30.0, 0.1),
                ],
                "combine_paths",
            )
            .unwrap();
        let plan = plan_of(&document, &[path], 0.5);
        assert_eq!(plan.removal.outlines, vec![(path, vec![1, 2])]);
        assert_eq!(plan.removal.objects, vec![]);
        assert_eq!((plan.removed, plan.total), (2, 3));
        let plan = plan_of(&document, &[path], 100.0);
        assert_eq!(plan.removal.objects, vec![path]);
        assert_eq!(plan.removal.outlines, vec![]);
        assert_eq!(plan.removed, 3);
    }

    /// AC 52, 53, 54: groups are measured by members and go when emptied; locked, hidden and
    /// non-path members are never removed; primitives are measured by their outline.
    #[test]
    fn groups_locked_hidden_and_primitives() {
        let document = Document::new(1);
        let a = square(&document, 10, 0.0, 0.1);
        let b = square(&document, 20, 3.0, 0.1);
        let keep = square(&document, 30, 6.0, 20.0);
        let locked = square(&document, 40, 9.0, 0.1);
        document.set_node_locked(&[locked], true).unwrap();
        let hidden = square(&document, 50, 12.0, 0.1);
        document.set_node_visible(&[hidden], false).unwrap();
        let tiny = document.create_rect(RectBounds {
            origin: Point::new(40.0, 0.0),
            width: Length::from_mm(0.2),
            height: Length::from_mm(0.2),
        });
        let emptied = document.group_objects(&[a, b]).unwrap();
        let mixed = document.group_objects(&[keep, tiny]).unwrap();
        let paths = SmallPaths::collect(&document, &[emptied, mixed, locked, hidden]);
        assert_eq!((paths.locked, paths.hidden), (1, 1));
        let plan = paths.plan(&document, 0.5);
        let removed = plan.removal.objects.clone();
        assert_eq!(removed.len(), 3);
        for id in [a, b, tiny] {
            assert!(removed.contains(&id));
        }
        assert_eq!(
            plan.groups_emptied, 1,
            "the group of two specks, not the mixed one"
        );
        assert!(!removed.contains(&locked) && !removed.contains(&hidden));
    }

    /// AC 47: nothing selected measures nothing.
    #[test]
    fn nothing_selected_is_empty() {
        let document = Document::new(1);
        square(&document, 10, 0.0, 0.1);
        assert!(SmallPaths::collect(&document, &[]).is_empty());
    }
}
