//! `specs/bkdk-canonical-machine-interface` S1-C13, S1-C14: what the translation to the typed
//! spindle program does with foreign holes, the end of a job and the instruction indexes it
//! refuses by (step 3 review fixes).
#![allow(clippy::unwrap_used, missing_docs)]

use machine_formats_core::gcode::canonical::{Reader, parse, to_spindle_job};
use machine_formats_core::gcode::{Mm, MoveKind};

const HEAD: &str = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S10000\n";

fn translate(body: &str) -> Result<machine_formats_core::gcode::canonical::SpindleJob, String> {
    let parsed = parse(&format!("{HEAD}{body}")).unwrap();
    to_spindle_job(&parsed.program, &[], Mm(5.0)).map_err(|u| u.refusal(9).text(Reader::Connector))
}

#[test]
fn s1_c14_a_hole_after_a_cut_is_refused_instead_of_a_rapid_through_the_material() {
    let refused =
        translate("G0 Z5\nG0 X0 Y0\nG1 Z-2 F300\nG98 G81 X20 Y20 Z-5 R2 F100\nG0 Z5\nM5\nM2\n")
            .unwrap_err();
    assert_eq!(
        refused,
        "Line 9: G81 below the safe height cannot be translated yet"
    );
}

#[test]
fn s1_c14_a_hole_from_a_head_above_the_safe_height_never_drops_diagonally() {
    let job = translate("G0 Z20\nG98 G81 X20 Y20 Z-5 R2 F100\nG0 Z20\nM5\nM2\n").unwrap();
    let first = job.program.moves.iter().find(|m| m.to.x() > 0.0).unwrap();
    assert!((first.to.z() - 20.0).abs() < 1e-9, "over the hole at Z20");
    assert_eq!(first.kind, MoveKind::Rapid);
}

#[test]
fn s1_c14_a_return_height_above_the_safe_height_is_refused() {
    let refused = translate("G0 Z5\nG98 G81 X20 Y20 Z-5 R8 F100\nG0 Z5\nM5\nM2\n").unwrap_err();
    assert_eq!(
        refused,
        "Line 9: R8 above the safe height cannot be translated yet"
    );
}

#[test]
fn a_final_z_move_that_is_not_the_safe_height_is_kept_as_a_move() {
    let job = translate("G0 Z5\nG0 X1 Y1\nG1 Z-1 F100\nG0 Z2\nM5\nM2\n").unwrap();
    let last = job.program.moves.last().unwrap();
    assert!((last.to.z() - 2.0).abs() < 1e-9, "the Z2 stays");
    let before = translate("G0 Z5\nG0 X1 Y1\nG1 Z-1 F100\nG0 Z5\nM5\nM2\n").unwrap();
    let last = before.program.moves.last().unwrap();
    assert!(
        (last.to.z() - 5.0).abs() < 1e-9,
        "a raise from below the safe height before M5 stays: the writer stops the spindle first"
    );
    let after = translate("G0 Z5\nG0 X1 Y1\nG1 Z-1 F100\nM5\nG0 Z5\nM2\n").unwrap();
    let last = after.program.moves.last().unwrap();
    assert!(
        (last.to.z() + 1.0).abs() < 1e-9,
        "the raise after M5 is the writer's own"
    );
}
