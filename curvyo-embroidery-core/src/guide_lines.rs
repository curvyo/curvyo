//! Which guide line each area of a Guided operation follows (`specs/0160-embroidery` criterion
//! 82, `adrs.md` EM21): the guide in the area's nearest group that holds one, else the guide
//! nearest to it, and the items the warn checks count.

use crate::item_runs::polyline;
use crate::plan::PlanItem;

/// What the guide assignment found, by item index.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuideChecks {
    /// Areas whose group holds several guide lines; the first in drawing order is taken.
    pub several: Vec<usize>,
    /// Areas with no guide line in the operation; sewn as tatami.
    pub none: Vec<usize>,
}

/// Whether `item` is a guide line: no closed outline and an open one.
#[must_use]
pub fn is_guide(item: &PlanItem) -> bool {
    !item.outlines.iter().any(|o| o.closed) && item.outlines.iter().any(|o| o.anchors.len() >= 2)
}

/// The middle of the bounds of `item`'s outlines.
fn middle(item: &PlanItem) -> kurbo::Point {
    let points: Vec<kurbo::Point> = item.outlines.iter().flat_map(polyline).collect();
    let (lo, hi) = points.iter().fold(
        (
            kurbo::Point::new(f64::MAX, f64::MAX),
            kurbo::Point::new(f64::MIN, f64::MIN),
        ),
        |(lo, hi), p| {
            (
                kurbo::Point::new(lo.x.min(p.x), lo.y.min(p.y)),
                kurbo::Point::new(hi.x.max(p.x), hi.y.max(p.y)),
            )
        },
    );
    lo.midpoint(hi)
}

/// The distance from `p` to the guide `item`'s flattened lines.
fn distance_to(item: &PlanItem, p: kurbo::Point) -> f64 {
    item.outlines
        .iter()
        .map(polyline)
        .flat_map(|l| {
            l.windows(2)
                .map(|w| {
                    let d = w[1] - w[0];
                    let t = if d.hypot2() > 0.0 {
                        ((p - w[0]).dot(d) / d.hypot2()).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    p.distance(w[0] + d * t)
                })
                .collect::<Vec<_>>()
        })
        .fold(f64::MAX, f64::min)
}

/// Sets each area's `guide` among `items` of one Guided operation; `chains[i]` holds item `i`'s
/// groups, as the caller numbers them, from the nearest outward (criterion 82, as the assignment
/// rule of slice 2).
pub fn assign_guides(items: &mut [PlanItem], chains: &[Vec<usize>]) -> GuideChecks {
    let mut guides: Vec<usize> = (0..items.len()).filter(|&i| is_guide(&items[i])).collect();
    guides.sort_by_key(|&i| items[i].stacking);
    let chain = |i: usize| chains.get(i).map_or(&[][..], Vec::as_slice);
    let mut checks = GuideChecks::default();
    for i in 0..items.len() {
        if is_guide(&items[i]) || !items[i].outlines.iter().any(|o| o.closed) {
            continue;
        }
        let in_group = chain(i).iter().find_map(|g| {
            let held: Vec<usize> = guides
                .iter()
                .copied()
                .filter(|&j| chain(j).contains(g))
                .collect();
            (!held.is_empty()).then_some(held)
        });
        let chosen = if let Some(held) = in_group {
            if held.len() > 1 {
                checks.several.push(i);
            }
            Some(held[0])
        } else {
            let m = middle(&items[i]);
            guides
                .iter()
                .copied()
                .min_by(|&a, &b| distance_to(&items[a], m).total_cmp(&distance_to(&items[b], m)))
        };
        if let Some(j) = chosen {
            items[i].guide = items[j]
                .outlines
                .iter()
                .find(|o| o.anchors.len() >= 2)
                .cloned();
        } else {
            items[i].guide = None;
            checks.none.push(i);
        }
    }
    checks
}
