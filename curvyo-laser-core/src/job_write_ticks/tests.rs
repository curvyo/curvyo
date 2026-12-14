use super::*;

/// The golden file, compiled in: this crate reads no file, also not in its unit tests.
const GOLDEN: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/calibration/laser_calibration_ticks.nc"
));

#[test]
fn s11_c05_the_ticks_match_their_golden() {
    let text = calibration_ticks(TickAxis::X, 100.0, 10.0, 1000, 1500.0).unwrap();
    assert_eq!(text, GOLDEN);
}

#[test]
fn s11_c05_c06_the_laser_is_off_on_every_travel_and_at_the_end_and_nothing_else_is_written() {
    for axis in [TickAxis::X, TickAxis::Y] {
        let text = calibration_ticks(axis, 80.0, 10.0, 255, 1500.0).unwrap();
        let lines: Vec<&str> = text.lines().filter(|l| !l.starts_with(';')).collect();
        let n = lines.len();
        assert_eq!(&lines[n - 3..], ["M5", "S0", "G90"]);
        // Only the two tick lines are G1 with a power; every travel is G0.
        assert_eq!(lines.iter().filter(|l| l.starts_with("G1")).count(), 2);
        assert!(
            lines
                .iter()
                .filter(|l| l.contains(" S"))
                .all(|l| l.starts_with("G1") || l.starts_with("M4 S0"))
        );
        assert!(!text.contains("M3") && !text.contains('Z'));
    }
}

#[test]
fn s11_c05_numbers_that_are_not_numbers_write_nothing() {
    use TickAxis::X;
    assert_eq!(
        calibration_ticks(X, 0.0, 10.0, 1000, 1500.0),
        Err(TickError::Length)
    );
    assert_eq!(
        calibration_ticks(X, f64::NAN, 10.0, 1000, 1500.0),
        Err(TickError::Length)
    );
    assert_eq!(
        calibration_ticks(X, 10.0, 0.0, 1000, 1500.0),
        Err(TickError::Power)
    );
    assert_eq!(
        calibration_ticks(X, 10.0, 100.1, 1000, 1500.0),
        Err(TickError::Power)
    );
    assert_eq!(
        calibration_ticks(X, 10.0, 10.0, 1000, 0.0),
        Err(TickError::Speed)
    );
    assert_eq!(
        calibration_ticks(X, 10.0, 10.0, 0, 1500.0),
        Err(TickError::SMax)
    );
}

#[test]
fn an_absurd_feed_is_clamped_to_a_plain_number() {
    let text = calibration_ticks(TickAxis::X, 10.0, 10.0, 1000, 1e300).unwrap();
    assert!(text.contains("F1000000 "), "{text}");
    assert!(!text.contains('e'), "{text}");
    for bad in [f64::NAN, f64::INFINITY, -5.0] {
        assert_eq!(
            calibration_ticks(TickAxis::X, 10.0, 10.0, 1000, bad),
            Err(TickError::Speed)
        );
    }
}
