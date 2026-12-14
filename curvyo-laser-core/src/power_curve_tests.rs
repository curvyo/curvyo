use super::*;

fn w(values: [Option<f64>; CURVE_STEPS]) -> [Option<Watts>; CURVE_STEPS] {
    values.map(|v| v.map(Watts))
}

/// The golden table of S12-C9: (readings, readings counted, error in percent, worst step).
#[allow(clippy::type_complexity)]
fn table() -> Vec<(
    [Option<f64>; CURVE_STEPS],
    usize,
    Option<f64>,
    Option<usize>,
)> {
    let s = Some;
    vec![
        // A straight line: no error.
        (
            [
                s(4.0),
                s(8.0),
                s(12.0),
                s(16.0),
                s(20.0),
                s(24.0),
                s(28.0),
                s(32.0),
                s(36.0),
                s(40.0),
            ],
            10,
            s(0.0),
            Some(0),
        ),
        // Convex, ends at 40 W: the largest deviation 0.7222 W at step 3, 1.8056 % of 40 W.
        (
            [
                s(3.0),
                s(6.5),
                s(10.5),
                s(15.0),
                s(19.5),
                s(24.0),
                s(28.0),
                s(32.5),
                s(36.5),
                s(40.0),
            ],
            10,
            s(1.805_555_555_555_556),
            Some(2),
        ),
        // Gaps are skipped and drawn as gaps: the line runs through step 2 and step 10.
        (
            [
                None,
                s(10.0),
                None,
                None,
                s(22.0),
                None,
                None,
                None,
                None,
                s(40.0),
            ],
            3,
            s(1.875),
            Some(4),
        ),
        // Fewer than two readings: no error.
        (
            [
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                s(40.0),
            ],
            1,
            None,
            None,
        ),
        ([None; CURVE_STEPS], 0, None, None),
        // A last reading of 0 gives no percentage.
        (
            [
                s(0.0),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                s(0.0),
            ],
            2,
            None,
            None,
        ),
    ]
}

#[test]
fn s12_c09_the_linearity_error_follows_its_golden_table() {
    for (readings, count, error, step) in table() {
        let l = linearity(&w(readings));
        assert_eq!(l.readings, count, "{readings:?}");
        match (l.error_percent, error) {
            (Some(got), Some(want)) => assert!((got - want).abs() < 1e-9, "{got} vs {want}"),
            (got, want) => assert_eq!(got, want, "{readings:?}"),
        }
        assert_eq!(l.worst_step, step, "{readings:?}");
    }
}

#[test]
fn s12_c09_a_typed_reading_is_a_number_of_zero_or_more_a_gap_or_refused() {
    assert_eq!(reading(" 12,5 "), Ok(Some(Watts(12.5))));
    assert_eq!(reading("0"), Ok(Some(Watts(0.0))));
    assert_eq!(reading("  "), Ok(None));
    for bad in [
        "-0.1", "-3", "abc", "NaN", "inf", "-inf", "1e400", "1e9", "5 W",
    ] {
        assert_eq!(reading(bad), Err(ReadingError), "{bad}");
    }
}

#[test]
fn s12_c10_the_scale_is_the_full_power_reading_with_two_readings_and_never_guessed() {
    let all = w([
        Some(4.0),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        Some(38.2),
    ]);
    assert_eq!(full_power_reading(&all), Some(Watts(38.2)));
    let one = w([
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        Some(38.2),
    ]);
    assert_eq!(full_power_reading(&one), None);
    let no_full = w([
        Some(4.0),
        Some(8.0),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    ]);
    assert_eq!(full_power_reading(&no_full), None);
    let zero = w([
        Some(4.0),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        Some(0.0),
    ]);
    assert_eq!(full_power_reading(&zero), None);
}

#[test]
fn s12_c11_the_stored_numbers_are_checked() {
    let ok = PowerTest {
        floor: Some(12.0),
        saturation: Some(70.0),
        curve: [Some(1.0); CURVE_STEPS],
    };
    assert!(ok.is_valid() && !ok.is_empty());
    assert!(PowerTest::default().is_empty());
    for bad in [
        PowerTest {
            floor: Some(f64::NAN),
            ..ok
        },
        PowerTest {
            saturation: Some(100.1),
            ..ok
        },
        PowerTest {
            floor: Some(-1.0),
            ..ok
        },
        PowerTest {
            floor: Some(70.0),
            ..ok
        },
        PowerTest {
            floor: Some(80.0),
            ..ok
        },
        PowerTest {
            curve: [Some(f64::INFINITY); CURVE_STEPS],
            ..ok
        },
        PowerTest {
            curve: [Some(-0.5); CURVE_STEPS],
            ..ok
        },
    ] {
        assert!(!bad.is_valid(), "{bad:?}");
    }
}
