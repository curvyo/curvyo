//! The tests of `job_moves.rs`.

use super::*;

#[test]
fn the_four_corners_map_the_page_into_the_bed() {
    let p = PointUm::new(10_000, 20_000);
    let frame = |corner| Frame {
        corner,
        width: 400_000,
        height: 300_000,
    };
    assert_eq!(
        frame(OriginCorner::BottomLeft).machine_point(p),
        PointUm::new(10_000, 280_000)
    );
    assert_eq!(frame(OriginCorner::TopLeft).machine_point(p), p);
    assert_eq!(
        frame(OriginCorner::BottomRight).machine_point(p),
        PointUm::new(390_000, 280_000)
    );
    assert_eq!(
        frame(OriginCorner::TopRight).machine_point(p),
        PointUm::new(390_000, 20_000)
    );
    for corner in OriginCorner::ALL {
        assert_eq!(
            frame(corner).machine_point(frame(corner).origin()),
            PointUm::new(0, 0)
        );
    }
}

#[test]
fn the_run_out_is_the_distance_to_reach_the_feed() {
    let numbers = RunNumbers {
        power: crate::material::PowerPercent::from_tenths(500).unwrap(),
        speed: crate::machine_profile::FeedRate::new(6_000).unwrap(),
        feed: crate::machine_profile::FeedRate::new(6_000).unwrap(),
        passes: crate::material::Passes::ONE,
    };
    // 100 mm/s: v² / 2a = 5 mm; at 50 % 2.5 mm.
    assert!((run_out_um(50, numbers) - 2_500.0).abs() < 1e-9);
    assert!(run_out_um(0, numbers).abs() < 1e-12);
}
