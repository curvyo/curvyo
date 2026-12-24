//! The dialect table against `specs/t049-cnc-controllers` (criteria 3, 7, 25, 30, 31).

use super::*;

const KEYS: [&str; 12] = [
    "grbl", "grblm3", "grblhal", "grblstm", "mach3", "mach4", "linuxcnc", "uccnc", "masso",
    "smoothie", "duet", "generic",
];

#[test]
fn c1_c7_c10_c16_c26_twelve_dialects_in_the_pick_order_with_extension_and_send() {
    let keys: Vec<&str> = OutputFormat::ALL.iter().map(|f| f.key()).collect();
    assert_eq!(keys, KEYS);
    let ext: Vec<&str> = OutputFormat::ALL.iter().map(|f| f.extension()).collect();
    assert_eq!(
        ext,
        [
            "nc", "nc", "nc", "nc", "tap", "tap", "ngc", "nc", "nc", "gcode", "g", "nc"
        ]
    );
    // Send to machine: the GRBL family, and LinuxCNC since `specs/bkdk` slice 1 step 6 (Frage dgrk A).
    let send: Vec<bool> = OutputFormat::ALL.iter().map(|f| f.can_send()).collect();
    assert_eq!(
        send,
        [
            true, true, true, true, false, false, true, false, false, false, false, false
        ]
    );
    for f in OutputFormat::ALL {
        assert_eq!(OutputFormat::parse(f.key()), Some(f));
    }
    assert!(OutputFormat::parse("fanuc").is_none());
}

#[test]
fn c3_c25_the_manual_flag_follows_the_change_style_and_the_pick_detail_the_extension() {
    for f in OutputFormat::ALL {
        let manual = f.dialect().manual_pause();
        assert_eq!(f.manual_change(), manual, "{f:?}");
        assert_eq!(f.pick_detail(), format!(".{}", f.extension()), "{f:?}");
        assert!(
            !f.label().is_empty() && f.file_type().ends_with("G-code"),
            "{f:?}"
        );
    }
    let probe: Vec<&str> = OutputFormat::ALL
        .iter()
        .filter(|f| f.probe())
        .map(|f| f.key())
        .collect();
    assert_eq!(probe, ["grbl", "grblm3", "grblstm", "smoothie"]);
}

#[test]
fn c3_the_grbl_twins_share_grbls_rules_and_differ_in_their_names() {
    for twin in [OutputFormat::GrblM3, OutputFormat::GrblStm] {
        assert_eq!(
            twin.dialect().manual_pause(),
            OutputFormat::Grbl.dialect().manual_pause(),
            "{twin:?}"
        );
        assert_eq!(twin.extension(), "nc");
        assert!(twin.can_send() && twin.manual_change());
        assert_ne!(twin.file_type(), OutputFormat::Grbl.file_type());
    }
}

#[test]
fn c30_c31_every_dialect_is_untested_and_a_proof_names_its_date() {
    for f in OutputFormat::ALL {
        match f.facts().hardware {
            None => assert!(!f.hardware_tested(), "{f:?}"),
            Some(proof) => {
                assert!(f.hardware_tested());
                let has_date = proof
                    .as_bytes()
                    .windows(10)
                    .any(|w| w[4] == b'-' && w[7] == b'-' && w[..4].iter().all(u8::is_ascii_digit));
                assert!(
                    has_date,
                    "{f:?}: the proof names controller, machine and date"
                );
            }
        }
    }
    assert!(OutputFormat::ALL.iter().all(|f| !f.hardware_tested()));
}

#[test]
fn bkdk_every_format_names_the_writer_of_its_own_key() {
    for f in OutputFormat::ALL {
        assert_eq!(f.dialect().key(), format!("mill-{}", f.key()), "{f:?}");
    }
}
