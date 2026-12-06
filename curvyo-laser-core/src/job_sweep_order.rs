//! The order of an Engrave block's hatch with Optimise ON (`specs/0174` J8, J10): one sweep across
//! all its areas or each area on its own, whichever the planner model says is faster, with every
//! pass in the plan.

use curvyo_geometry_core::{OrderUnit, nearest_order};

use crate::job_input::PointUm;
use crate::job_motion::{Motion, Stroke, planned_seconds};
use crate::job_plan::PlannedPath;
use crate::job_sweep::{Area, GridSpan, Rules, area_spans, beyond, sweep};
use crate::machine_profile::FeedRate;
use crate::operation_options::Overscan;

/// What the hatch of one block runs with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct HatchRun {
    /// The burn feed.
    pub feed: FeedRate,
    /// The Interval in µm.
    pub interval_um: i64,
    /// The scan angle in degrees.
    pub angle_deg: f64,
    /// A second set at the angle plus 90 degrees.
    pub crosshatch: bool,
    /// Alternate the direction per row.
    pub bidirectional: bool,
    /// How many times every path runs.
    pub passes: u32,
    /// The Overscanning (the lead in dynamic laser mode, Frage 556 B).
    pub overscan: Overscan,
}

/// The four ways into a set: rows descending, base direction flipped.
const VARIANTS: [(bool, bool); 4] = [(false, false), (false, true), (true, false), (true, true)];

/// The hatch paths of `areas` entered from `head`, every pass included, and where the head ends:
/// the one sweep when its estimated time is not higher than object by object (criterion 12).
pub(crate) fn order_hatch(
    areas: &[Area],
    run: &HatchRun,
    motion: &Motion,
    head: &mut PointUm,
) -> Vec<PlannedPath> {
    if areas.is_empty() {
        return Vec::new();
    }
    let sets = sets_of(areas, run, motion);
    let one = repeated(&one_sweep(&sets, areas, *head), run);
    let each = object_by_object(&sets, areas, run, *head);
    let paths = if cost(&one, *head, run.feed, motion) <= cost(&each, *head, run.feed, motion) {
        one
    } else {
        each
    };
    if let Some(end) = paths.last().and_then(|p| p.points.last()) {
        *head = *end;
    }
    paths
}

/// One hatch set: every area's spans on the common grid and the rules of its rows.
struct Set {
    spans: Vec<Vec<GridSpan>>,
    rules: Rules,
}

fn sets_of(areas: &[Area], run: &HatchRun, motion: &Motion) -> Vec<Set> {
    let mut angles = vec![run.angle_deg];
    if run.crosshatch {
        angles.push(run.angle_deg + 90.0);
    }
    angles
        .into_iter()
        .map(|angle| Set {
            spans: area_spans(areas, run.interval_um, angle),
            rules: Rules::of(run.feed, motion, angle, run.bidirectional, run.overscan),
        })
        .collect()
}

/// The paths of `spans` (one area's or all) for each set in turn, each set entered by the variant
/// whose first point is nearest the head, ties in variant order.
fn sets_swept(
    sets: &[Set],
    spans_of: impl Fn(&Set) -> Vec<GridSpan>,
    areas: &[Area],
    mut head: PointUm,
    first: Option<(bool, bool)>,
) -> Vec<PlannedPath> {
    let mut out = Vec::new();
    for set in sets {
        let spans = spans_of(set);
        if spans.is_empty() {
            continue;
        }
        let pick = |&(reversed, flipped): &(bool, bool)| {
            sweep(&spans, areas, &set.rules, reversed, flipped)
        };
        let paths = match first.filter(|_| out.is_empty()) {
            Some(variant) => pick(&variant),
            None => VARIANTS
                .iter()
                .map(pick)
                .min_by_key(|paths| head.distance_squared(paths[0].points[0]))
                .unwrap_or_default(),
        };
        if let Some(end) = paths.last().and_then(|p| p.points.last()) {
            head = *end;
        }
        out.extend(paths);
    }
    out
}

/// Every span of every area of `set`, by row and along.
fn merged(set: &Set) -> Vec<GridSpan> {
    let mut all: Vec<GridSpan> = set.spans.concat();
    all.sort_by(|a, b| {
        a.k.cmp(&b.k)
            .then(a.t0.total_cmp(&b.t0))
            .then(a.t1.total_cmp(&b.t1))
            .then(a.area.cmp(&b.area))
    });
    all
}

/// The one sweep across all areas, one pass.
fn one_sweep(sets: &[Set], areas: &[Area], head: PointUm) -> Vec<PlannedPath> {
    sets_swept(sets, merged, areas, head, None)
}

/// Each area as its own sweep, areas in nearest order (`nearest_order`, ties by stacking and
/// outline), each with all its passes before the next.
fn object_by_object(
    sets: &[Set],
    areas: &[Area],
    run: &HatchRun,
    head: PointUm,
) -> Vec<PlannedPath> {
    let own = |index: usize| move |set: &Set| set.spans[index].clone();
    let units: Vec<OrderUnit> = areas
        .iter()
        .enumerate()
        .map(|(index, area)| {
            let starts = sets
                .iter()
                .find(|set| !set.spans[index].is_empty())
                .map(|set| {
                    VARIANTS
                        .iter()
                        .map(|&(r, f)| sweep(&set.spans[index], areas, &set.rules, r, f))
                        .map(|paths| paths[0].points[0])
                        .collect()
                })
                .unwrap_or_default();
            OrderUnit {
                starts,
                rank: (area.stacking, area.outline),
                parent: None,
                done: false,
            }
        })
        .collect();
    let mut out = Vec::new();
    nearest_order(&units, head, |index, tie| {
        let paths = sets_swept(sets, own(index), areas, head, Some(VARIANTS[tie]));
        let paths = repeated(&paths, run);
        let end = paths.last().and_then(|p| p.points.last()).copied();
        out.extend(paths);
        end
    });
    out
}

/// `paths` run `run.passes` times: with Bidirectional every second pass backwards (J10).
fn repeated(paths: &[PlannedPath], run: &HatchRun) -> Vec<PlannedPath> {
    let mut out = Vec::with_capacity(paths.len() * run.passes as usize);
    for pass in 0..run.passes {
        if run.bidirectional && pass % 2 == 1 {
            out.extend(backwards(paths));
        } else {
            out.extend_from_slice(paths);
        }
    }
    out
}

/// `paths` run from the last to the first, each reversed; a gap stays joined.
fn backwards(paths: &[PlannedPath]) -> Vec<PlannedPath> {
    let n = paths.len();
    (0..n)
        .rev()
        .map(|i| {
            let mut path = paths[i].clone();
            path.points.reverse();
            path.joined = i + 1 < n && paths[i + 1].joined;
            path
        })
        .collect()
}

/// The estimated seconds of `paths` from `head` as the moves run them (J2): a rapid to each
/// piece's run-in, the run-in, the burns with the joined gaps at the feed, the run-out.
pub(crate) fn cost(paths: &[PlannedPath], head: PointUm, feed: FeedRate, motion: &Motion) -> f64 {
    let mut strokes = Vec::with_capacity(paths.len() * 4);
    let mut at = head;
    let mut burning = false;
    let mut push = |to: PointUm, rapid: bool, burns: bool| {
        let stop = !motion.laser_mode && burns != burning;
        strokes.push(Stroke {
            from: at,
            to,
            rapid,
            feed,
            stop,
        });
        at = to;
        burning = burns;
    };
    for (i, path) in paths.iter().enumerate() {
        let (Some(&first), Some(&last)) = (path.points.first(), path.points.last()) else {
            continue;
        };
        let lead = path.overscan_um.unwrap_or(0);
        if path.joined {
            push(first, false, false);
        } else {
            push(beyond(first, last, lead), true, false);
            push(first, false, false);
        }
        for &point in &path.points[1..] {
            push(point, false, true);
        }
        if !paths.get(i + 1).is_some_and(|next| next.joined) {
            push(beyond(last, first, lead), false, false);
        }
    }
    planned_seconds(&strokes, &motion.limits)
}

#[cfg(test)]
#[path = "job_sweep_order_tests.rs"]
mod tests;
