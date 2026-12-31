//! The rewrites of Delete, keep shape: the selected nodes go and each joined run is replaced by
//! one cubic (`specs/0172-node-edit-overhaul` criterion 86, ADR note N14).
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use std::collections::HashSet;

use curvyo_document_core::{
    AnchorId, AnchorKind, NewAnchor, NodeId, OutlineRewrite, PathRewrite, PathSnapshot,
};
use curvyo_geometry_core::refit_run;

/// A deviation above this many millimetres is told to the maker.
pub const KEEP_SHAPE_NOTICE_MM: f64 = 0.05;

/// What a Delete, keep shape does.
#[derive(Debug, Clone, PartialEq)]
pub enum KeepShapeDelete {
    /// No selected node resolves on a Bézier path: nothing to do.
    Nothing,
    /// Only Spiro or B-spline paths are selected: they keep their nodes (the number of paths).
    KeptOnly(usize),
    /// An outline would drop below 2 nodes (open) or 3 (closed): nothing is deleted. Tells
    /// whether the outline that broke the floor is closed.
    Refused {
        /// The outline is closed (floor 3), else open (floor 2).
        closed: bool,
    },
    /// The rewrites, for `Document::rewrite_outlines`.
    Rewrites {
        /// The outlines with their nodes removed and their runs refitted.
        rewrites: Vec<PathRewrite>,
        /// The largest deviation of any refitted run, millimetres.
        deviation_mm: f64,
        /// Paths of the selection that kept their nodes (Spiro and B-spline paths have no
        /// handles to refit).
        kept_paths: usize,
    },
}

/// Plans the deletion of `nodes` keeping the shape.
#[must_use]
pub fn plan_keep_shape_delete(
    paths: &[PathSnapshot],
    nodes: &[(NodeId, AnchorId)],
) -> KeepShapeDelete {
    let mut rewrites = Vec::new();
    let mut deviation_mm: f64 = 0.0;
    let mut kept_paths = 0;
    let mut seen_paths: HashSet<NodeId> = HashSet::new();
    for path in paths {
        let doomed: HashSet<AnchorId> = nodes
            .iter()
            .filter(|(id, _)| *id == path.id)
            .map(|&(_, anchor)| anchor)
            .collect();
        if doomed.is_empty() || !seen_paths.insert(path.id) {
            continue;
        }
        if !path.curve_kind.is_bezier() {
            kept_paths += 1;
            continue;
        }
        let mut edits = Vec::new();
        for (index, outline) in path.subpaths().enumerate() {
            if !outline.anchors.iter().any(|a| doomed.contains(&a.id)) {
                continue;
            }
            let Some((anchors, worst)) =
                delete_in_outline(outline.anchors, outline.closed, &doomed)
            else {
                return KeepShapeDelete::Refused {
                    closed: outline.closed,
                };
            };
            deviation_mm = deviation_mm.max(worst);
            edits.push(OutlineRewrite {
                outline: u32::try_from(index).unwrap_or(u32::MAX),
                anchors,
            });
        }
        if !edits.is_empty() {
            rewrites.push(PathRewrite {
                path: path.id,
                outlines: edits,
            });
        }
    }
    if rewrites.is_empty() {
        return if kept_paths > 0 {
            KeepShapeDelete::KeptOnly(kept_paths)
        } else {
            KeepShapeDelete::Nothing
        };
    }
    KeepShapeDelete::Rewrites {
        rewrites,
        deviation_mm,
        kept_paths,
    }
}

/// The kept anchors of one outline with the runs refitted, and the largest deviation; `None`
/// when the floor would be broken.
fn delete_in_outline(
    anchors: &[NewAnchor],
    closed: bool,
    doomed: &HashSet<AnchorId>,
) -> Option<(Vec<NewAnchor>, f64)> {
    let count = anchors.len();
    let gone: Vec<bool> = anchors.iter().map(|a| doomed.contains(&a.id)).collect();
    let kept = gone.iter().filter(|&&g| !g).count();
    if kept < if closed { 3 } else { 2 } {
        return None;
    }
    let mut result: Vec<NewAnchor> = anchors.to_vec();
    let mut worst: f64 = 0.0;
    // Every kept node followed by a deleted run is the start of one refit.
    for p in (0..count).filter(|&p| !gone[p]) {
        let next = p + 1;
        if next >= count && !closed {
            continue;
        }
        if !gone[next % count] {
            continue;
        }
        let mut q = next;
        while gone[q % count] {
            q += 1;
            if q >= count && !closed {
                break;
            }
        }
        if q >= count && !closed {
            // The run reaches the open end: the end node goes with no cubic to replace it.
            continue;
        }
        let stretch: Vec<_> = (p..=q)
            .map(|k| {
                let a = anchors[k % count];
                (a.point, a.handle_in, a.handle_out)
            })
            .collect();
        let Some(fit) = refit_run(&stretch) else {
            continue;
        };
        worst = worst.max(fit.deviation_mm);
        let (start, end) = (p, q % count);
        result[start].handle_out = fit.handle_out;
        result[end].handle_in = fit.handle_in;
        for index in [start, end] {
            if result[index].kind == AnchorKind::Symmetric {
                result[index].kind = AnchorKind::Asymmetric;
            }
        }
    }
    let result = result
        .into_iter()
        .zip(&gone)
        .filter(|(_, g)| !**g)
        .map(|(a, _)| a)
        .collect();
    Some((result, worst))
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation
)]
mod tests {
    use curvyo_document_core::{Document, Point, Vec2};

    use super::*;

    fn arc(document: &Document) -> NodeId {
        let r = 50.0;
        let step: f64 = 22.5;
        let k = 4.0 / 3.0 * libm::tan((step * (core::f64::consts::PI / 180.0)) / 4.0) * r;
        let anchors: Vec<NewAnchor> = (0..5)
            .map(|i| {
                let a = (step * f64::from(i)) * (core::f64::consts::PI / 180.0);
                let t = Vec2::new(-libm::sin(a) * k, libm::cos(a) * k);
                NewAnchor {
                    id: AnchorId::new(1, u64::try_from(i).unwrap() + 1),
                    point: Point::new(r * libm::cos(a), r * libm::sin(a)),
                    handle_in: Vec2::new(-t.x, -t.y),
                    handle_out: t,
                    kind: AnchorKind::Symmetric,
                }
            })
            .collect();
        document.create_path(&anchors, false)
    }

    fn apply(document: &Document, plan: &KeepShapeDelete) {
        let KeepShapeDelete::Rewrites { rewrites, .. } = plan else {
            panic!("{plan:?}");
        };
        document
            .rewrite_outlines(rewrites, "delete_keep_shape")
            .unwrap();
    }

    /// AC 86: the apex of a 5-node arc goes, the others keep their ids, the shape stays within
    /// 0.05 mm and the untouched ends keep their outer handles.
    #[test]
    fn the_apex_of_an_arc_goes_and_the_shape_stays() {
        let document = Document::new(1);
        let path = arc(&document);
        let before = document.path(path).unwrap();
        let plan = plan_keep_shape_delete(
            std::slice::from_ref(&before),
            &[(path, AnchorId::new(1, 3))],
        );
        let KeepShapeDelete::Rewrites { deviation_mm, .. } = &plan else {
            panic!("{plan:?}");
        };
        assert!(*deviation_mm < KEEP_SHAPE_NOTICE_MM);
        apply(&document, &plan);
        let after = document.path(path).unwrap();
        let ids: Vec<u64> = after
            .anchors
            .iter()
            .map(|a| a.id.as_u128() as u64)
            .collect();
        assert_eq!(ids, vec![1, 2, 4, 5]);
        assert_eq!(after.anchors[0].handle_out, before.anchors[0].handle_out);
        assert_eq!(after.anchors[3].handle_in, before.anchors[4].handle_in);
    }

    /// AC 86: the floors refuse the whole delete; an end of an open path just goes.
    #[test]
    fn floors_refuse_and_ends_go() {
        let document = Document::new(1);
        let path = arc(&document);
        let snapshot = document.path(path).unwrap();
        let four: Vec<_> = (1..=4).map(|k| (path, AnchorId::new(1, k))).collect();
        assert_eq!(
            plan_keep_shape_delete(std::slice::from_ref(&snapshot), &four),
            KeepShapeDelete::Refused { closed: false }
        );
        let plan = plan_keep_shape_delete(&[snapshot], &[(path, AnchorId::new(1, 5))]);
        apply(&document, &plan);
        assert_eq!(document.path(path).unwrap().anchors.len(), 4);
        assert_eq!(
            plan_keep_shape_delete(&[], &[(path, AnchorId::new(1, 1))]),
            KeepShapeDelete::Nothing
        );
    }

    /// AC 86: a square corner cannot be fitted; the plan reports the true, large deviation; on a
    /// closed square the closing run wraps.
    #[test]
    fn a_square_corner_reports_the_deviation() {
        let document = Document::new(1);
        let anchors: Vec<NewAnchor> = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]
            .iter()
            .enumerate()
            .map(|(i, &(x, y))| NewAnchor::corner(AnchorId::new(1, i as u64 + 1), Point::new(x, y)))
            .collect();
        let path = document.create_path(&anchors, true);
        let snapshot = document.path(path).unwrap();
        let plan = plan_keep_shape_delete(
            std::slice::from_ref(&snapshot),
            &[(path, AnchorId::new(1, 3))],
        );
        let KeepShapeDelete::Rewrites { deviation_mm, .. } = &plan else {
            panic!("{plan:?}");
        };
        assert!(*deviation_mm > KEEP_SHAPE_NOTICE_MM);
        apply(&document, &plan);
        assert_eq!(document.path(path).unwrap().anchors.len(), 3);
        // The first node of a closed outline may go, the run wraps.
        let wrap = plan_keep_shape_delete(&[snapshot], &[(path, AnchorId::new(1, 1))]);
        apply(&document, &wrap);
        assert_eq!(document.path(path).unwrap().anchors.len(), 3);
    }
}
