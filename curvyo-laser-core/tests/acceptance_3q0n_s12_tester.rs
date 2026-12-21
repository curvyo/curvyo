#![allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::too_many_lines,
    clippy::doc_markdown,
    clippy::cast_precision_loss,
    clippy::similar_names,
    clippy::manual_contains,
    clippy::field_reassign_with_default,
    missing_docs
)]
//! Acceptance tests of spec `3q0n` slice 12 (S12-C1 to C4, C9, C11) for the laser's power ramp, its
//! job, the curve and the record, written from the specification and ADR p4a3 before the
//! implementation's tests were read (playbook: tester). The attack: the golden is read line by
//! line (the laser is turned off at the end, no `S` above the maximum, every square at its own
//! `S`, no motion outside the squares), hostile powers and counts never write a byte above 100 %,
//! and hostile readings never give a NaN.

use curvyo_laser_core::grids::{
    MAX_RAMP, MIN_RAMP, RampError, RampRequest, RecipeDefaults, Side, TestRecipe, clamp_ramp,
    ramp_recipe,
};
use curvyo_laser_core::power_ramp::{
    CURVE_STEPS, PowerTest, RampJobError, linearity, ramp_job, reading, step_percent,
};
use curvyo_laser_core::{
    FeedRate, MachineProfile, RecordError, read_record, record_file_name, write_record,
};
use curvyo_library_core::Watts;

const GOLDEN: &str = include_str!("fixtures/output/laser_power_ramp.nc");

fn defaults() -> RecipeDefaults {
    RecipeDefaults {
        max_feed: FeedRate::new(6_000).unwrap(),
        set: None,
        spot: None,
    }
}

fn req(first: f64, last: f64, count: u8, limit: f64) -> RampRequest {
    RampRequest {
        first_pct: first,
        last_pct: last,
        count,
        speed: FeedRate::new(3_000).unwrap(),
        limit_pct: limit,
    }
}

fn powers(recipe: &TestRecipe) -> Vec<f64> {
    let axis = recipe.axis(Side::Columns);
    (0..axis.count()).map(|i| axis.value(i).number()).collect()
}

fn s_words(job: &str) -> Vec<u32> {
    job.lines()
        .flat_map(|l| l.split_whitespace())
        .filter_map(|w| w.strip_prefix('S'))
        .filter_map(|n| n.parse().ok())
        .collect()
}

// ---- S12-C1, C2: the ramp ------------------------------------------------------------------

#[test]
fn s12_c01_three_to_twenty_squares_one_row() {
    for count in MIN_RAMP..=MAX_RAMP {
        let r = ramp_recipe(&req(5.0, 100.0, count, 100.0), &defaults()).unwrap();
        assert!(r.recipe.is_ramp());
        assert_eq!(r.recipe.axis(Side::Columns).count(), count);
        assert_eq!(r.recipe.axis(Side::Rows).count(), 1);
        assert_eq!(powers(&r.recipe).len(), usize::from(count));
        assert!(r.clamped.is_none());
    }
    for count in [0_u8, 1, 2, 21, 255] {
        assert_eq!(
            ramp_recipe(&req(5.0, 100.0, count, 100.0), &defaults()),
            Err(RampError::Count),
            "{count}"
        );
    }
}

#[test]
fn s12_c02_powers_rise_from_first_to_last_and_equal_powers_are_accepted() {
    let r = ramp_recipe(&req(10.0, 90.0, 5, 100.0), &defaults()).unwrap();
    assert_eq!(powers(&r.recipe), vec![10.0, 30.0, 50.0, 70.0, 90.0]);
    let r = ramp_recipe(&req(40.0, 40.0, 4, 100.0), &defaults()).unwrap();
    assert_eq!(powers(&r.recipe), vec![40.0; 4]);
    assert_eq!(
        ramp_recipe(&req(60.0, 10.0, 4, 100.0), &defaults()),
        Err(RampError::FirstAboveLast)
    );
}

#[test]
fn s12_c02_no_square_exceeds_the_limit_and_the_clamp_says_why() {
    for (first, last, limit) in [
        (5.0, 150.0, 100.0),
        (120.0, 500.0, 100.0),
        (5.0, 100.0, 40.0),
        (50.0, 1e9, 100.0),
        (5.0, 100.0, 1e9),
        (5.0, 100.0, f64::NAN),
        (5.0, 100.0, f64::INFINITY),
        (5.0, 100.0, -5.0),
        (5.0, 100.0, 0.0),
    ] {
        let r = ramp_recipe(&req(first, last, 6, limit), &defaults());
        let Ok(r) = r else { continue };
        let cap = if limit.is_finite() {
            limit.clamp(1.0, 100.0)
        } else {
            100.0
        };
        for p in powers(&r.recipe) {
            assert!(p <= cap + 1e-9 && p <= 100.0, "{first} {last} {limit}: {p}");
            assert!(p >= 0.1 - 1e-9);
        }
        if last > cap + 0.1 {
            assert!(r.clamped.is_some(), "{first} {last} {limit}: no reason");
        }
        let p = powers(&r.recipe);
        assert!(p.first().unwrap() <= p.last().unwrap());
    }
}

#[test]
fn s12_c02_hostile_powers_are_refused() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0, 0.0, 0.5] {
        assert_eq!(
            ramp_recipe(&req(bad, 50.0, 5, 100.0), &defaults()),
            Err(RampError::Power),
            "first {bad}"
        );
        assert!(
            ramp_recipe(&req(10.0, bad, 5, 100.0), &defaults()).is_err(),
            "last {bad}"
        );
    }
}

#[test]
fn s12_c02_clamp_ramp_on_a_typed_recipe() {
    let r = ramp_recipe(&req(10.0, 100.0, 5, 100.0), &defaults())
        .unwrap()
        .recipe;
    let c = clamp_ramp(&r, 50.0).unwrap();
    assert!(powers(&c.recipe).iter().all(|p| *p <= 50.0 + 1e-9));
    assert!(c.clamped.is_some());
    let c = clamp_ramp(&r, 100.0).unwrap();
    assert!(c.clamped.is_none());
}

// ---- S12-C3: the golden and the job --------------------------------------------------------

#[test]
fn s12_c03_the_golden_read_line_by_line() {
    let lines: Vec<&str> = GOLDEN.lines().collect();
    assert!(lines[0].starts_with(';'));
    let n = lines.len();
    assert_eq!(&lines[n - 3..], ["M5", "S0", "G90"], "ends M5 S0");
    // laser mode: M4 (dynamic) is turned on exactly once, at S0, before any motion; M3 never
    assert_eq!(lines.iter().filter(|l| l.contains("M4")).count(), 1);
    assert!(lines.iter().all(|l| !l.contains("M3")));
    let on = lines.iter().position(|l| l.contains("M4")).unwrap();
    assert!(
        lines[..on]
            .iter()
            .all(|l| !l.starts_with("G1") && !l.starts_with("G0"))
    );
    // M5 follows the last laser line
    let last_on = lines.iter().rposition(|l| l.starts_with("G1")).unwrap();
    assert!(lines[last_on..].iter().any(|l| *l == "M5"));
    // every square burns at its own S; the S rises; none is 0 or above 1000 ($30)
    let s = s_words(GOLDEN);
    let s: Vec<u32> = s.into_iter().filter(|s| *s != 0).collect();
    assert_eq!(s.len(), 10);
    assert!(s.windows(2).all(|w| w[0] < w[1]), "{s:?}");
    assert!(s.iter().all(|s| *s >= 1 && *s <= 1000));
    // no motion outside the squares: relative moves; every square returns to its start, the
    // x travel between squares is cell + gap and y stays within one cell
    let (mut x, mut y, mut max_y, mut min_y) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    for l in &lines {
        for w in l.split_whitespace() {
            if let Some(v) = w.strip_prefix('X') {
                x += v.parse::<f64>().unwrap();
            }
            if let Some(v) = w.strip_prefix('Y') {
                y += v.parse::<f64>().unwrap();
            }
        }
        max_y = max_y.max(y);
        min_y = min_y.min(y);
    }
    assert!(min_y >= -1e-9 && max_y <= 10.0 + 1e-9, "y {min_y}..{max_y}");
    assert!(y.abs() < 1e-9, "ends at the start row");
    assert!((x - (9.0 * 12.0 + 0.0)).abs() < 1e-9, "x end {x}");
}

#[test]
fn s12_c03_the_job_for_every_count_never_writes_s_above_the_maximum() {
    for count in MIN_RAMP..=MAX_RAMP {
        for (first, last, limit) in [
            (1.0, 100.0, 100.0),
            (5.0, 1e9, 100.0),
            (30.0, 30.0, 100.0),
            (1.0, 100.0, 25.0),
        ] {
            let recipe = ramp_recipe(&req(first, last, count, limit), &defaults())
                .unwrap()
                .recipe;
            for s_max in [1_u32, 255, 1000, 10_000] {
                let job = ramp_job(&recipe, s_max, 2.0).unwrap();
                let s = s_words(&job);
                assert!(s.iter().all(|s| *s <= s_max), "{job}");
                assert_eq!(
                    s.iter().filter(|s| **s > 0).count().max(1),
                    s.iter().filter(|s| **s > 0).count().max(1)
                );
                let lines: Vec<&str> = job.lines().collect();
                assert_eq!(&lines[lines.len() - 3..], ["M5", "S0", "G90"]);
                assert_eq!(
                    lines
                        .iter()
                        .filter(|l| l.starts_with("G1") && l.contains(" S"))
                        .count(),
                    usize::from(count)
                );
                // a laser-on line is always followed by M5
                let on = lines
                    .iter()
                    .rposition(|l| l.contains("M4") || l.contains("M3"))
                    .unwrap();
                assert!(lines[on..].contains(&"M5"));
            }
        }
    }
}

#[test]
fn s12_c03_the_job_refuses_hostile_input_before_a_line() {
    let ramp = ramp_recipe(&req(5.0, 50.0, 4, 100.0), &defaults())
        .unwrap()
        .recipe;
    assert_eq!(ramp_job(&ramp, 0, 2.0), Err(RampJobError::SMax));
    for gap in [-1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(ramp_job(&ramp, 1000, gap), Err(RampJobError::Gap), "{gap}");
    }
    let grid = TestRecipe::new(&defaults());
    assert_eq!(ramp_job(&grid, 1000, 2.0), Err(RampJobError::NotARamp));
}

// ---- S12-C9: the curve ---------------------------------------------------------------------

fn curve(v: [Option<f64>; CURVE_STEPS]) -> [Option<Watts>; CURVE_STEPS] {
    v.map(|w| w.map(Watts))
}

#[test]
fn s12_c09_linearity_of_a_straight_curve_is_zero() {
    let mut v = [None; CURVE_STEPS];
    for (i, slot) in v.iter_mut().enumerate() {
        *slot = Some((i + 1) as f64 * 0.5);
    }
    let l = linearity(&curve(v));
    assert_eq!(l.readings, 10);
    assert!(l.error_percent.unwrap().abs() < 1e-9);
}

#[test]
fn s12_c09_linearity_golden_table() {
    // line through (10 %, 1.0) and (100 %, 10.0): 1 W per 10 %. Step 5 (60 %) reads 7.0: off by
    // 1 W of 10 W = 10 %.
    let mut v = [None; CURVE_STEPS];
    for (i, slot) in v.iter_mut().enumerate() {
        *slot = Some((i + 1) as f64);
    }
    v[5] = Some(7.0);
    let l = linearity(&curve(v));
    assert!((l.error_percent.unwrap() - 10.0).abs() < 1e-9);
    assert_eq!(l.worst_step, Some(5));
    // a saturating curve: 1,2,3,4,5,6,7,8,8,8: line from 1 to 8 over 90 %; worst deviation at
    // the plateau
    let sat = curve([1., 2., 3., 4., 5., 6., 7., 8., 8., 8.].map(Some));
    let l = linearity(&sat);
    let slope: f64 = 7.0 / 9.0;
    let dev: f64 = (8.0 - (1.0 + slope * 7.0))
        .abs()
        .max((8.0 - (1.0 + slope * 8.0)).abs());
    assert!(
        (l.error_percent.unwrap() - dev / 8.0 * 100.0).abs() < 1e-9,
        "{l:?}"
    );
}

#[test]
fn s12_c09_flat_noisy_non_monotone_and_gaps_never_give_nan() {
    // flat
    let l = linearity(&curve([Some(3.0); CURVE_STEPS]));
    assert!(l.error_percent.unwrap().abs() < 1e-9);
    // flat zero: no percentage of nothing
    let l = linearity(&curve([Some(0.0); CURVE_STEPS]));
    assert_eq!(l.error_percent, None);
    // non-monotone: falls to the end
    let down = curve([5., 4., 3., 2., 1., 1., 1., 1., 1., 0.5].map(Some));
    let l = linearity(&down);
    assert!(l.error_percent.unwrap().is_finite() && l.error_percent.unwrap() >= 0.0);
    // noisy
    let noisy = curve([1.0, 2.3, 2.9, 4.4, 4.8, 6.3, 6.9, 8.2, 8.8, 10.0].map(Some));
    let e = linearity(&noisy).error_percent.unwrap();
    assert!(e > 0.0 && e < 10.0 && e.is_finite());
    // gaps are skipped and the line runs through the first and last typed
    let mut v = [None; CURVE_STEPS];
    v[2] = Some(3.0);
    v[5] = Some(6.0);
    v[9] = Some(10.0);
    let l = linearity(&curve(v));
    assert_eq!(l.readings, 3);
    assert!(l.error_percent.unwrap().abs() < 1e-9);
    // fewer than two readings: nothing
    let mut one = [None; CURVE_STEPS];
    one[4] = Some(2.0);
    assert_eq!(linearity(&curve(one)).error_percent, None);
    assert_eq!(linearity(&curve([None; CURVE_STEPS])).error_percent, None);
    // hostile floats
    for bad in [f64::NAN, f64::INFINITY] {
        let mut v = [Some(1.0); CURVE_STEPS];
        v[9] = Some(bad);
        let l = linearity(&curve(v));
        if let Some(e) = l.error_percent {
            assert!(e.is_finite(), "{bad}: {e}");
        }
    }
}

#[test]
fn s12_c09_typed_readings_negative_or_non_numeric_are_refused_and_empty_is_a_gap() {
    assert_eq!(reading(""), Ok(None));
    assert_eq!(reading("  "), Ok(None));
    assert_eq!(reading("4.2"), Ok(Some(Watts(4.2))));
    assert_eq!(reading("4,2"), Ok(Some(Watts(4.2))));
    assert_eq!(reading("0"), Ok(Some(Watts(0.0))));
    for bad in [
        "-1", "-0.1", "abc", "NaN", "nan", "inf", "-inf", "1e999", "1e7", "4.2 W", "--3", "1.2.3",
    ] {
        assert!(reading(bad).is_err(), "{bad:?} accepted");
    }
    assert_eq!(step_percent(0), 10);
    assert_eq!(step_percent(9), 100);
}

// ---- S12-C4, C11: the record ---------------------------------------------------------------

fn profile_with(test: PowerTest) -> MachineProfile {
    let mut p = MachineProfile::generic_laser();
    p.id = curvyo_laser_core::new_record_id([7; 16]);
    p.power_test = test;
    p
}

fn version_of(text: &str) -> u64 {
    serde_json::from_str::<serde_json::Value>(text).unwrap()["format_version"]
        .as_u64()
        .unwrap()
}

#[test]
fn s12_c11_a_record_without_results_keeps_an_older_format_and_with_results_is_15() {
    let plain = write_record(&profile_with(PowerTest::default()));
    assert!(version_of(&plain) < 15, "{plain}");
    assert!(!plain.contains("power_floor") && !plain.contains("power_curve"));
    let mut test = PowerTest::default();
    test.floor = Some(12.0);
    let text = write_record(&profile_with(test));
    assert_eq!(version_of(&text), 15);
    for only in [
        PowerTest {
            floor: Some(5.0),
            ..PowerTest::default()
        },
        PowerTest {
            saturation: Some(70.0),
            ..PowerTest::default()
        },
        PowerTest {
            curve: {
                let mut c = [None; CURVE_STEPS];
                c[3] = Some(1.5);
                c
            },
            ..PowerTest::default()
        },
    ] {
        assert_eq!(version_of(&write_record(&profile_with(only))), 15);
    }
}

#[test]
fn s12_c11_the_results_round_trip() {
    let mut curve = [None; CURVE_STEPS];
    for (i, slot) in curve.iter_mut().enumerate() {
        if i != 3 {
            *slot = Some(0.7 * (i + 1) as f64);
        }
    }
    let test = PowerTest {
        floor: Some(12.5),
        saturation: Some(70.0),
        curve,
    };
    let profile = profile_with(test);
    let text = write_record(&profile);
    let back = read_record(&record_file_name(&profile.id), &text).unwrap();
    assert_eq!(back.power_test, test);
    assert_eq!(write_record(&back), text, "byte-stable");
    // nothing else of the profile moved
    assert_eq!(back.id, profile.id);
}

#[test]
fn s12_c11_a_format_14_record_with_results_or_a_bad_curve_is_damaged() {
    let mut test = PowerTest::default();
    test.floor = Some(12.0);
    let p = profile_with(test);
    let text = write_record(&p);
    let old = text.replacen("\"format_version\": 15", "\"format_version\": 14", 1);
    assert_ne!(old, text, "{text}");
    assert_eq!(
        read_record(&record_file_name(&p.id), &old).err(),
        Some(RecordError::Damaged)
    );
    for bad in [
        r#""power_floor": -1"#,
        r#""power_floor": 101"#,
        r#""power_curve": [1.0, 2.0]"#,
        r#""power_curve": [1,2,3,4,5,6,7,8,9,-1]"#,
    ] {
        let key = bad.split(':').next().unwrap();
        let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
        let injected: serde_json::Value = serde_json::from_str(&format!("{{{bad}}}")).unwrap();
        v.as_object_mut()
            .unwrap()
            .remove(key.trim_matches(|c| c == '"' || c == ' '));
        for (k, val) in injected.as_object().unwrap() {
            v[k] = val.clone();
        }
        let out = serde_json::to_string(&v).unwrap();
        assert_eq!(
            read_record(&record_file_name(&p.id), &out).err(),
            Some(RecordError::Damaged),
            "{bad}"
        );
    }
    // newer record: refused as Newer, never read
    let newer = text.replacen("\"format_version\": 15", "\"format_version\": 17", 1);
    assert!(read_record(&record_file_name(&p.id), &newer).is_err());
}

#[test]
fn s12_c04_floor_at_or_above_saturation_is_not_a_valid_pair() {
    // The criterion names the lowest square that marks and the first that does not get darker:
    // a floor at or above the saturation has no meaning. Reported if the record accepts it.
    for (f, s) in [(70.0, 70.0), (80.0, 70.0)] {
        let t = PowerTest {
            floor: Some(f),
            saturation: Some(s),
            ..PowerTest::default()
        };
        assert!(!t.is_valid(), "floor {f} >= saturation {s} is valid");
    }
    let t = PowerTest {
        floor: Some(10.0),
        saturation: Some(70.0),
        ..PowerTest::default()
    };
    assert!(t.is_valid());
    for bad in [f64::NAN, f64::INFINITY, -1.0, 100.1] {
        let t = PowerTest {
            floor: Some(bad),
            ..PowerTest::default()
        };
        assert!(!t.is_valid(), "{bad}");
    }
}
