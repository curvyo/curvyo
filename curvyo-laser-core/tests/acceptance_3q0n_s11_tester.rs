#![allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::too_many_lines,
    clippy::doc_markdown,
    missing_docs
)]
//! Acceptance tests of spec `3q0n` slice 11 (S11-C5, C6) for the laser's two ticks, written from the
//! specification and ADR p4a3 before the implementation's tests were read (playbook: tester). The
//! attack: the golden is read line by line (every laser-on line is followed by `M5`, no `S` above the
//! documented tick power, no motion outside the stated room) and hostile numbers write nothing.

use curvyo_laser_core::calibration::{TICK_MM, TickAxis, calibration_ticks};

const GOLDEN: &str = include_str!("fixtures/calibration/laser_calibration_ticks.nc");

fn words(line: &str) -> Vec<&str> {
    line.split_whitespace().collect()
}

/// Walks the program in relative mode and returns the extreme excursions from the start on X and Y.
fn excursion(text: &str) -> ([f64; 2], [f64; 2], [f64; 2]) {
    let (mut pos, mut lo, mut hi) = ([0.0_f64; 2], [0.0_f64; 2], [0.0_f64; 2]);
    let mut relative = false;
    for line in text.lines().map(str::trim).filter(|l| !l.starts_with(';')) {
        let w = words(line);
        if w.is_empty() {
            continue;
        }
        match w[0] {
            "G90" => relative = false,
            "G91" => relative = true,
            "G0" | "G1" => {
                for p in &w[1..] {
                    let (axis, val) = p.split_at(1);
                    let i = match axis {
                        "X" => 0,
                        "Y" => 1,
                        _ => continue,
                    };
                    let v: f64 = val.parse().unwrap();
                    assert!(relative, "an absolute move in the ticks job: {line}");
                    pos[i] += v;
                    lo[i] = lo[i].min(pos[i]);
                    hi[i] = hi[i].max(pos[i]);
                }
            }
            _ => {}
        }
    }
    (pos, lo, hi)
}

fn check_laser_discipline(text: &str, tick_s: u32) {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with(';'))
        .collect();
    // Never a static M3; every dynamic M4 is eventually followed by M5; the last two are M5, S0 (before G90).
    assert!(!lines.iter().any(|l| l.starts_with("M3")), "static M3");
    let mut on = false;
    let mut s_max_seen = 0;
    for l in &lines {
        let w = words(l);
        if w[0] == "M4" {
            on = true;
        }
        if w[0] == "M5" {
            on = false;
        }
        for p in &w {
            if let Some(n) = p.strip_prefix('S') {
                let n: u32 = n.parse().unwrap();
                s_max_seen = s_max_seen.max(n);
            }
        }
    }
    assert!(!on, "laser still on at the end:\n{text}");
    assert!(
        s_max_seen <= tick_s,
        "S{s_max_seen} above the documented tick power {tick_s}"
    );
    let tail: Vec<&&str> = lines.iter().rev().take(3).collect();
    assert_eq!(*tail[2], "M5");
    assert_eq!(*tail[1], "S0");
    // A G0 travel never carries an S word and the first power word follows M4 S0.
    assert!(
        lines
            .iter()
            .filter(|l| l.starts_with("G0"))
            .all(|l| !l.contains(" S"))
    );
    let first_m4 = lines.iter().position(|l| l.starts_with("M4")).unwrap();
    assert_eq!(lines[first_m4], "M4 S0");
    assert!(lines[..first_m4].contains(&"M5"), "M5 first");
}

#[test]
fn s11_c5_golden_is_the_documented_job_line_by_line() {
    let text = calibration_ticks(TickAxis::X, 100.0, 10.0, 1000, 1500.0).unwrap();
    assert_eq!(text, GOLDEN);
    check_laser_discipline(GOLDEN, 100);
    let (end, lo, hi) = excursion(GOLDEN);
    assert_eq!(end, [100.0, 0.0]);
    assert_eq!(lo, [0.0, 0.0]);
    assert_eq!(hi, [100.0, TICK_MM]);
    // Only two burning lines.
    assert_eq!(GOLDEN.lines().filter(|l| l.starts_with("G1")).count(), 2);
    // G91 is restored.
    assert_eq!(GOLDEN.lines().last().unwrap(), "G90");
}

#[test]
fn s11_c5_y_axis_swaps_the_axes() {
    let text = calibration_ticks(TickAxis::Y, 80.0, 10.0, 1000, 1500.0).unwrap();
    let (end, lo, hi) = excursion(&text);
    assert_eq!(end, [0.0, 80.0]);
    assert_eq!(lo, [0.0, 0.0]);
    assert_eq!(hi, [TICK_MM, 80.0]);
    check_laser_discipline(&text, 100);
}

#[test]
fn s11_c5_power_is_the_typed_share_of_s_max() {
    for (pct, s_max, want) in [
        (10.0, 1000, 100),
        (10.0, 255, 26),
        (100.0, 1000, 1000),
        (50.0, 12000, 6000),
    ] {
        let text = calibration_ticks(TickAxis::X, 100.0, pct, s_max, 1500.0).unwrap();
        check_laser_discipline(&text, want);
        assert_eq!(text.matches(&format!("S{want}")).count(), 2, "{text}");
    }
}

#[test]
fn s11_c5_hostile_numbers_write_nothing_or_stay_safe() {
    let bad = [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY];
    for b in bad {
        assert!(
            calibration_ticks(TickAxis::X, b, 10.0, 1000, 1500.0).is_err(),
            "length {b}"
        );
        assert!(
            calibration_ticks(TickAxis::X, 100.0, b, 1000, 1500.0).is_err(),
            "power {b}"
        );
        assert!(
            calibration_ticks(TickAxis::X, 100.0, 10.0, 1000, b).is_err(),
            "speed {b}"
        );
    }
    assert!(calibration_ticks(TickAxis::X, 100.0, 100.001, 1000, 1500.0).is_err());
    assert!(calibration_ticks(TickAxis::X, 100.0, 1e300, 1000, 1500.0).is_err());
    assert!(calibration_ticks(TickAxis::X, 100.0, 10.0, 0, 1500.0).is_err());
    // Whatever is accepted obeys the laser discipline.
    for (pct, s_max) in [
        (0.0001, 1000_u32),
        (99.999, 1000),
        (100.0, u32::MAX),
        (10.0, 1),
    ] {
        if let Ok(text) = calibration_ticks(TickAxis::X, 100.0, pct, s_max, 1500.0) {
            let s: u32 = text
                .lines()
                .find(|l| l.starts_with("G1"))
                .and_then(|l| l.split_whitespace().find_map(|w| w.strip_prefix('S')))
                .unwrap()
                .parse()
                .unwrap();
            let cap = (f64::from(s_max) * pct / 100.0).round().max(1.0);
            assert!(f64::from(s) <= cap, "S{s} above {pct} % of {s_max}");
            check_laser_discipline(&text, s);
        }
    }
}

#[test]
fn s11_c5_an_absurd_feed_is_not_written_as_a_burn_speed() {
    // The ticks burn at the typed feed; an absurd one must be refused or at least stay a plain number.
    if let Ok(text) = calibration_ticks(TickAxis::X, 100.0, 10.0, 1000, 1e300) {
        let f = text
            .lines()
            .find(|l| l.starts_with("G1"))
            .and_then(|l| l.split_whitespace().find_map(|w| w.strip_prefix('F')))
            .unwrap();
        assert!(
            f.len() < 12,
            "a {}-digit feed was written: {}",
            f.len(),
            &f[..12]
        );
    }
}
