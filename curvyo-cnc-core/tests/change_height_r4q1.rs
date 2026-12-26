//! S1b-C33 (Frage r4q1), tester's golden of a MANUAL tool change (no changer) with a profile whose
//! change height is 45 mm and spin-up 7 s. The golden is the dialect writer's own text
//! (`CURVYO_BLESS=1` rewrites it); it was not made by the translator. `write_gcode` of the round
//! trip support then makes the connector (config built from the same profile, which now carries
//! both rows) hold that exact text, so the translator is compared with this golden, byte for byte.
#![allow(clippy::unwrap_used)]

#[path = "support/round_trip.rs"]
mod round_trip;

use crate::slice7_goldens::{fixture, golden, tool_change};
use curvyo_cnc_core::{GcodeHeader, OutputFormat, SpinUpS, ToolChange, build_job};
use curvyo_document_core::Length;
use round_trip::write_gcode;

fn text(format: OutputFormat, height_mm: f64, spin_up: f64) -> String {
    let ops = tool_change();
    let safe = Length::from_mm(5.0);
    let job = build_job(&ops, Length::from_mm(150.0), safe);
    let mut change = ToolChange::default_for(safe, Length::from_mm(60.0));
    change.change_height = Length::from_mm(height_mm);
    change.spin_up = SpinUpS::new(spin_up).unwrap();
    let header = GcodeHeader {
        page: "Tool changes",
        tool: &ops[0].tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    write_gcode(&job, &header, format, job.runs[0].tool.rpm)
}

#[test]
fn s1b_c33_a_manual_change_at_45_mm_and_7_s_is_the_dialect_golden_and_the_connector_holds_it() {
    let got = text(OutputFormat::Grbl, 45.0, 7.0);
    golden("cnc_grbl_tool_change_h45_s7.nc", &got);
    // against the default profile the text differs in the change height and the dwell only
    let default = text(OutputFormat::Grbl, 30.0, 3.0);
    assert_ne!(got, default);
    assert_eq!(got.lines().count(), default.lines().count());
    for (a, b) in got.lines().zip(default.lines()).filter(|(a, b)| a != b) {
        assert!(
            (a, b) == ("G0 Z45", "G0 Z30") || (a, b) == ("G4 P7", "G4 P3"),
            "{a} vs {b}"
        );
    }
    assert!(got.contains("M5\nG0 Z45\n(Tool change: T2 Flat 3.175 mm)\nM0\nM3 S12000\nG4 P7\n"));
    // the committed default golden is untouched by the two rows
    assert_eq!(default, fixture("cnc_grbl_tool_change.nc"));
}

#[test]
fn s1b_c33_the_same_profile_holds_in_the_other_families_a_connector_takes() {
    // the round trip support makes the connector of each family hold the dialect text
    for format in [OutputFormat::GrblHal, OutputFormat::LinuxCnc] {
        let got = text(format, 45.0, 7.0);
        assert_ne!(got, text(format, 30.0, 3.0), "{format:?}");
    }
}

/// S1b-C33: a job through the changer does not read the change height (the changer's own safe Z
/// and pocket Z rule); the spin-up still applies, as the dwell after the spindle restarts.
#[test]
fn s1b_c33_a_changer_job_ignores_the_change_height_and_keeps_the_spin_up() {
    let ops = tool_change();
    let safe = Length::from_mm(5.0);
    let job = build_job(&ops, Length::from_mm(150.0), safe);
    let changer = crate::changer_3q0n_s9::changer(2);
    let write = |height: f64, spin_up: f64| {
        let mut change = ToolChange::default_for(safe, Length::from_mm(60.0));
        change.change_height = Length::from_mm(height);
        change.spin_up = SpinUpS::new(spin_up).unwrap();
        let header = GcodeHeader {
            page: "ATC",
            tool: &ops[0].tool,
            safe,
            change: &change,
            program: &curvyo_library_core::ProgramLines::default(),
        };
        round_trip::write_gcode_changer(
            &job,
            &header,
            &changer,
            None,
            OutputFormat::Grbl,
            job.runs[0].tool.rpm,
        )
        .unwrap()
        .text
    };
    // the height alone changes nothing
    assert_eq!(write(45.0, 3.0), write(30.0, 3.0));
    // the spin-up alone changes the one dwell after the restart
    let (a, b) = (write(30.0, 7.0), write(30.0, 3.0));
    let differing: Vec<_> = a.lines().zip(b.lines()).filter(|(x, y)| x != y).collect();
    assert_eq!(a.lines().count(), b.lines().count());
    assert_eq!(differing, [("G4 P7", "G4 P3")]);
    assert!(!write(45.0, 7.0).contains("Z45"));
}
