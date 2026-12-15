//! `specs/3q0n` slice 14 (S14-C9): `curvyoctl` gets no new verb for the loop; slice 11's
//! `settings calibrate` is the only one, and it writes with the measured length in the log line.
#![allow(clippy::unwrap_used)]

fn source(file: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(file)).unwrap()
}

#[test]
fn s14_c09_curvyoctl_has_only_the_calibrate_verb_for_a_measured_correction() {
    let settings = source("src/settings.rs");
    let start = settings.find("pub enum SettingsVerb").unwrap();
    let body = &settings[start..start + settings[start..].find("\n}\n").unwrap()];
    assert!(body.contains("Calibrate(CalibrateArgs)"), "{body}");
    for word in [
        "Correct",
        "Loop",
        "Probe",
        "Power",
        "Scale",
        "Offset",
        "CheckAgain",
    ] {
        assert!(!body.contains(word), "a new verb {word}");
    }
    assert!(
        source("src/settings_calibrate.rs").contains("WriteReason::calibration_of(args.measured)")
    );
}
