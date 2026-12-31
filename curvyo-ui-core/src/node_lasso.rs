//! Which anchors of the editing set a closed lasso line encloses
//! (`specs/0175-editing-basics/` criteria 23 to 25).
//!
//! The line is the freehand line of [`LassoLine`] closed back to the press by a straight
//! segment. An anchor is inside when it lies in the line's outer envelope (holes of overlapping
//! or self-crossing loops included, `specs/s4h2-select-lasso-area/adrs.md` L8), or within the
//! tolerance of the line. Handles and segments never take part. The touch test uses only
//! `+ - * /` and the envelope is integer arithmetic, so native and wasm builds agree.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use curvyo_document_core::{AnchorId, NodeId, PathSnapshot, Point, Tolerance};
use curvyo_geometry_core::LassoEnvelope;

use crate::lasso_line::LassoLine;
use crate::lasso_polygon::{line_bounds, on_line};
use crate::node_marquee::editing_set_anchors;
use crate::transform_drag::DragOrigin;

/// How far from the line an anchor may lie and still count as on it (criterion 23).
const LINE_TOLERANCE: Tolerance = Tolerance::from_mm(0.001);

/// A node lasso in flight: the line from the press, whether the drag has left the dead zone and
/// the anchors enclosed at the pointer's last valid position, computed once per pointer event
/// and read by the draw, the legend and the release.
#[derive(Debug, Clone)]
pub struct NodeLasso {
    line: LassoLine,
    current: Point,
    armed: bool,
    envelope: LassoEnvelope,
    inside: Vec<(NodeId, AnchorId)>,
}

impl NodeLasso {
    /// A press on nothing at `down_at` with the Alt key down: not armed until the pointer has
    /// left `dead_zone` around the press, so a release now is a click.
    #[must_use]
    pub fn new(down_at: Point, dead_zone: Tolerance) -> Self {
        Self {
            line: LassoLine::new(DragOrigin::new(down_at, dead_zone.as_mm(), false)),
            current: down_at,
            armed: false,
            envelope: LassoEnvelope::default(),
            inside: Vec::new(),
        }
    }

    /// The pointer is at `point`: records it, arms the lasso once it has left the dead zone (it
    /// stays armed) and while armed refreshes the enclosed anchors of `paths`. A point that is
    /// not finite is ignored.
    pub fn pointer_moved(&mut self, paths: &[PathSnapshot], point: Point) {
        if !(point.x.is_finite() && point.y.is_finite()) {
            return;
        }
        self.current = point;
        self.line.note(point);
        self.armed = self.armed || self.line.origin.is_active_at(point);
        if self.armed {
            let line = self.line.line_to(point);
            self.envelope = LassoEnvelope::of(&line);
            self.inside = anchors_in_lasso(paths, &line, &self.envelope, LINE_TOLERANCE);
        }
    }

    /// Whether the drag has left the dead zone: a release now applies the area, not a click.
    #[must_use]
    pub const fn armed(&self) -> bool {
        self.armed
    }

    /// The line so far, ending at the pointer (the overlay closes it back to the first point).
    #[must_use]
    pub fn line(&self) -> Vec<Point> {
        self.line.line_to(self.current)
    }

    /// The outer envelope of the line at the last pointer position (the overlay's fill); empty
    /// while not armed.
    #[must_use]
    pub const fn envelope(&self) -> &LassoEnvelope {
        &self.envelope
    }

    /// The anchors enclosed at the last pointer position, in document order; empty while not
    /// armed.
    #[must_use]
    pub fn inside(&self) -> &[(NodeId, AnchorId)] {
        &self.inside
    }
}

/// The anchors of `paths` that the closed `line` encloses, in document order (the order rule of
/// `node_marquee`): those in its `envelope` (made from the same `line`) and those within
/// `tolerance` of the line. Fewer than three points enclose no area: only anchors on the line
/// count then.
#[must_use]
pub fn anchors_in_lasso(
    paths: &[PathSnapshot],
    line: &[Point],
    envelope: &LassoEnvelope,
    tolerance: Tolerance,
) -> Vec<(NodeId, AnchorId)> {
    let Some(bounds) = line_bounds(line, tolerance) else {
        return Vec::new();
    };
    editing_set_anchors(paths)
        .filter(|(_, anchor)| {
            let p = anchor.point;
            bounds.contains(p) && (on_line(line, p, tolerance) || envelope.contains(p))
        })
        .map(|(path, anchor)| (path, anchor.id))
        .collect()
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::{Document, NewAnchor};

    use super::*;

    const TOL: Tolerance = Tolerance::from_mm(0.001);

    fn pt(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn path(document: &Document, tag: u64, points: &[(f64, f64)], closed: bool) -> PathSnapshot {
        let anchors: Vec<NewAnchor> = points
            .iter()
            .enumerate()
            .map(|(i, &(x, y))| NewAnchor::corner(AnchorId::new(tag, i as u64), pt(x, y)))
            .collect();
        let id = document.create_path(&anchors, closed);
        document.path(id).unwrap()
    }

    fn inside_of(
        paths: &[PathSnapshot],
        line: &[Point],
        tolerance: Tolerance,
    ) -> Vec<(NodeId, AnchorId)> {
        anchors_in_lasso(paths, line, &LassoEnvelope::of(line), tolerance)
    }

    fn ids(result: &[(NodeId, AnchorId)]) -> Vec<AnchorId> {
        result.iter().map(|&(_, a)| a).collect()
    }

    fn want(locals: &[u64]) -> Vec<AnchorId> {
        locals.iter().map(|&i| AnchorId::new(1, i)).collect()
    }

    fn points(list: &[(f64, f64)]) -> Vec<Point> {
        list.iter().map(|&(x, y)| pt(x, y)).collect()
    }

    fn row(document: &Document) -> Vec<PathSnapshot> {
        vec![path(
            document,
            1,
            &[(0.0, 0.0), (10.0, 0.0), (20.0, 0.0), (30.0, 0.0)],
            false,
        )]
    }

    #[test]
    fn a_triangle_encloses_the_anchors_inside_it() {
        let document = Document::new(1);
        let paths = row(&document);
        let triangle = points(&[(5.0, -5.0), (25.0, -5.0), (15.0, 8.0)]);
        assert_eq!(ids(&inside_of(&paths, &triangle, TOL)), want(&[1, 2]));
    }

    #[test]
    fn a_concave_l_leaves_the_notch_out() {
        let document = Document::new(1);
        let paths = vec![path(
            &document,
            1,
            &[(2.0, 2.0), (8.0, 8.0), (2.0, 8.0)],
            false,
        )];
        // An L whose notch is the upper right square: (8, 8) lies in the notch.
        let l = points(&[
            (0.0, 0.0),
            (10.0, 0.0),
            (10.0, 5.0),
            (5.0, 5.0),
            (5.0, 10.0),
            (0.0, 10.0),
        ]);
        assert_eq!(ids(&inside_of(&paths, &l, TOL)), want(&[0, 2]));
    }

    #[test]
    fn a_figure_eight_leaves_the_crossing_hole_out() {
        let document = Document::new(1);
        // A bow-tie: both lobes are inside, the waist point (5, 5) is on the crossing.
        let paths = vec![path(
            &document,
            1,
            &[(2.0, 5.0), (8.0, 5.0), (5.0, 9.0), (5.0, -3.0)],
            false,
        )];
        let bow = points(&[(0.0, 0.0), (10.0, 10.0), (10.0, 0.0), (0.0, 10.0)]);
        // Left and right lobes of the bow-tie hold (2, 5) and (8, 5); (5, 9) and (5, -3) are
        // in the top and bottom triangles, which the crossing leaves outside.
        assert_eq!(ids(&inside_of(&paths, &bow, TOL)), want(&[0, 1]));
    }

    #[test]
    fn an_anchor_on_the_line_counts_inside() {
        let document = Document::new(1);
        let paths = row(&document);
        let square = points(&[(10.0, -5.0), (20.0, -5.0), (20.0, 5.0), (10.0, 5.0)]);
        assert_eq!(ids(&inside_of(&paths, &square, TOL)), want(&[1, 2]));
        let shifted = points(&[(10.0005, -5.0), (20.0, -5.0), (20.0, 5.0), (10.0005, 5.0)]);
        assert_eq!(
            ids(&inside_of(&paths, &shifted, TOL)),
            want(&[1, 2]),
            "within 0.001 mm of the line"
        );
        let apart = points(&[(10.01, -5.0), (20.0, -5.0), (20.0, 5.0), (10.01, 5.0)]);
        assert_eq!(ids(&inside_of(&paths, &apart, TOL)), want(&[2]));
    }

    #[test]
    fn handles_and_segments_never_count() {
        let document = Document::new(1);
        let id = document.create_path(
            &[
                NewAnchor {
                    id: AnchorId::new(1, 0),
                    point: pt(0.0, 0.0),
                    handle_in: curvyo_document_core::Vec2::ZERO,
                    handle_out: curvyo_document_core::Vec2::new(10.0, 0.0),
                    kind: curvyo_document_core::AnchorKind::Corner,
                },
                NewAnchor::corner(AnchorId::new(1, 1), pt(40.0, 0.0)),
            ],
            false,
        );
        let paths = vec![document.path(id).unwrap()];
        // The area holds the first handle and the middle of the segment, no anchor.
        let area = points(&[(8.0, -2.0), (20.0, -2.0), (20.0, 2.0), (8.0, 2.0)]);
        assert_eq!(inside_of(&paths, &area, TOL), vec![]);
    }

    #[test]
    fn every_outline_of_a_compound_path_takes_part_in_order() {
        let document = Document::new(1);
        let a = path(&document, 1, &[(0.0, 0.0), (10.0, 0.0)], false);
        let b = path(&document, 2, &[(20.0, 0.0), (30.0, 0.0)], false);
        let area = points(&[(-1.0, -1.0), (25.0, -1.0), (25.0, 1.0), (-1.0, 1.0)]);
        let result = inside_of(&[a.clone(), b.clone()], &area, TOL);
        assert_eq!(
            result,
            vec![
                (a.id, AnchorId::new(1, 0)),
                (a.id, AnchorId::new(1, 1)),
                (b.id, AnchorId::new(2, 0))
            ]
        );
    }

    #[test]
    fn no_anchor_and_a_line_with_no_area_give_empty() {
        let document = Document::new(1);
        let paths = row(&document);
        assert_eq!(
            inside_of(&[], &points(&[(0.0, 0.0), (1.0, 1.0)]), TOL),
            vec![]
        );
        assert_eq!(
            inside_of(&paths, &points(&[(50.0, 50.0), (60.0, 60.0)]), TOL),
            vec![]
        );
        assert_eq!(inside_of(&paths, &[], TOL), vec![]);
        assert_eq!(
            inside_of(&paths, &points(&[(f64::NAN, 0.0), (1.0, 1.0)]), TOL),
            vec![]
        );
    }

    #[test]
    fn the_lasso_arms_past_the_dead_zone_and_tracks_the_line() {
        let document = Document::new(1);
        let paths = row(&document);
        let mut lasso = NodeLasso::new(pt(5.0, -5.0), Tolerance::from_mm(3.0));
        lasso.pointer_moved(&paths, pt(6.0, -4.0));
        assert!(!lasso.armed());
        lasso.pointer_moved(&paths, pt(25.0, -5.0));
        lasso.pointer_moved(&paths, pt(15.0, 8.0));
        assert!(lasso.armed());
        assert_eq!(ids(lasso.inside()), want(&[1, 2]));
        assert_eq!(lasso.line().last(), Some(&pt(15.0, 8.0)));
        lasso.pointer_moved(&paths, pt(f64::NAN, 1.0));
        assert_eq!(lasso.line().last(), Some(&pt(15.0, 8.0)));
    }

    /// `s4h2` L8 (customer photo, replaces the even-odd rule): an anchor in the hole of
    /// overlapping loops is inside, the fill has no gap.
    #[test]
    fn an_anchor_in_the_hole_of_overlapping_loops_is_inside() {
        let document = Document::new(1);
        // Three loops round the origin; (0, 0) is in the innermost hole, (-24, 0) between loops.
        let spiral: Vec<Point> = (0..600)
            .map(|i| {
                let t = f64::from(i) / 600.0;
                let a = 3.0 * std::f64::consts::TAU * t;
                let r = 10.0 + 30.0 * t;
                pt(r * libm::cos(a), r * libm::sin(a))
            })
            .collect();
        let paths = vec![path(
            &document,
            1,
            &[(0.0, 0.0), (-24.0, 0.0), (80.0, 0.0)],
            false,
        )];
        assert_eq!(ids(&inside_of(&paths, &spiral, TOL)), want(&[0, 1]));
    }

    #[test]
    fn an_anchor_inside_the_donut_path_is_inside() {
        let document = Document::new(1);
        let ring = |r: f64, n: i32| -> Vec<Point> {
            (0..n)
                .map(|i| {
                    let a = std::f64::consts::TAU * f64::from(i) / f64::from(n);
                    pt(r * libm::cos(a), r * libm::sin(a))
                })
                .collect()
        };
        let mut donut = ring(30.0, 200);
        donut.extend(ring(10.0, 100));
        let paths = vec![path(
            &document,
            1,
            &[(0.0, 0.0), (20.0, 0.0), (45.0, 0.0)],
            false,
        )];
        assert_eq!(ids(&inside_of(&paths, &donut, TOL)), want(&[0, 1]));
    }
}
