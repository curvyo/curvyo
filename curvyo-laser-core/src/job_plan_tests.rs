//! The tests of `job_plan.rs`.

use super::*;
use crate::job_motion::Limits;
use crate::job_numbers::RunNumbers;
use crate::job_sweep_order::cost;
use crate::machine_profile::{Acceleration, FeedRate};
use crate::material::{Interval, Passes, PowerPercent};
use crate::operation_burn::stroke_outline;
use crate::operation_kind::OperationKind;
use crate::operation_options::OperationOptions;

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

fn area(n: u32, outline: u32, rings: Vec<Vec<PointUm>>) -> Area {
    Area {
        node: node(n),
        stacking: n,
        outline,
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

fn numbers() -> BlockNumbers {
    let feed = FeedRate::new(20_000).unwrap();
    BlockNumbers {
        kind: OperationKind::Engrave,
        main: RunNumbers {
            power: PowerPercent::from_tenths(500).unwrap(),
            speed: feed,
            feed,
            passes: Passes::ONE,
        },
        outline: None,
        interval: Interval::DEFAULT,
        picture_interval: Interval::DEFAULT,
        options: OperationOptions::default(),
    }
}

/// Two filled objects and one stroke-engraved object overlapping them in Y run in one sweep:
/// the stroke's spans share rows with the fills, not a pass of their own after them, and the
/// estimated time is not higher than the two groups swept one after the other.
#[test]
fn stroke_hatches_join_the_sweep_of_the_fills() {
    let areas = [
        area(0, 0, vec![rect(0, 0, 3_000, 2_000)]),
        area(1, 0, vec![rect(8_000, 0, 3_000, 2_000)]),
        area(2, stroke_outline(0), vec![rect(4_000, 500, 3_000, 1_000)]),
    ];
    let numbers = numbers();
    let motion = motion();
    let planned = optimised_hatch(&areas, &numbers, &motion, &mut PointUm::new(0, 0));
    let stroke = node(2);
    let last_fill = planned.iter().rposition(|p| p.node != stroke).unwrap();
    let first_stroke = planned.iter().position(|p| p.node == stroke).unwrap();
    assert!(
        first_stroke < last_fill,
        "the stroke is swept between the fills' rows"
    );

    let main = numbers.of(Role::Main);
    let run = HatchRun {
        feed: main.feed,
        interval_um: i64::from(numbers.interval.hundredths()) * 10,
        angle_deg: numbers.options.scan_angle.degrees(),
        crosshatch: numbers.options.crosshatch,
        bidirectional: numbers.options.bidirectional,
        passes: 1,
        overscan: numbers.options.overscan,
    };
    let (strokes, fills): (Vec<Area>, Vec<Area>) = areas
        .iter()
        .cloned()
        .partition(|a| a.outline >= stroke_outline(0));
    let mut head = PointUm::new(0, 0);
    let mut split = order_hatch(&fills, &run, &motion, &mut head);
    split.extend(order_hatch(&strokes, &run, &motion, &mut head));
    let start = PointUm::new(0, 0);
    assert!(cost(&planned, start, main.feed, &motion) <= cost(&split, start, main.feed, &motion));
}
