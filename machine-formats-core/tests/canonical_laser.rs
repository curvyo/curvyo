//! `specs/bkdk-canonical-machine-interface` S1-C13, S1-C15 to S1-C17 for a laser job: canonical
//! text from `tests/fixtures/canonical/` translated to the GRBL text, against the stored goldens
//! (`CURVYO_BLESS=1` rewrites them). The translation is the first cut of slice 1 step 4: the
//! canonical program is turned into the typed laser program the writer reads.
#![allow(clippy::unwrap_used, missing_docs)]

use std::path::PathBuf;

use machine_formats_core::gcode::canonical;
use machine_formats_core::laser::{AirDrive, Dialect, LaserContext, to_laser_program, write};

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/canonical")
}

/// The GRBL text of the fixture `input` for a controller whose `S` maximum is `max`.
fn translated(input: &str, max: u16, pump: bool, drive: Option<&AirDrive>) -> String {
    let text = std::fs::read_to_string(dir().join(input)).unwrap();
    let parsed = canonical::parse(&text).unwrap();
    let context = LaserContext {
        max_power: max,
        homes: false,
        header_lines: Vec::new(),
        footer_lines: Vec::new(),
        air_pump: pump,
    };
    let typed = to_laser_program(&parsed.program, &context).unwrap();
    String::from_utf8(write(&typed, Dialect::Grbl, drive).bytes).unwrap()
}

fn golden(name: &str, text: &str) {
    let path = dir().join(name);
    if std::env::var_os("CURVYO_BLESS").is_some() {
        std::fs::write(&path, text).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(want == text, "{name} differs from its golden:\n{text}");
}

#[test]
fn s1_c15_the_raster_line_is_scaled_first_and_equal_scaled_stretches_merge() {
    let text = translated("raster_line.ngc", 255, false, None);
    golden("raster_line.laser-grbl.s255.gcode", &text);
    // 500 and 502 per mille are both S128 of 255: one move; 1 per mille is S0
    assert!(text.contains("G1 X2.000 Y0.000 F6000 S128\n"));
    assert!(text.contains("G1 X3.000 Y0.000 S0\n"));
    let thousand = translated("raster_line.ngc", 1000, false, None);
    golden("raster_line.laser-grbl.s1000.gcode", &thousand);
    assert!(thousand.contains("S500\n") && thousand.contains("S502\n"));
}

#[test]
fn s1_c16_a_dark_stretch_is_s0_under_m4_and_an_m5_rapid_and_m3_under_m3() {
    let m4 = translated("raster_grey_m4.ngc", 255, false, None);
    golden("raster_grey_m4.laser-grbl.s255.gcode", &m4);
    assert!(m4.contains("S0\n") && !m4.contains("G0 X3"));
    let m3 = translated("raster_grey_m3.ngc", 255, false, None);
    golden("raster_grey_m3.laser-grbl.s255.gcode", &m3);
    assert!(m3.contains("M5\nG0 X3.000 Y0.000\nM3 S255\n"));
}

#[test]
fn s1_c17_blocks_without_the_marker_are_each_a_block_with_s_scaled_and_no_merge() {
    let text = translated("raster_unmarked.ngc", 255, false, None);
    golden("raster_unmarked.laser-grbl.s255.gcode", &text);
    assert_eq!(text.matches("G1 ").count(), 5, "one block each, no merge");
    assert!(
        text.contains("G1 X3.000 Y0.000 S0\n"),
        "a dark stretch moves at the feed"
    );
}

#[test]
fn s1_c13_air_is_m8_m9_and_the_pump_flow_is_the_machines_output() {
    let with = translated(
        "air_pump.ngc",
        1000,
        true,
        Some(&AirDrive::Analog { output: 3 }),
    );
    golden("air_pump.laser-grbl.gcode", &with);
    assert!(with.contains("M67 E3 Q50\n") && with.contains("M8\n") && with.contains("M9\n"));
    let without = translated("air_no_pump.ngc", 1000, false, None);
    golden("air_no_pump.laser-grbl.gcode", &without);
    assert!(without.contains("M8\n") && !without.contains("M67"));
}

#[test]
fn s1_c13_the_pump_marker_of_a_machine_without_a_pump_is_refused_naming_it() {
    let text = std::fs::read_to_string(dir().join("air_pump.ngc")).unwrap();
    let parsed = canonical::parse(&text).unwrap();
    let context = LaserContext {
        max_power: 1000,
        homes: false,
        header_lines: Vec::new(),
        footer_lines: Vec::new(),
        air_pump: false,
    };
    let refused = to_laser_program(&parsed.program, &context).unwrap_err();
    assert_eq!(
        refused.refusal(5).text(canonical::Reader::Connector),
        "Line 5: add-on air is not mapped on this machine"
    );
}

#[test]
fn s1_c13_an_output_change_is_refused_in_slice_1_naming_it() {
    let text = "(curvyo canonical 1 laser)\nG21 G90 G17 G94\nM4 S0\nM64 P3\nM5\nM2\n";
    let parsed = canonical::parse(text).unwrap();
    let context = LaserContext {
        max_power: 1000,
        homes: true,
        header_lines: Vec::new(),
        footer_lines: Vec::new(),
        air_pump: true,
    };
    let refused = to_laser_program(&parsed.program, &context).unwrap_err();
    assert_eq!(
        refused.refusal(4).text(canonical::Reader::Connector),
        "Line 4: output 3 is not mapped on this machine"
    );
}

#[test]
fn s1_c13_the_pump_marker_round_trips_to_the_flow() {
    let text = std::fs::read_to_string(dir().join("air_pump.ngc")).unwrap();
    let parsed = canonical::parse(&text).unwrap();
    let context = LaserContext {
        max_power: 1000,
        homes: false,
        header_lines: Vec::new(),
        footer_lines: Vec::new(),
        air_pump: true,
    };
    let typed = to_laser_program(&parsed.program, &context).unwrap();
    assert_eq!(typed.blocks.iter().find_map(|b| b.flow), Some(50));
    assert!(
        canonical::write(&parsed.program)
            .text
            .contains("(curvyo addon air 50)\n")
    );
}
