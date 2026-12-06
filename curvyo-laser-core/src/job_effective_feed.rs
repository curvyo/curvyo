//! The effective feed of an Engrave block's hatch (`specs/0174` criterion 22): the peak speed of
//! the planner's trapezoid over the median stop-to-stop run.

use crate::job_motion::{Limits, acceleration_along};
use crate::job_moves::run_out_um;
use crate::job_numbers::BlockNumbers;
use crate::job_plan::Plan;
use crate::machine_profile::ProfileValues;
use crate::operation_options::hatches;
use crate::operation_settings::Role;

/// The effective feed in mm/min, rounded to 100, of the hatch of an Engrave block with `plan`,
/// `numbers` on a machine of `values`: `None` when the median run (a piece with its overscan, or
/// a span with its leads with Optimise OFF; Proposal) reaches the feed (it is at least v²/a long)
/// or when the rounded value is not below the Speed (UX notes LQ9).
#[must_use]
pub fn effective_feed(plan: &Plan, numbers: &BlockNumbers, values: &ProfileValues) -> Option<u32> {
    if !hatches(numbers.kind) {
        return None;
    }
    let set = numbers.of(Role::Main);
    let run = plan.runs.iter().find(|run| run.role == Role::Main)?;
    let percent = run_out_um(numbers.options.overscan.percent(), set);
    let limits = Limits::of_profile(values);
    let mut runs: Vec<(f64, f64)> = Vec::new();
    let hatch: Vec<_> = run.paths.iter().filter(|p| p.hatch).collect();
    for piece in hatch.chunk_by(|_, b| b.joined) {
        let (Some(start), Some(end)) = (
            piece.first().and_then(|p| p.points.first()),
            piece.last().and_then(|p| p.points.last()),
        ) else {
            continue;
        };
        let (dx, dy) = (as_f64(end.x - start.x), as_f64(end.y - start.y));
        let lead = piece[0].overscan_um.map_or(percent, as_f64);
        let length_mm = ((dx * dx + dy * dy).sqrt() + 2.0 * lead) / 1000.0;
        runs.push((length_mm, acceleration_along(&limits, dx, dy)));
    }
    if runs.is_empty() {
        return None;
    }
    runs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (length, accel) = runs[(runs.len() - 1) / 2];
    let v = f64::from(set.feed.get()) / 60.0;
    if length >= v * v / accel {
        return None;
    }
    let peak = (accel * length).sqrt().min(v) * 60.0;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: positive and at most the feed
    let rounded = ((peak / 100.0).round() as u32) * 100;
    (rounded < set.speed.get()).then_some(rounded)
}

/// The warning line of an effective feed: "Effective feed about 12200 mm/min."
#[must_use]
pub fn effective_feed_text(mm_min: u32) -> String {
    format!("Effective feed about {mm_min} mm/min.")
}

fn as_f64(um: i64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    // exact: page coordinates in µm are far below 2^53
    let value = um as f64;
    value
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job_input::PointUm;
    use crate::job_plan::{PlannedPath, PlannedRun};
    use crate::machine_profile::{FeedRate, MachineProfile};
    use crate::material::{Interval, Passes, PowerPercent};
    use crate::operation_kind::OperationKind;
    use crate::operation_options::OperationOptions;

    fn numbers(speed: u32) -> BlockNumbers {
        let feed = FeedRate::new(u64::from(speed)).unwrap();
        let set = crate::job_numbers::RunNumbers {
            power: PowerPercent::from_tenths(500).unwrap(),
            speed: feed,
            feed,
            passes: Passes::ONE,
        };
        BlockNumbers {
            kind: OperationKind::Engrave,
            main: set,
            outline: None,
            interval: Interval::DEFAULT,
            picture_interval: Interval::DEFAULT,
            options: OperationOptions::default(),
        }
    }

    fn plan(spans: &[(i64, i64)], overscan_um: Option<i64>) -> Plan {
        let node = serde_json::from_value(serde_json::json!({"peer": "1", "counter": 1})).unwrap();
        Plan {
            runs: vec![PlannedRun {
                role: Role::Main,
                paths: spans
                    .iter()
                    .map(|&(a, b)| PlannedPath {
                        points: vec![PointUm::new(a, 0), PointUm::new(b, 0)],
                        hatch: true,
                        node,
                        joined: false,
                        overscan_um,
                    })
                    .collect(),
                passes_planned: true,
                sweeps: Vec::new(),
            }],
            ..Plan::default()
        }
    }

    fn values() -> ProfileValues {
        let mut values = MachineProfile::generic_laser().values;
        values.max_feed = FeedRate::new(22_000).unwrap();
        values
    }

    /// Criterion 22: a 0.56 mm run with 10 mm on each side at F20000 and 2000 mm/s² reads 12200.
    #[test]
    fn a_short_run_reads_its_trapezoid_peak() {
        let plan = plan(&[(0, 560), (1_000, 1_560), (2_000, 2_560)], Some(10_000));
        let feed = effective_feed(&plan, &numbers(20_000), &values());
        assert_eq!(feed, Some(12_200));
        assert_eq!(
            effective_feed_text(12_200),
            "Effective feed about 12200 mm/min."
        );
    }

    /// LQ9: hidden when the run reaches the feed, or when the rounded value equals the Speed.
    #[test]
    fn a_long_run_or_a_slow_speed_shows_nothing() {
        let long = plan(&[(0, 100_000)], Some(10_000));
        assert_eq!(effective_feed(&long, &numbers(20_000), &values()), None);
        let short = plan(&[(0, 560)], Some(70));
        assert_eq!(effective_feed(&short, &numbers(1_000), &values()), None);
        // 4.99 mm at F6000 peaks at 5994 mm/min, which rounds to the Speed.
        let near = plan(&[(0, 4_990)], Some(0));
        assert_eq!(effective_feed(&near, &numbers(6_000), &values()), None);
        let below = plan(&[(0, 4_900)], Some(0));
        assert_eq!(
            effective_feed(&below, &numbers(6_000), &values()),
            Some(5_900)
        );
    }
}
