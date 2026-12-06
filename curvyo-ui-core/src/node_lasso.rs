//! Which anchors of the editing set a closed lasso line encloses
//! (`specs/0175-editing-basics/` criteria 23 to 25).
//!
//! The line is the freehand line of [`LassoLine`] closed back to the press by a straight
//! segment. An anchor is inside when an even-odd crossing count says so, or when it lies
//! within the tolerance of the line. Handles and segments never take part. Only `+ - * /`
//! are used (no square root, no trigonometry), so native and wasm builds agree on every count.

use curvyo_document_core::{AnchorId, NodeId, PathSnapshot, Point, Tolerance};

use crate::lasso_line::LassoLine;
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
            self.inside = anchors_in_lasso(paths, &self.line.line_to(point), LINE_TOLERANCE);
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

    /// The anchors enclosed at the last pointer position, in document order; empty while not
    /// armed.
    #[must_use]
    pub fn inside(&self) -> &[(NodeId, AnchorId)] {
        &self.inside
    }
}

/// The anchors of `paths` that the closed `line` encloses, in document order (the order rule of
/// `node_marquee`), anchors within `tolerance` of the line included. Fewer than three points
/// enclose no area: only anchors on the line count then.
#[must_use]
pub fn anchors_in_lasso(
    paths: &[PathSnapshot],
    line: &[Point],
    tolerance: Tolerance,
) -> Vec<(NodeId, AnchorId)> {
    let Some(bounds) = line_bounds(line, tolerance) else {
        return Vec::new();
    };
    editing_set_anchors(paths)
        .filter(|(_, anchor)| {
            let p = anchor.point;
            bounds.contains(p) && (on_line(line, p, tolerance) || crosses_odd(line, p))
        })
        .map(|(path, anchor)| (path, anchor.id))
        .collect()
}

/// The bounding box of the line grown by the tolerance: the prefilter of every anchor.
struct Bounds {
    min: Point,
    max: Point,
}

impl Bounds {
    fn contains(&self, p: Point) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }
}

fn line_bounds(line: &[Point], tolerance: Tolerance) -> Option<Bounds> {
    let first = line.first()?;
    if line.iter().any(|p| !(p.x.is_finite() && p.y.is_finite())) {
        return None;
    }
    let grow = tolerance.as_mm().max(0.0);
    let (mut min, mut max) = (*first, *first);
    for p in line {
        min = Point::new(min.x.min(p.x), min.y.min(p.y));
        max = Point::new(max.x.max(p.x), max.y.max(p.y));
    }
    Some(Bounds {
        min: Point::new(min.x - grow, min.y - grow),
        max: Point::new(max.x + grow, max.y + grow),
    })
}

/// The edges of the closed line: each point to the next, the last back to the first.
fn edges(line: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    let count = line.len();
    (0..count).map(move |i| (line[i], line[(i + 1) % count]))
}

/// Even-odd: a ray to the right of `p` crosses an odd number of edges.
fn crosses_odd(line: &[Point], p: Point) -> bool {
    let mut inside = false;
    for (a, b) in edges(line) {
        if (a.y > p.y) != (b.y > p.y) {
            let x = a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y);
            if p.x < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// Whether `p` lies within `tolerance` of an edge of the closed line, compared as squares.
fn on_line(line: &[Point], p: Point, tolerance: Tolerance) -> bool {
    let limit = tolerance.as_mm() * tolerance.as_mm();
    edges(line).any(|(a, b)| distance_squared_to_edge(a, b, p) <= limit)
}

fn distance_squared_to_edge(a: Point, b: Point, p: Point) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let length_squared = dx * dx + dy * dy;
    let t = if length_squared > 0.0 {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / length_squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (cx, cy) = (a.x + t * dx - p.x, a.y + t * dy - p.y);
    cx * cx + cy * cy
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
        assert_eq!(
            ids(&anchors_in_lasso(&paths, &triangle, TOL)),
            want(&[1, 2])
        );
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
        assert_eq!(ids(&anchors_in_lasso(&paths, &l, TOL)), want(&[0, 2]));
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
        assert_eq!(ids(&anchors_in_lasso(&paths, &bow, TOL)), want(&[0, 1]));
    }

    #[test]
    fn an_anchor_on_the_line_counts_inside() {
        let document = Document::new(1);
        let paths = row(&document);
        let square = points(&[(10.0, -5.0), (20.0, -5.0), (20.0, 5.0), (10.0, 5.0)]);
        assert_eq!(ids(&anchors_in_lasso(&paths, &square, TOL)), want(&[1, 2]));
        let shifted = points(&[(10.0005, -5.0), (20.0, -5.0), (20.0, 5.0), (10.0005, 5.0)]);
        assert_eq!(
            ids(&anchors_in_lasso(&paths, &shifted, TOL)),
            want(&[1, 2]),
            "within 0.001 mm of the line"
        );
        let apart = points(&[(10.01, -5.0), (20.0, -5.0), (20.0, 5.0), (10.01, 5.0)]);
        assert_eq!(ids(&anchors_in_lasso(&paths, &apart, TOL)), want(&[2]));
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
        assert_eq!(anchors_in_lasso(&paths, &area, TOL), vec![]);
    }

    #[test]
    fn every_outline_of_a_compound_path_takes_part_in_order() {
        let document = Document::new(1);
        let a = path(&document, 1, &[(0.0, 0.0), (10.0, 0.0)], false);
        let b = path(&document, 2, &[(20.0, 0.0), (30.0, 0.0)], false);
        let area = points(&[(-1.0, -1.0), (25.0, -1.0), (25.0, 1.0), (-1.0, 1.0)]);
        let result = anchors_in_lasso(&[a.clone(), b.clone()], &area, TOL);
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
            anchors_in_lasso(&[], &points(&[(0.0, 0.0), (1.0, 1.0)]), TOL),
            vec![]
        );
        assert_eq!(
            anchors_in_lasso(&paths, &points(&[(50.0, 50.0), (60.0, 60.0)]), TOL),
            vec![]
        );
        assert_eq!(anchors_in_lasso(&paths, &[], TOL), vec![]);
        assert_eq!(
            anchors_in_lasso(&paths, &points(&[(f64::NAN, 0.0), (1.0, 1.0)]), TOL),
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
}
