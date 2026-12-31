//! The weeding paths of one operation (`specs/0159-cutting-plotter` criteria 105 to 107,
//! `adrs.md` PL34): a box around each design at Margin, merged where boxes meet, with weed lines
//! at Spacing inside it that keep Gap from every part and the box edge.

use curvyo_geometry_core::PointUm;

use crate::job::ItemPath;
use crate::weeding_options::Weeding;

/// Weed line pieces shorter than this are dropped, in µm (criterion 106).
pub const MIN_WEED_PIECE_UM: i64 = 2_000;
/// Boxes this close or closer are merged, in µm (`adrs.md` PL34: touching within 0.001 mm).
const TOUCH_UM: i64 = 1;

/// The weeding paths of an operation in the frame of its item paths.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WeedPaths {
    /// The weed line pieces, open, horizontal ones first, each box in turn.
    pub lines: Vec<Vec<PointUm>>,
    /// The boxes, closed rectangles from their top-left corner, clockwise on the page; empty
    /// with Box off.
    pub boxes: Vec<Vec<PointUm>>,
}

impl WeedPaths {
    /// Whether there is nothing to cut.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.boxes.is_empty()
    }
}

/// An axis-parallel rectangle in µm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rect {
    x0: i64,
    y0: i64,
    x1: i64,
    y1: i64,
}

impl Rect {
    fn grown(self, by: i64) -> Self {
        Self {
            x0: self.x0 - by,
            y0: self.y0 - by,
            x1: self.x1 + by,
            y1: self.y1 + by,
        }
    }

    fn meets(self, other: Self) -> bool {
        self.x0 <= other.x1 + TOUCH_UM
            && other.x0 <= self.x1 + TOUCH_UM
            && self.y0 <= other.y1 + TOUCH_UM
            && other.y0 <= self.y1 + TOUCH_UM
    }

    fn union(self, other: Self) -> Self {
        Self {
            x0: self.x0.min(other.x0),
            y0: self.y0.min(other.y0),
            x1: self.x1.max(other.x1),
            y1: self.y1.max(other.y1),
        }
    }

    fn transposed(self) -> Self {
        Self {
            x0: self.y0,
            y0: self.x0,
            x1: self.y1,
            y1: self.x1,
        }
    }
}

/// One design: its paths and its bounding box.
struct Design<'a> {
    paths: Vec<&'a ItemPath>,
    bounds: Rect,
}

/// The weeding paths of `items`, each the design key (criterion 105: the top-level item or group
/// it belongs to) with its paths, under `weeding` (criteria 105, 106). The designs keep the order
/// of their first item, so the result does not depend on anything but the input.
#[must_use]
pub fn weed_paths(items: &[(u32, &[ItemPath])], weeding: Weeding) -> WeedPaths {
    let mut out = WeedPaths::default();
    if !weeding.is_on() {
        return out;
    }
    let designs = designs(items);
    // invariant: the settings' ranges keep these far below i64's range.
    #[allow(clippy::cast_possible_truncation)]
    let um = |h: crate::Hundredths| h.um().round() as i64;
    let boxes = merged(&designs, um(weeding.margin));
    for (rect, members) in &boxes {
        if weeding.lines {
            let parts: Vec<&[&ItemPath]> = members
                .iter()
                .map(|&d| designs[d].paths.as_slice())
                .collect();
            let (spacing, gap) = (um(weeding.spacing), um(weeding.gap));
            if weeding.direction.horizontal() {
                out.lines
                    .extend(lines_in(*rect, &parts, (spacing, gap), false));
            }
            if weeding.direction.vertical() {
                out.lines
                    .extend(lines_in(*rect, &parts, (spacing, gap), true));
            }
        }
        if weeding.boxed {
            out.boxes.push(vec![
                PointUm::new(rect.x0, rect.y0),
                PointUm::new(rect.x1, rect.y0),
                PointUm::new(rect.x1, rect.y1),
                PointUm::new(rect.x0, rect.y1),
            ]);
        }
    }
    out
}

/// The designs of `items` in the order of their first item, without paths left out.
fn designs<'a>(items: &[(u32, &'a [ItemPath])]) -> Vec<Design<'a>> {
    let mut keys: Vec<u32> = Vec::new();
    let mut out: Vec<Design<'a>> = Vec::new();
    for &(key, paths) in items {
        for path in paths {
            let Some(bounds) = bounds_of(&path.points) else {
                continue;
            };
            if let Some(at) = keys.iter().position(|k| *k == key) {
                out[at].paths.push(path);
                out[at].bounds = out[at].bounds.union(bounds);
            } else {
                keys.push(key);
                out.push(Design {
                    paths: vec![path],
                    bounds,
                });
            }
        }
    }
    out
}

fn bounds_of(points: &[PointUm]) -> Option<Rect> {
    let first = points.first()?;
    Some(points.iter().fold(
        Rect {
            x0: first.x,
            y0: first.y,
            x1: first.x,
            y1: first.y,
        },
        |r, p| Rect {
            x0: r.x0.min(p.x),
            y0: r.y0.min(p.y),
            x1: r.x1.max(p.x),
            y1: r.y1.max(p.y),
        },
    ))
}

/// Each design's bounds grown by `margin`, merged into the bounds of their union while two meet,
/// with the designs each holds (criterion 105).
fn merged(designs: &[Design<'_>], margin: i64) -> Vec<(Rect, Vec<usize>)> {
    let mut boxes: Vec<(Rect, Vec<usize>)> = designs
        .iter()
        .enumerate()
        .map(|(index, d)| (d.bounds.grown(margin), vec![index]))
        .collect();
    let mut merged = true;
    while merged {
        merged = false;
        let mut at = 0;
        while at < boxes.len() {
            let mut other = at + 1;
            while other < boxes.len() {
                if boxes[at].0.meets(boxes[other].0) {
                    let (rect, members) = boxes.remove(other);
                    boxes[at].0 = boxes[at].0.union(rect);
                    boxes[at].1.extend(members);
                    merged = true;
                } else {
                    other += 1;
                }
            }
            at += 1;
        }
    }
    boxes
}

/// The weed line pieces inside `rect`, horizontal or with `vertical` along Y, at `spacing` from
/// the box's top (left) edge with the first at half a spacing, each clipped to the box's inside
/// less `gap` and to outside every part grown by `gap`, pieces under 2 mm dropped (criterion 106).
fn lines_in(
    rect: Rect,
    parts: &[&[&ItemPath]],
    (spacing, gap): (i64, i64),
    vertical: bool,
) -> Vec<Vec<PointUm>> {
    // A vertical line is a horizontal one with X and Y swapped.
    let flip = |p: PointUm| {
        if vertical { PointUm::new(p.y, p.x) } else { p }
    };
    let rect = if vertical { rect.transposed() } else { rect };
    let parts: Vec<Vec<(Vec<PointUm>, bool)>> = parts
        .iter()
        .map(|design| {
            design
                .iter()
                .map(|path| (path.points.iter().copied().map(flip).collect(), path.closed))
                .collect()
        })
        .collect();
    let mut out = Vec::new();
    let mut y = rect.y0 + spacing / 2;
    while y <= rect.y1 - gap {
        if y >= rect.y0 + gap {
            #[allow(clippy::cast_precision_loss)]
            let (lo, hi) = ((rect.x0 + gap) as f64, (rect.x1 - gap) as f64);
            #[allow(clippy::cast_precision_loss)]
            let blocked = blocked_on(&parts, y as f64, gap as f64);
            for (a, b) in free_pieces((lo, hi), blocked) {
                // invariant: the ends lie within the box, far inside i64's range.
                #[allow(clippy::cast_possible_truncation)]
                let (a, b) = (a.ceil() as i64, b.floor() as i64);
                if b - a >= MIN_WEED_PIECE_UM {
                    out.push(vec![flip(PointUm::new(a, y)), flip(PointUm::new(b, y))]);
                }
            }
        }
        y += spacing;
    }
    out
}

/// The intervals of the line at `y` that lie within `gap` of a part or inside a closed one (the
/// parts grown by `gap`, even-odd over each design's closed paths), unsorted.
fn blocked_on(designs: &[Vec<(Vec<PointUm>, bool)>], y: f64, gap: f64) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for design in designs {
        blocked_by(design, y, gap, &mut out);
    }
    out
}

/// [`blocked_on`] for the paths of one design, added to `out`.
fn blocked_by(parts: &[(Vec<PointUm>, bool)], y: f64, gap: f64, out: &mut Vec<(f64, f64)>) {
    let mut crossings = Vec::new();
    for (points, closed) in parts {
        let edges = points.len().saturating_sub(usize::from(!*closed));
        for i in 0..edges {
            let (p, q) = (points[i], points[(i + 1) % points.len()]);
            #[allow(clippy::cast_precision_loss)]
            let (p, q) = ((p.x as f64, p.y as f64), (q.x as f64, q.y as f64));
            if let Some(span) = capsule_span(p, q, y, gap) {
                out.push(span);
            }
            if *closed && ((p.1 <= y) != (q.1 <= y)) {
                crossings.push(p.0 + (y - p.1) * (q.0 - p.0) / (q.1 - p.1));
            }
        }
    }
    crossings.sort_by(f64::total_cmp);
    out.extend(crossings.as_chunks::<2>().0.iter().map(|&[a, b]| (a, b)));
}

/// Where the line at `y` lies within `r` of the segment `p` to `q`: one interval, since the set
/// of points within `r` of a segment is convex.
fn capsule_span(start: (f64, f64), end: (f64, f64), y: f64, radius: f64) -> Option<(f64, f64)> {
    let (p, q, r) = (start, end, radius);
    let mut span: Option<(f64, f64)> = None;
    let mut take = |from: f64, to: f64| {
        if from <= to {
            span = Some(span.map_or((from, to), |(low, high)| (low.min(from), high.max(to))));
        }
    };
    for (cx, cy) in [p, q] {
        let reach = r * r - (y - cy) * (y - cy);
        if reach >= 0.0 {
            take(cx - reach.sqrt(), cx + reach.sqrt());
        }
    }
    let (dx, dy) = (q.0 - p.0, q.1 - p.1);
    let length = libm::hypot(dx, dy);
    if length > 0.0 {
        // Within `r` of the segment's line: |dx (y - py) - dy (x - px)| <= r length.
        let (mut lo, mut hi) = if dy == 0.0 {
            if (y - p.1).abs() > r {
                return span;
            }
            (f64::NEG_INFINITY, f64::INFINITY)
        } else {
            let centre = p.0 + dx * (y - p.1) / dy;
            let half = r * length / dy.abs();
            (centre - half, centre + half)
        };
        // Projecting inside the segment: 0 <= ((x - px) dx + (y - py) dy) / length² <= 1.
        let along = (y - p.1) * dy;
        if dx == 0.0 {
            if !(0.0..=length * length).contains(&along) {
                return span;
            }
        } else {
            let first = (0.0 - along) / dx + p.0;
            let last = (length * length - along) / dx + p.0;
            lo = lo.max(first.min(last));
            hi = hi.min(first.max(last));
        }
        take(lo, hi);
    }
    span
}

/// The pieces of `(lo, hi)` outside every interval of `blocked`.
fn free_pieces((lo, hi): (f64, f64), mut blocked: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    blocked.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::new();
    let mut at = lo;
    for (a, b) in blocked {
        if a > at {
            out.push((at, a.min(hi)));
        }
        at = at.max(b);
        if at >= hi {
            break;
        }
    }
    if at < hi {
        out.push((at, hi));
    }
    out.retain(|(a, b)| b > a);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::option_range::Hundredths;
    use crate::weeding_options::WeedDirection;

    fn square(x: i64, y: i64, size: i64) -> ItemPath {
        ItemPath {
            points: vec![
                PointUm::new(x, y),
                PointUm::new(x + size, y),
                PointUm::new(x + size, y + size),
                PointUm::new(x, y + size),
            ],
            closed: true,
            dashes: Vec::new(),
        }
    }

    fn boxed(margin: u32) -> Weeding {
        Weeding {
            boxed: true,
            margin: Hundredths::new(margin * 100),
            ..Weeding::default()
        }
    }

    /// Criterion 105: two 20 mm squares 10 mm apart with Margin 3 mm give two 26 mm boxes, 4 mm
    /// apart one box of 50 x 26 mm.
    #[test]
    fn c105_boxes_grow_by_margin_and_merge_where_they_meet() {
        let (a, b) = (square(0, 0, 20_000), square(30_000, 0, 20_000));
        let (a, b) = ([a], [b]);
        let paths = weed_paths(&[(1, &a), (2, &b)], boxed(3));
        assert_eq!(paths.boxes.len(), 2);
        for rect in &paths.boxes {
            assert_eq!(rect[2].x - rect[0].x, 26_000);
            assert_eq!(rect[2].y - rect[0].y, 26_000);
        }
        let near = [square(24_000, 0, 20_000)];
        let paths = weed_paths(&[(1, &a), (2, &near)], boxed(3));
        assert_eq!(paths.boxes.len(), 1);
        let rect = &paths.boxes[0];
        assert_eq!(
            (rect[2].x - rect[0].x, rect[2].y - rect[0].y),
            (50_000, 26_000)
        );
        assert!(paths.lines.is_empty(), "Weed lines off");
        // One design of two items is one box.
        let paths = weed_paths(&[(1, &a), (1, &b)], boxed(3));
        assert_eq!(paths.boxes.len(), 1);
    }

    /// Criterion 106: a 20 mm square in a box of Margin 10 mm, Spacing 10 mm, Gap 1 mm, Both:
    /// four lines each way at 5, 15, 25 and 35 mm; the two that cross the square run in two
    /// pieces, so six pieces each way, none within 1 mm of the square or the box edge.
    #[test]
    fn c106_weed_lines_keep_gap_from_the_parts_and_the_box() {
        let part = [square(10_000, 10_000, 20_000)];
        let weeding = Weeding {
            boxed: true,
            margin: Hundredths::new(1_000),
            lines: true,
            direction: WeedDirection::Both,
            spacing: Hundredths::new(1_000),
            gap: Hundredths::new(100),
        };
        let paths = weed_paths(&[(7, &part)], weeding);
        let horizontal: Vec<_> = paths.lines.iter().filter(|l| l[0].y == l[1].y).collect();
        let vertical: Vec<_> = paths.lines.iter().filter(|l| l[0].x == l[1].x).collect();
        assert_eq!((horizontal.len(), vertical.len()), (6, 6));
        let mut ys: Vec<i64> = horizontal.iter().map(|l| l[0].y).collect();
        ys.dedup();
        assert_eq!(ys, vec![5_000, 15_000, 25_000, 35_000]);
        for line in &paths.lines {
            for p in line {
                // Outside the square grown by 1 mm, inside the box shrunk by 1 mm.
                let dx = (10_000 - p.x).max(p.x - 30_000).max(0);
                let dy = (10_000 - p.y).max(p.y - 30_000).max(0);
                let d = dx.max(dy);
                assert!(d >= 1_000 - 10, "{p:?} is {d} µm from the square");
                assert!((1_000 - 10..=39_000 + 10).contains(&p.x), "{p:?}");
                assert!((1_000 - 10..=39_000 + 10).contains(&p.y), "{p:?}");
            }
            let length = line[0].distance_mm(line[1]);
            assert!(length >= 2.0, "{length}");
        }
        assert_eq!(paths.boxes.len(), 1);
        assert_eq!(paths.boxes[0][0], PointUm::new(0, 0));
        // Without Box the lines stay and the box is not cut.
        let open = weed_paths(
            &[(7, &part)],
            Weeding {
                boxed: false,
                ..weeding
            },
        );
        assert_eq!(open.lines, paths.lines);
        assert_eq!(open.boxes, Vec::<Vec<PointUm>>::new());
    }

    #[test]
    fn a_line_through_a_ring_crosses_its_hole_and_skips_short_pieces() {
        // A 30 mm ring with a 20 mm hole: the line through the middle runs in the hole too.
        let outer = square(0, 0, 30_000);
        let inner = square(5_000, 5_000, 20_000);
        let items = [outer, inner];
        let weeding = Weeding {
            boxed: false,
            margin: Hundredths::new(0),
            lines: true,
            direction: WeedDirection::Horizontal,
            spacing: Hundredths::new(3_000),
            gap: Hundredths::new(100),
        };
        let paths = weed_paths(&[(1, &items)], weeding);
        assert_eq!(paths.lines.len(), 1, "{:?}", paths.lines);
        assert_eq!(
            paths.lines[0],
            vec![PointUm::new(6_000, 15_000), PointUm::new(24_000, 15_000)]
        );
    }

    #[test]
    fn a_slanted_edge_blocks_its_capsule_exactly() {
        let span = capsule_span((0.0, 0.0), (10.0, 10.0), 5.0, 1.0).unwrap();
        let half = std::f64::consts::SQRT_2;
        assert!((span.0 - (5.0 - half)).abs() < 1e-9, "{span:?}");
        assert!((span.1 - (5.0 + half)).abs() < 1e-9, "{span:?}");
        assert_eq!(capsule_span((0.0, 0.0), (10.0, 0.0), 2.0, 1.0), None);
        let end = capsule_span((0.0, 0.0), (10.0, 0.0), 0.5, 1.0).unwrap();
        let w = 0.75_f64.sqrt();
        assert!((end.0 + w).abs() < 1e-9 && (end.1 - 10.0 - w).abs() < 1e-9);
    }
}
