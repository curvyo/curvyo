//! Acceptance test of `specs/bkdk` slice 1, step 6, S1-C29 (the dialect part): `mill-linuxcnc` is
//! sendable and the other export-only dialects stay export-only. Written by the tester from the
//! spec; the Export-equals-Send bytes and the buttons are the frontend's tests. The key naming is not
//! asserted: the cnc-core key is "linuxcnc", the connector family key "mill-linuxcnc" (report note).
#![allow(clippy::unwrap_used)]

use curvyo_cnc_core::OutputFormat;

#[test]
fn s1c29_can_send_for_mill_linuxcnc_and_the_export_only_dialects_stay_false() {
    for format in OutputFormat::ALL {
        let expected = matches!(
            format,
            OutputFormat::Grbl
                | OutputFormat::GrblM3
                | OutputFormat::GrblHal
                | OutputFormat::GrblStm
                | OutputFormat::LinuxCnc
                | OutputFormat::Smoothie
                | OutputFormat::Duet
        );
        assert_eq!(format.can_send(), expected, "{}", format.key());
    }
}
