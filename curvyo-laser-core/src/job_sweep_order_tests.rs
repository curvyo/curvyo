//! The tests of `job_sweep_order.rs`.

use std::collections::HashMap;

use curvyo_document_core::NodeId;

use super::*;
use crate::job_motion::Limits;
use crate::machine_profile::Acceleration;

fn rect(x: i64, y: i64, w: i64, h: i64) -> Vec<PointUm> {
    vec![
        PointUm::new(x, y),
        PointUm::new(x + w, y),
        PointUm::new(x + w, y + h),
        PointUm::new(x, y + h),
    ]
}

fn node(n: u32) -> NodeId {
    serde_json::from_value(serde_json::json!({"peer": "1", "counter": n})).unwrap()
}

fn area(n: u32, rings: Vec<Vec<PointUm>>) -> Area {
    Area {
        node: node(n),
        stacking: n,
        outline: 0,
        rings,
    }
}

fn motion() -> Motion {
    Motion {
        limits: Limits {
            accel_x: Acceleration::new(2_000).unwrap(),
            accel_y: Acceleration::new(1_800).unwrap(),
            rapid_x: FeedRate::new(20_040).unwrap(),
            rapid_y: FeedRate::new(20_040).unwrap(),
        },
        laser_mode: true,
    }
}

fn run(feed: u32, passes: u32) -> HatchRun {
    HatchRun {
        feed: FeedRate::new(u64::from(feed)).unwrap(),
        interval_um: 100,
        angle_deg: 0.0,
        crosshatch: false,
        bidirectional: true,
        passes,
        overscan: crate::operation_options::Overscan::DEFAULT,
    }
}

/// A span by its two end points, the smaller first.
type Key = ((i64, i64), (i64, i64));

fn nodes_in_order(paths: &[PlannedPath]) -> Vec<NodeId> {
    let mut out: Vec<NodeId> = Vec::new();
    for p in paths {
        if out.last() != Some(&p.node) {
            out.push(p.node);
        }
    }
    out
}

/// Criterion 12: neighbours on the same rows run in one sweep (rows alternate between them).
#[test]
fn close_objects_run_in_one_sweep() {
    let areas = [
        area(0, vec![rect(0, 0, 3_000, 2_000)]),
        area(1, vec![rect(5_000, 37, 3_000, 2_000)]),
    ];
    let mut head = PointUm::new(0, 0);
    let paths = order_hatch(&areas, &run(20_000, 1), &motion(), &mut head);
    assert!(nodes_in_order(&paths).len() > 2, "rows cross both objects");
    assert!(paths.iter().any(|p| p.joined));
}

/// Criterion 12, J8: two objects far apart in X at a slow feed run one after the other.
#[test]
fn far_objects_at_a_slow_feed_run_object_by_object() {
    let areas = [
        area(0, vec![rect(0, 0, 3_000, 2_000)]),
        area(1, vec![rect(300_000, 0, 3_000, 2_000)]),
    ];
    let mut head = PointUm::new(0, 0);
    let paths = order_hatch(&areas, &run(1_000, 1), &motion(), &mut head);
    assert_eq!(nodes_in_order(&paths).len(), 2);
    assert!(paths.iter().all(|p| !p.joined));
}

/// Criterion 17: with Passes 3 every burning path appears exactly three times, in both orders.
#[test]
fn every_path_runs_exactly_passes_times() {
    for (gap, feed) in [(5_000, 20_000), (300_000, 1_000)] {
        let areas = [
            area(0, vec![rect(0, 0, 3_000, 1_000)]),
            area(1, vec![rect(gap, 37, 3_000, 1_000)]),
        ];
        let once = order_hatch(&areas, &run(feed, 1), &motion(), &mut PointUm::new(0, 0));
        let thrice = order_hatch(&areas, &run(feed, 3), &motion(), &mut PointUm::new(0, 0));
        let count = |paths: &[PlannedPath]| {
            let mut map: HashMap<Key, usize> = HashMap::new();
            for p in paths {
                let (a, b) = (
                    (p.points[0].x, p.points[0].y),
                    (p.points[1].x, p.points[1].y),
                );
                *map.entry(if a < b { (a, b) } else { (b, a) }).or_default() += 1;
            }
            map
        };
        let (c1, c3) = (count(&once), count(&thrice));
        assert_eq!(c1.len(), c3.len());
        assert!(c1.values().all(|&n| n == 1));
        assert!(c3.values().all(|&n| n == 3), "gap {gap}");
    }
}

#[test]
fn a_backward_pass_keeps_its_joins() {
    let path = |x: i64, joined| PlannedPath {
        points: vec![PointUm::new(x, 0), PointUm::new(x + 10, 0)],
        hatch: true,
        node: node(0),
        joined,
        overscan_um: Some(5),
    };
    let back = backwards(&[path(0, false), path(20, true), path(40, false)]);
    assert_eq!(back[0].points[0], PointUm::new(50, 0));
    let joins: Vec<bool> = back.iter().map(|p| p.joined).collect();
    assert_eq!(joins, vec![false, false, true]);
}
