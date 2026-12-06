//! Spatial pruning of finite snapping geometry.
use super::{Point, SnapTarget, TargetAxis};

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Index {
    vertical: Vec<(f64, usize)>,
    horizontal: Vec<(f64, usize)>,
    points: Option<Box<Branch>>,
}
#[derive(Debug, Clone, PartialEq)]
struct Branch {
    bounds: (Point, Point),
    content: Content,
}
#[derive(Debug, Clone, PartialEq)]
enum Content {
    Leaf(Vec<usize>),
    Split(Box<Branch>, Box<Branch>),
}
/// What the tree reads of one target, side by side in memory: its point and its box (a curve's
/// extent, a point itself). A build visits every target once per level; reading them from the
/// target list, an eighth as dense, was most of its time.
#[derive(Clone, Copy)]
struct Place {
    point: Point,
    bounds: (Point, Point),
}

impl Place {
    fn of(target: &SnapTarget) -> Self {
        Self {
            point: target.point,
            bounds: if target.curve.is_some() {
                target.extent
            } else {
                (target.point, target.point)
            },
        }
    }
}

/// The box around the targets `ids` name.
fn bounds_of(ids: &[usize], places: &[Place]) -> (Point, Point) {
    ids.iter().fold(
        (
            Point::new(f64::INFINITY, f64::INFINITY),
            Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
        ),
        |(lo, hi), &id| {
            let (a, b) = places[id].bounds;
            (
                Point::new(lo.x.min(a.x), lo.y.min(a.y)),
                Point::new(hi.x.max(b.x), hi.y.max(b.y)),
            )
        },
    )
}

/// The most targets a leaf holds.
const LEAF: usize = 8;

impl Branch {
    fn build(mut ids: Vec<usize>, places: &[Place]) -> Self {
        let bounds = bounds_of(&ids, places);
        let content = if ids.len() <= LEAF {
            Content::Leaf(ids)
        } else {
            let x = bounds.1.x - bounds.0.x >= bounds.1.y - bounds.0.y;
            let order = |&a: &usize, &b: &usize| {
                let pa = places[a].point;
                let pb = places[b].point;
                (if x { pa.x } else { pa.y })
                    .total_cmp(&if x { pb.x } else { pb.y })
                    .then(a.cmp(&b))
            };
            // The halves a full sort would give, without sorting inside them: a half that
            // splits again orders itself, and a half that is a leaf is sorted below, so the tree
            // is the one a sort at every level builds.
            let middle = ids.len() / 2;
            ids.select_nth_unstable_by(middle, order);
            let mut right = ids.split_off(middle);
            for half in [&mut ids, &mut right] {
                if half.len() <= LEAF {
                    half.sort_unstable_by(order);
                }
            }
            Content::Split(
                Box::new(Self::build(ids, places)),
                Box::new(Self::build(right, places)),
            )
        };
        Self { bounds, content }
    }
    fn query(&self, p: Point, radius: f64, result: &mut Vec<usize>) {
        if self.bounds.1.x < p.x - radius
            || self.bounds.0.x > p.x + radius
            || self.bounds.1.y < p.y - radius
            || self.bounds.0.y > p.y + radius
        {
            return;
        }
        match &self.content {
            Content::Leaf(ids) => result.extend(ids),
            Content::Split(left, right) => {
                left.query(p, radius, result);
                right.query(p, radius, result);
            }
        }
    }
}
impl Index {
    pub(super) fn build(entries: &[SnapTarget]) -> Self {
        let mut index = Self::default();
        let mut points = Vec::new();
        for (id, target) in entries.iter().enumerate() {
            match target.axis {
                TargetAxis::Vertical => index.vertical.push((target.point.x, id)),
                TargetAxis::Horizontal => index.horizontal.push((target.point.y, id)),
                TargetAxis::Both => points.push(id),
            }
        }
        for lines in [&mut index.vertical, &mut index.horizontal] {
            lines.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        }
        if !points.is_empty() {
            let places: Vec<Place> = entries.iter().map(Place::of).collect();
            index.points = Some(Box::new(Branch::build(points, &places)));
        }
        index
    }
    pub(super) fn lines(&self, axis: TargetAxis, value: f64, radius: f64) -> &[(f64, usize)] {
        let lines = if axis == TargetAxis::Vertical {
            &self.vertical
        } else {
            &self.horizontal
        };
        let start = lines.partition_point(|p| p.0 < value - radius);
        let end = lines.partition_point(|p| p.0 <= value + radius);
        &lines[start..end]
    }
    pub(super) fn points(&self, point: Point, radius: f64) -> Vec<usize> {
        let mut result = Vec::new();
        if let Some(root) = &self.points {
            root.query(point, radius, &mut result);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapping::TargetKind;

    /// The tree as a full sort at every level builds it: the rule the index is defined by.
    fn sorted(mut ids: Vec<usize>, entries: &[SnapTarget]) -> Branch {
        let places: Vec<Place> = entries.iter().map(Place::of).collect();
        let bounds = bounds_of(&ids, &places);
        let content = if ids.len() <= LEAF {
            Content::Leaf(ids)
        } else {
            let x = bounds.1.x - bounds.0.x >= bounds.1.y - bounds.0.y;
            ids.sort_unstable_by(|&a, &b| {
                let (pa, pb) = (entries[a].point, entries[b].point);
                (if x { pa.x } else { pa.y })
                    .total_cmp(&if x { pb.x } else { pb.y })
                    .then(a.cmp(&b))
            });
            let right = ids.split_off(ids.len() / 2);
            Content::Split(
                Box::new(sorted(ids, entries)),
                Box::new(sorted(right, entries)),
            )
        };
        Branch { bounds, content }
    }

    #[test]
    fn the_tree_is_the_one_a_sort_at_every_level_builds() {
        // Points on a coarse lattice, so many share a coordinate and the order falls to the id.
        let mut state = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            #[allow(clippy::cast_precision_loss)]
            let value = (state % 40) as f64;
            value
        };
        for count in [0, 1, 8, 9, 17, 100, 1_000, 5_003] {
            let entries: Vec<SnapTarget> = (0..count)
                .map(|_| {
                    let point = Point::new(next() * 2.5, next() - 20.0);
                    SnapTarget::point(point, (point, point), TargetKind::Node)
                })
                .collect();
            let ids: Vec<usize> = (0..count).collect();
            let places: Vec<Place> = entries.iter().map(Place::of).collect();
            assert_eq!(
                Branch::build(ids.clone(), &places),
                sorted(ids, &entries),
                "{count} points"
            );
        }
    }
}
