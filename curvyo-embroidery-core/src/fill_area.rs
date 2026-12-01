//! The area a fill sews (`specs/0160-embroidery` criteria 72, 73, 84, `adrs.md` EM20, EM21): an
//! item's closed outlines flattened into rings, grown or shrunk first through geometry-core when
//! an Expand or an underlay Inset asks for it, with the area's bounds, centroid and Circular
//! centre.

use curvyo_document_core::{Length, Point, Tolerance};
use curvyo_geometry_core::{OffsetJoin, Outline, flatten_outline, offset};

use crate::item_runs::polyline;
use crate::operation_settings::EmbroiderySettings;
use crate::plan::{FLATTEN_MM, PlanItem};

/// An open ring: its last point is not its first again.
pub(crate) type Ring = Vec<kurbo::Point>;

/// The item's closed outlines as open rings, each of at least three points.
fn rings_of(item: &PlanItem) -> Vec<Ring> {
    item.outlines
        .iter()
        .filter(|o| o.closed)
        .map(|o| {
            let mut ring = polyline(o);
            ring.pop();
            ring
        })
        .filter(|r| r.len() >= 3)
        .collect()
}

/// The item's area as rings, grown by `distance` mm with round joins (shrunk when negative);
/// at 0 the outlines themselves, with no offset called (criterion 78). Empty when the item has
/// no closed area or the offset leaves none.
pub(crate) fn fill_rings(item: &PlanItem, distance: f64) -> Vec<Ring> {
    if distance == 0.0 {
        return rings_of(item);
    }
    let closed: Vec<Outline<'_>> = item
        .outlines
        .iter()
        .filter(|o| o.closed)
        .map(|o| Outline::new(&o.anchors, true))
        .collect();
    if closed.is_empty() {
        return Vec::new();
    }
    let tolerance = Tolerance::from_mm(FLATTEN_MM);
    let Ok(result) = offset(
        &closed,
        Length::from_mm(distance),
        OffsetJoin::Round,
        tolerance,
    ) else {
        return Vec::new();
    };
    result
        .outlines()
        .iter()
        .map(|anchors| {
            let triples: Vec<_> = anchors
                .iter()
                .map(|a| (a.point, a.handle_in, a.handle_out))
                .collect();
            let mut ring: Ring = flatten_outline(&triples, true, tolerance)
                .into_iter()
                .map(|p| kurbo::Point::new(p.x, p.y))
                .collect();
            if ring.len() > 1 && ring.first() == ring.last() {
                ring.pop();
            }
            ring
        })
        .filter(|r| r.len() >= 3)
        .collect()
}

/// The centroid of the even-odd area of `rings` (a Circular item's centre, criterion 84): a ring
/// inside an even number of others adds its area, one inside an odd number takes it away.
pub(crate) fn centroid(rings: &[Ring]) -> kurbo::Point {
    let inside = |ring: &Ring, p: kurbo::Point| {
        let mut odd = false;
        for (i, &a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y) {
                odd = !odd;
            }
        }
        odd
    };
    let (mut sum_a, mut sum_x, mut sum_y) = (0.0, 0.0, 0.0);
    for (k, ring) in rings.iter().enumerate() {
        let depth = rings
            .iter()
            .enumerate()
            .filter(|&(j, other)| j != k && inside(other, ring[0]))
            .count();
        let sign = if depth % 2 == 0 { 1.0 } else { -1.0 };
        let (mut a2, mut cx, mut cy) = (0.0, 0.0, 0.0);
        for i in 0..ring.len() {
            let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
            let cross = p.x * q.y - q.x * p.y;
            a2 += cross;
            cx += (p.x + q.x) * cross;
            cy += (p.y + q.y) * cross;
        }
        if a2 == 0.0 {
            continue;
        }
        let area = a2.abs() / 2.0 * sign;
        sum_a += area;
        sum_x += area * cx / (3.0 * a2);
        sum_y += area * cy / (3.0 * a2);
    }
    if sum_a == 0.0 {
        return rings
            .first()
            .and_then(|r| r.first())
            .copied()
            .unwrap_or_default();
    }
    kurbo::Point::new(sum_x / sum_a, sum_y / sum_a)
}

/// The bounding box of `item`'s closed outlines in page mm, as its top-left and bottom-right
/// corners, `None` without a closed area: the box an own Circular centre is stored in (criterion
/// 84).
#[must_use]
pub fn area_bounds(item: &PlanItem) -> Option<(Point, Point)> {
    let rings = rings_of(item);
    let mut points = rings.iter().flatten();
    let first = points.next()?;
    let (lo, hi) = points.fold((*first, *first), |(lo, hi), p| {
        (
            kurbo::Point::new(lo.x.min(p.x), lo.y.min(p.y)),
            kurbo::Point::new(hi.x.max(p.x), hi.y.max(p.y)),
        )
    });
    Some((Point::new(lo.x, lo.y), Point::new(hi.x, hi.y)))
}

/// Where a Circular operation with `settings` centres `item`'s rows in page mm (criterion 84):
/// its own centre, else the centroid of its area grown by Expand; `None` without a closed area.
#[must_use]
pub fn circular_centre(settings: EmbroiderySettings, item: &PlanItem) -> Option<Point> {
    if let Some(own) = item.centre {
        return area_bounds(item).map(|_| own);
    }
    let rings = fill_rings(item, settings.expand().get());
    if rings.is_empty() {
        return None;
    }
    let c = centroid(&rings);
    Some(Point::new(c.x, c.y))
}
