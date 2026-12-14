use super::*;
use crate::machine_profile::FeedRate;
use crate::test_ramp::{RampRequest, ramp_recipe};
use crate::test_recipe::RecipeDefaults;

/// The golden file, compiled in: this crate reads no file, also not in its unit tests.
const GOLDEN: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/output/laser_power_ramp.nc"
));

fn recipe(count: u8, first: f64, last: f64) -> TestRecipe {
    let defaults = RecipeDefaults {
        max_feed: FeedRate::new(6000).unwrap(),
        set: None,
        spot: None,
    };
    let request = RampRequest {
        first_pct: first,
        last_pct: last,
        count,
        speed: FeedRate::new(3000).unwrap(),
        limit_pct: 100.0,
    };
    ramp_recipe(&request, &defaults).unwrap().recipe
}

#[test]
fn s12_c03_the_ramp_job_matches_its_golden() {
    assert_eq!(ramp_job(&recipe(10, 5.0, 50.0), 1000, 2.0).unwrap(), GOLDEN);
}

#[test]
fn s12_c03_each_square_has_its_own_s_laser_mode_and_a_final_m5() {
    let text = ramp_job(&recipe(4, 10.0, 40.0), 255, 2.0).unwrap();
    let lines: Vec<&str> = text.lines().filter(|l| !l.starts_with(';')).collect();
    let s: Vec<u32> = lines
        .iter()
        .filter(|l| l.starts_with("G1"))
        .filter_map(|l| l.split(" S").nth(1))
        .filter_map(|n| n.parse().ok())
        .collect();
    assert_eq!(s, [26, 51, 77, 102]);
    assert!(s.windows(2).all(|w| w[0] < w[1]), "ascending");
    assert!(s.iter().all(|&n| n <= 255));
    assert!(lines.contains(&"M4 S0") && !text.contains("M3"));
    let n = lines.len();
    assert_eq!(&lines[n - 3..], ["M5", "S0", "G90"]);
    // Only the first side of a square carries S; every travel between squares is G0.
    assert_eq!(lines.iter().filter(|l| l.starts_with("G0")).count(), 3);
}

#[test]
fn s12_c02_s_never_exceeds_the_maximum_and_bad_input_writes_nothing() {
    let text = ramp_job(&recipe(3, 50.0, 100.0), 1000, 0.0).unwrap();
    assert!(text.contains("S1000") && !text.contains("S1001"));
    assert_eq!(
        ramp_job(&recipe(3, 5.0, 50.0), 0, 2.0),
        Err(RampJobError::SMax)
    );
    for gap in [f64::NAN, -1.0, f64::INFINITY] {
        assert_eq!(
            ramp_job(&recipe(3, 5.0, 50.0), 1000, gap),
            Err(RampJobError::Gap)
        );
    }
    let defaults = RecipeDefaults {
        max_feed: FeedRate::new(6000).unwrap(),
        set: None,
        spot: None,
    };
    assert_eq!(
        ramp_job(&TestRecipe::new(&defaults), 1000, 2.0),
        Err(RampJobError::NotARamp)
    );
}

#[test]
fn the_ramp_is_only_written_for_a_machine_in_laser_mode() {
    let ramp = recipe(3, 5.0, 50.0);
    assert_eq!(
        ramp_job_on(&ramp, 1000, 2.0, Some(true)),
        ramp_job(&ramp, 1000, 2.0)
    );
    for mode in [Some(false), None] {
        assert_eq!(
            ramp_job_on(&ramp, 1000, 2.0, mode),
            Err(RampJobError::LaserMode),
            "{mode:?}"
        );
    }
}
