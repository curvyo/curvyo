#![allow(
    clippy::float_cmp,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::doc_markdown,
    missing_docs
)]
//! Slice 14 of spec `3q0n`, the closed loop (S14-C1 to C5, C8, C11): the one pure function and its
//! guards, for steps, power and offsets alike. Nothing here sleeps; the clock is passed in.

use std::path::{Path, PathBuf};
use std::time::Duration;

use curvyo_library_core::{
    Accuracy, Correction, Drift, Expiry, IDLE_LIMIT, LengthMm, MeasureError, Measurement, Outcome,
    SecondError, StepsPerMm, Watts, correct, drift, second_entry, state_is_idle,
};

fn steps(measured: f64) -> Measurement {
    Measurement::typed_steps(StepsPerMm(800.0), LengthMm(100.0), LengthMm(measured))
}
fn watts(measured: f64) -> Measurement {
    Measurement::meter_watts(Watts(40.0), Watts(measured))
}
fn offset(new: f64) -> Measurement {
    Measurement::probed_offset(LengthMm(0.0), LengthMm(new), LengthMm(0.05))
}
fn proposal(m: &Measurement) -> Correction {
    match correct(m).unwrap() {
        Outcome::Propose(p) => p,
        Outcome::WithinTolerance { .. } => panic!("a proposal"),
    }
}
fn within(m: &Measurement) -> bool {
    matches!(correct(m).unwrap(), Outcome::WithinTolerance { .. })
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}
fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

#[test]
fn s14_c01_one_function_is_called_by_every_kind_and_nothing_else_computes() {
    // Every call site of the three kinds calls `correct`.
    for rel in [
        "curvyo-library-core/src/calibrate_axis.rs",
        "curvyo-editor-wasm/src/session/machine_pane/power_scale.rs",
        "curvyo-editor-wasm/src/session/machine_pane/probe_proposal.rs",
        "curvyo-connector-ctl/src/settings_calibrate.rs",
    ] {
        assert!(
            read(rel).contains("correct("),
            "{rel} does not call `correct`"
        );
    }
    // The three formulas and the percentage exist only in `correction.rs`.
    let marks = [
        "commanded / measured",
        "round1(measured",
        "new3 - old3",
        "* 100.0 / old",
    ];
    let mut dirs = vec![root()];
    let mut hits = Vec::new();
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in entries.flatten() {
            let path = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                if !["target", "node_modules", ".git", "tests", "dist"].contains(&name.as_str()) {
                    dirs.push(path);
                }
            } else if path.extension().is_some_and(|e| e == "rs")
                && !name.contains("tests")
                && !path
                    .to_string_lossy()
                    .replace('\\', "/") // Windows separators
                    .contains("curvyo-library-core/src/correction")
            {
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                if marks.iter().any(|m| text.contains(m)) {
                    hits.push(path);
                }
            }
        }
    }
    assert!(
        hits.is_empty(),
        "a correction is computed outside correction.rs: {hits:?}"
    );
    // One component draws the proposal; Probe, Power and Calibrate use it and have no row of their own.
    assert!(
        read("frontend/src/components/machinePane/CorrectionStep.tsx")
            .contains("Proposed correction")
    );
    for rel in ["CalibrateStep", "PowerStep", "ProbeSection"] {
        let text = read(&format!("frontend/src/components/machinePane/{rel}.tsx"));
        assert!(
            text.contains("<CorrectionStep"),
            "{rel} does not use CorrectionStep"
        );
        assert!(
            !text.contains("Proposed correction")
                && !text.contains("Was ")
                && !text.contains("New "),
            "{rel} draws its own proposal"
        );
    }
}

#[test]
fn s14_c02_a_correction_smaller_than_the_accuracy_is_within_tolerance_for_every_kind() {
    // typed length: 0.05 mm of 100 mm; meter: 2 % of the reading; probe: its repeatability
    assert!(within(&steps(100.04)));
    assert!(!within(&steps(100.2)));
    assert!(within(&watts(39.5)));
    assert!(!within(&watts(37.0)));
    assert!(within(&offset(0.04)));
    assert!(!within(&offset(0.5)));
    // a camera's or probe's own accuracy is the measurement's
    let coarse = Measurement::probed_offset(LengthMm(0.0), LengthMm(0.3), LengthMm(0.5));
    assert!(within(&coarse));
}

#[test]
fn s14_c03_a_large_proposal_needs_an_agreeing_second_entry_for_every_kind() {
    // steps over 5 %
    let p = proposal(&steps(90.0));
    assert!(p.needs_second_entry);
    assert!(second_entry(&p, &steps(90.03)).is_ok_and(|a| !a.needs_second_entry));
    assert!(matches!(
        second_entry(&p, &steps(90.5)),
        Err(SecondError::Disagree { .. })
    ));
    // power over 5 %
    let p = proposal(&watts(30.0));
    assert!(p.needs_second_entry);
    assert!(second_entry(&p, &watts(30.2)).is_ok_and(|a| !a.needs_second_entry));
    assert!(matches!(
        second_entry(&p, &watts(33.0)),
        Err(SecondError::Disagree { .. })
    ));
    // offset over 2 mm
    let p = proposal(&offset(7.4));
    assert!(p.needs_second_entry);
    assert!(second_entry(&p, &offset(7.43)).is_ok_and(|a| !a.needs_second_entry));
    assert!(matches!(
        second_entry(&p, &offset(8.0)),
        Err(SecondError::Disagree { .. })
    ));
    // at the limit and below no second entry is asked
    assert!(!proposal(&steps(96.0)).needs_second_entry);
    assert!(!proposal(&watts(38.0)).needs_second_entry);
    assert!(!proposal(&offset(1.9)).needs_second_entry);
    // a second entry of another kind is no agreement
    let p = proposal(&watts(30.0));
    assert_eq!(
        second_entry(&p, &steps(90.0)).unwrap_err(),
        SecondError::Other
    );
    assert_eq!(
        second_entry(&p, &watts(f64::NAN)).unwrap_err(),
        SecondError::Measure(MeasureError::NotPositive)
    );
}

#[test]
fn s14_c04_the_proposal_carries_old_new_change_source_and_accuracy() {
    for m in [steps(90.0), watts(30.0), offset(7.4)] {
        let p = proposal(&m);
        assert_ne!(p.old, p.new);
        assert_eq!(p.source, m.source);
        assert_eq!(p.accuracy, m.accuracy);
        assert!(p.accuracy.0.0 > 0.0);
    }
}

#[test]
fn s14_c04_a_proposal_ends_after_ten_minutes_on_the_injected_clock() {
    let mut e = Expiry::default();
    assert!(!e.expired(Duration::from_secs(10_000)));
    e.touch(Duration::from_secs(5));
    assert!(!e.expired(Duration::from_secs(5) + IDLE_LIMIT / 2));
    assert!(e.expired(Duration::from_secs(5) + IDLE_LIMIT));
    e.clear();
    assert!(!e.is_set());
}

#[test]
fn s14_c05_only_an_idle_machine_gets_a_proposal() {
    for ok in ["Idle", "Ready", "Done"] {
        assert!(state_is_idle(Some(ok)), "{ok}");
    }
    for no in [
        "Run",
        "Running",
        "Paused",
        "Jogging",
        "Homing",
        "Alarm",
        "Hold",
        "Receiving",
        "",
    ] {
        assert!(!state_is_idle(Some(no)), "{no}");
    }
    assert!(!state_is_idle(None));
}

#[test]
fn s14_c05_the_loop_modules_read_no_probe_and_send_no_message() {
    // The core's loop modules have no I/O at all; the session's loop modules never name a message
    // that moves, reads a probe or fires (the host does, on the maker's press).
    for rel in [
        "curvyo-library-core/src/correction.rs",
        "curvyo-library-core/src/correction/guard.rs",
        "curvyo-editor-wasm/src/session/machine_pane/probe_proposal.rs",
    ] {
        let text = read(rel);
        for word in [
            "Message::Probe",
            "Message::Jog",
            "Message::FireTest",
            "connector_probe",
            "std::fs",
            "std::net",
            "SystemTime",
            "Instant::now",
        ] {
            assert!(!text.contains(word), "{rel} mentions {word}");
        }
    }
    assert!(
        !read("curvyo-editor-wasm/src/session/machine_pane/probe_proposal.rs")
            .contains("Message::Probe")
    );
}

#[test]
fn s14_c08_two_measurements_that_disagree_with_nothing_changed_are_a_lost_position() {
    let accuracy = Accuracy(LengthMm(0.05));
    assert_eq!(drift(-249.988, -249.99, accuracy), Drift::Agree);
    match drift(-249.988, -248.5, accuracy) {
        Drift::PositionLost { difference } => assert!((difference.0 - 1.488).abs() < 1e-9),
        Drift::Agree => panic!("lost"),
    }
}
