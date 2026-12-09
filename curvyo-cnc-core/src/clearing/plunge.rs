//! A Plunge Pocket's holes (`specs/0161-cnc-output` criterion 138, `adrs.md` CN55): grid points
//! anchored at the centre of the tool-centre region, kept where they lie Leave inside the walls
//! and islands, then the finish of what they leave.

use curvyo_document_core::Point;

use super::{
    ClearPlan, Cleared, Pattern, WalkCounts, bounds, in_region, inset_rings, plunge_finish,
};
use crate::profile_toolpath::{ItemLoops, ItemOutline};

/// How far outside the region a grid point is still kept, in mm (CN55).
const KEEP_TOLERANCE_MM: f64 = 0.01;

/// The steps along a span of `span` mm: as many as a step of at most `most` needs, spread
/// evenly so the outer points lie on the span's ends (at least one, at the middle).
fn steps(span: f64, most: f64) -> (i64, f64) {
    #[allow(clippy::cast_possible_truncation)]
    // invariant: a bounded area over a step of at least 0.05 mm
    let n = (span / most - 1e-9).ceil().max(0.0) as i64;
    #[allow(clippy::cast_precision_loss)] // invariant: a few thousand steps at most
    let step = if n == 0 { 0.0 } else { span / n as f64 };
    (n, step)
}

/// The grid points of `plan` in the region `rings` (even-odd), row by row: anchored at the
/// centre of the region's box and spread evenly over it, at most Spacing apart (CN55).
pub(crate) fn grid_points(
    rings: &[Vec<Point>],
    keep: &[Vec<Point>],
    plan: &ClearPlan,
) -> Vec<Point> {
    let Some((lo, hi)) = bounds(rings) else {
        return Vec::new();
    };
    let (nx, sx) = steps(hi.x - lo.x, plan.spacing);
    let (ny, sy) = steps(hi.y - lo.y, plan.spacing);
    let centre = Point::new(f64::midpoint(lo.x, hi.x), f64::midpoint(lo.y, hi.y));
    let mut out = Vec::new();
    for j in 0..=ny {
        #[allow(clippy::cast_precision_loss)] // invariant: a few thousand rows at most
        let y = centre.y + (j as f64 - ny as f64 / 2.0) * sy;
        let staggered = plan.pattern == Pattern::Staggered && j % 2 == 1;
        // A staggered row holds one point fewer, half a step in.
        let (first, shift) = if staggered { (1, -sx / 2.0) } else { (0, 0.0) };
        for i in first..=nx {
            #[allow(clippy::cast_precision_loss)] // invariant: a few thousand columns at most
            let p = Point::new(centre.x + (i as f64 - nx as f64 / 2.0) * sx + shift, y);
            if in_region(keep, p) {
                out.push(p);
            }
        }
    }
    out
}

/// The holes of a Plunge Pocket on `area` and, with Finish, the finish of what they leave;
/// Too narrow when no hole fits.
pub(crate) fn plunge(area: &[ItemOutline], plan: &ClearPlan) -> ItemLoops {
    let clear = inset_rings(area, plan.radius);
    if clear.is_empty() {
        return ItemLoops::TooNarrow;
    }
    let region = inset_rings(area, plan.radius + plan.leave);
    // A point on the region's edge is kept: the test runs on the region grown by 0.01 mm.
    let keep = inset_rings(area, plan.radius + plan.leave - KEEP_TOLERANCE_MM);
    let holes = grid_points(&region, &keep, plan);
    if holes.is_empty() && !plan.finish {
        return ItemLoops::TooNarrow;
    }
    let (paths, engagement_pct) = if plan.finish {
        plunge_finish::finish(area, &clear, &holes, plan)
    } else {
        (Vec::new(), 0)
    };
    ItemLoops::Cleared(Cleared {
        holes,
        entry: None,
        paths,
        clear: if plan.finish { clear } else { region },
        engagement_pct,
        walk: WalkCounts::default(),
    })
}
