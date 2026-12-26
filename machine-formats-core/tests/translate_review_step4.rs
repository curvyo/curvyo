//! `specs/bkdk-canonical-machine-interface` S1-C13, S1-C14, S1-C18: what the translation to a
//! dialect refuses or orders correctly where the typed writers would otherwise move the head or
//! the spindle wrongly (the architect's review of step 4).
#![allow(clippy::unwrap_used, missing_docs)]

use machine_formats_core::gcode::canonical::{Facts, Translation, parse, write_dialect};

fn job(body: &str) -> String {
    format!("(curvyo canonical 1 spindle)\nG21 G90 G17 G94\n{body}")
}

fn translate(body: &str) -> Result<Translation, String> {
    let parsed = parse(&job(body)).unwrap();
    write_dialect(
        &parsed,
        "mill-grbl",
        &Facts::default(),
        &machine_formats_core::gcode::canonical::Setup::default(),
    )
    .map_err(|r| r.to_string())
}

fn position(lines: &[&str], from: usize, what: &str) -> usize {
    from + lines[from..].iter().position(|l| *l == what).unwrap()
}

#[test]
fn the_spindle_stops_after_the_raise_when_the_file_raises_first() {
    let text = translate("M3 S10000\nG0 Z5\nG0 X0 Y0\nG1 Z-1 F100\nG0 Z5\nM5\nM2\n")
        .unwrap()
        .text;
    let lines: Vec<&str> = text.lines().collect();
    let cut = position(&lines, 0, "G1 Z-1 F100");
    let raise = position(&lines, cut, "G0 Z5");
    let stop = position(&lines, cut, "M5");
    assert!(raise < stop, "raised before M5:\n{text}");
}

#[test]
fn a_raise_from_below_the_safe_height_is_not_swallowed_into_the_end() {
    let text = translate("M3 S10000\nG0 Z5\nG1 Z-1 F100\nG0 Z5\nM5\nM2\n")
        .unwrap()
        .text;
    let lines: Vec<&str> = text.lines().collect();
    let cut = position(&lines, 0, "G1 Z-1 F100");
    assert!(
        lines[cut + 1..]
            .iter()
            .take_while(|l| **l != "M5")
            .any(|l| *l == "G0 Z5"),
        "{text}"
    );
}

const TWO_TOOLS: &str = "T1 M6\nM3 S12000\nG0 Z5\nG0 X0 Y0\nG1 Z-1 F100\nG0 Z5\n";

#[test]
fn a_word_right_after_a_tool_change_is_refused() {
    let refused = translate(&format!(
        "{TWO_TOOLS}T2 M6\nM4 S8000\nG0 X10 Y10\nG1 Z-1 F100\nG0 Z5\nM5\nM2\n"
    ))
    .unwrap_err();
    assert_eq!(
        refused,
        "Line 10: M4 right after a tool change cannot be translated yet"
    );
    let refused = translate(&format!(
        "{TWO_TOOLS}T2 M6\nM8\nM3 S8000\nG0 X10 Y10\nG1 Z-1 F100\nG0 Z5\nM5\nM2\n"
    ))
    .unwrap_err();
    assert_eq!(
        refused,
        "Line 10: M7, M8 or M9 right after a tool change cannot be translated yet"
    );
}

#[test]
fn a_pause_before_the_spindle_start_is_refused() {
    let refused = translate("M0\nM3 S10000\nG0 Z5\nG1 Z-1 F100\nG0 Z5\nM5\nM2\n").unwrap_err();
    assert_eq!(
        refused,
        "Line 3: M0 before the spindle start cannot be translated yet"
    );
}

#[test]
fn a_repeated_tool_keeps_the_speed_of_each_change() {
    let text = translate(&format!(
        "{TWO_TOOLS}T2 M6\nM3 S8000\nG0 X10 Y10\nG1 Z-1 F100\nG0 Z5\nT1 M6\nM3 S18000\nG0 X20 Y20\nG1 Z-1 F100\nG0 Z5\nM5\nM2\n"
    ))
    .unwrap()
    .text;
    assert!(
        text.contains("S18000"),
        "the second T1 runs at 18000:\n{text}"
    );
    assert_eq!(text.matches("S12000").count(), 1, "{text}");
}

#[test]
fn a_tool_change_below_the_safe_height_is_refused() {
    let refused = translate(
        "T1 M6\nM3 S12000\nG0 Z5\nG0 X0 Y0\nG1 Z-1 F100\nT2 M6\nM3 S8000\nG0 X10 Y10\nG1 Z-1 F100\nG0 Z5\nM5\nM2\n",
    )
    .unwrap_err();
    assert_eq!(
        refused,
        "Line 8: a tool change below the safe height cannot be translated yet"
    );
}

#[test]
fn a_hole_before_the_first_z_move_is_refused() {
    let refused =
        translate("M3 S10000\nG0 X5 Y5\nG98 G81 X20 Y20 Z-5 R2 F100\nG0 Z5\nM5\nM2\n").unwrap_err();
    assert_eq!(
        refused,
        "Line 5: a drill cycle before the first Z move cannot be translated yet"
    );
}

#[test]
fn a_safe_height_at_or_below_zero_or_missing_is_refused() {
    let refused = translate("M3 S10000\nG0 Z0\nG1 Z-1 F100\nG0 Z0\nM5\nM2\n").unwrap_err();
    assert_eq!(
        refused,
        "Line 4: a first G0 Z at or below Z0 cannot be translated yet"
    );
    let refused = translate("M3 S10000\nG0 X1 Y1\nG1 Z-1 F100\nM5\nM2\n").unwrap_err();
    assert_eq!(
        refused,
        "Line 3: a program without a G0 Z lift cannot be translated yet"
    );
}

#[test]
fn an_arc_whose_end_is_off_its_circle_is_refused() {
    let body = |end: &str| {
        format!("M3 S10000\nG0 Z5\nG0 X0 Y0\nG1 Z-1 F100\nG2 {end} I5 J0 F100\nG0 Z5\nM5\nM2\n")
    };
    assert!(translate(&body("X10 Y0")).is_ok());
    assert!(translate(&body("X10.004 Y0")).is_ok(), "within 5 um");
    let refused = translate(&body("X12 Y0")).unwrap_err();
    assert_eq!(
        refused,
        "Line 7: an arc whose end is not on its circle cannot be translated yet"
    );
}
