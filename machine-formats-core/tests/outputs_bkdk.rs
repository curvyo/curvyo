//! `specs/bkdk-canonical-machine-interface` S2-C3 to S2-C5, S2-C7, S2-C8 (ADR 57jb): the output
//! words and markers of a canonical job resolved against the config's `outputs`. Goldens and
//! refusals are in `tests/fixtures/outputs/` (`CURVYO_BLESS=1` rewrites them); the air pump through
//! an output is equal to the format-1 choice of the same machine.
#![allow(clippy::unwrap_used, missing_docs)]

use std::path::PathBuf;

use machine_formats_core::gcode::canonical::{
    Facts, HookUse, Reader, Refusal, Setup, Translation, parse, write_dialect,
};
use machine_formats_core::gcode::{
    AirChoice, AirFlow, HookId, LaserSection, MachineConfig, OutputEntry, OutputKind, OutputNo,
    OutputTarget, PinNo,
};
use machine_formats_core::laser::Dialect;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/outputs")
}

fn input(name: &str) -> String {
    std::fs::read_to_string(dir().join(name)).unwrap()
}

fn golden(path: &std::path::Path, text: &str) {
    if std::env::var_os("CURVYO_BLESS").is_some() {
        std::fs::write(path, text).unwrap();
    }
    let want = std::fs::read_to_string(path).unwrap_or_default();
    assert!(
        want == text,
        "{} differs from its golden:\n{text}",
        path.display()
    );
}

fn entry(output: u32, kind: OutputKind, target: OutputTarget) -> OutputEntry {
    OutputEntry {
        output: OutputNo::new(output).unwrap(),
        name: None,
        kind,
        target,
    }
}

fn hook(id: &str) -> OutputTarget {
    OutputTarget::Hook {
        id: HookId::new(id).unwrap(),
        safe: AirFlow::new(0).unwrap(),
    }
}

/// 1 digital pin 3, 2 digital hook `relay`, 3 analog hook `air`, 4 analog pin 1.
fn outputs() -> Vec<OutputEntry> {
    vec![
        entry(
            1,
            OutputKind::Digital,
            OutputTarget::Pin {
                number: PinNo::new(3).unwrap(),
            },
        ),
        entry(2, OutputKind::Digital, hook("relay")),
        entry(3, OutputKind::Analog, hook("air")),
        entry(
            4,
            OutputKind::Analog,
            OutputTarget::Pin {
                number: PinNo::new(1).unwrap(),
            },
        ),
    ]
}

fn config(air: AirChoice) -> MachineConfig {
    let mut section = LaserSection::new(Dialect::GrblHal);
    section.air = air;
    MachineConfig {
        spindle: None,
        laser: Some(section),
        outputs: outputs(),
    }
}

fn air_output(n: u32) -> AirChoice {
    AirChoice::Output {
        output: OutputNo::new(n).unwrap(),
        default_flow_pct: AirFlow::new(50).unwrap(),
    }
}

fn translate(text: &str, key: &str, config: &MachineConfig) -> Result<Translation, Refusal> {
    let setup = Setup {
        config: Some(config),
        tools: &[],
        z_travel: None,
    };
    write_dialect(&parse(text).unwrap(), key, &Facts::default(), &setup)
}

fn refused(text: &str, key: &str) -> String {
    translate(text, key, &config(AirChoice::None))
        .unwrap_err()
        .text(Reader::Connector)
}

#[test]
fn s2_c3_c4_a_spindle_job_writes_a_pin_word_a_hook_output_and_a_marker_between_the_moves() {
    let t = translate(
        &input("spindle_switch.ngc"),
        "mill-grblhal",
        &config(AirChoice::None),
    )
    .unwrap();
    golden(&dir().join("spindle_switch.mill-grblhal.gcode"), &t.text);
    assert!(t.text.contains("M64 P3\n"));
    assert_eq!(t.text.matches("G4 P0\n").count(), 2, "{}", t.text);
    assert!(t.text.contains("G4 P0\n(curvyo addon relay 0)\n"));
    assert!(t.text.contains("G4 P0\n(curvyo addon light 100)\n"));
    // the file's own G4 P0 before the marker is the one the switch writes
    assert_eq!(
        t.hooks
            .iter()
            .map(|h| (h.id.as_str(), h.output.map(OutputNo::get), h.line))
            .collect::<Vec<_>>(),
        [("relay", Some(2), 11), ("light", None, 14)]
    );
}

#[test]
fn s2_c3_a_hook_output_is_the_same_bytes_on_every_gcode_dialect() {
    let text = input("spindle_switch.ngc").replace("M64 P1\n", "");
    let cfg = config(AirChoice::None);
    for key in [
        "mill-grbl",
        "mill-grblhal",
        "mill-linuxcnc",
        "mill-smoothie",
    ] {
        let t = translate(&text, key, &cfg).unwrap();
        assert!(
            t.text.contains("G4 P0\n(curvyo addon relay 0)\n"),
            "{key}: {}",
            t.text
        );
    }
}

#[test]
fn s2_c3_c4_c7_a_laser_job_switches_dark_and_is_never_stopped_by_the_cannot_stop_rule() {
    let cfg = config(AirChoice::None);
    let t = translate(&input("laser_switch.ngc"), "laser-grblhal", &cfg).unwrap();
    golden(&dir().join("laser_switch.laser-grblhal.gcode"), &t.text);
    assert!(t.text.contains("M64 P3\n") && t.text.contains("M63 P3\n"));
    assert!(t.text.contains("G4 P0\n(curvyo addon relay 0)\n"));
    // the same job on a controller without pin words is refused with its line
    let e = translate(&input("laser_switch.ngc"), "laser-grbl", &cfg).unwrap_err();
    assert_eq!(
        e.text(Reader::Connector),
        "Line 6: output 1 is a pin and laser-grbl writes no M64"
    );
}

#[test]
fn s2_c8_the_air_pump_through_a_hook_output_is_the_format_1_marker_bytes() {
    let through = translate(
        &input("laser_air.ngc"),
        "laser-grblhal",
        &config(air_output(3)),
    )
    .unwrap();
    let oracle = translate(
        &input("laser_air_marker.ngc"),
        "laser-grblhal",
        &config(AirChoice::Marker {
            hook: HookId::new("air").unwrap(),
            default_flow_pct: AirFlow::new(50).unwrap(),
        }),
    )
    .unwrap();
    assert_eq!(through.text, oracle.text);
    assert!(through.text.contains("G4 P0\n(curvyo addon air 40)\n"));
    let uses: Vec<_> = through
        .hooks
        .iter()
        .map(|h| (h.id.as_str(), h.output.map(OutputNo::get)))
        .collect();
    assert_eq!(uses, [("air", Some(3)), ("air", Some(3))]);
    assert_eq!(oracle.hooks.len(), 2);
    assert!(oracle.hooks.iter().all(|h: &HookUse| h.output.is_none()));
}

#[test]
fn s2_c8_the_air_pump_through_a_pin_output_is_the_format_1_analog_bytes() {
    let text = input("laser_air.ngc").replace("E3", "E4");
    let through = translate(&text, "laser-grblhal", &config(air_output(4))).unwrap();
    let oracle = translate(
        &input("laser_air_marker.ngc"),
        "laser-grblhal",
        &config(AirChoice::Analog {
            output: machine_formats_core::gcode::AirOutput::new(1).unwrap(),
            default_flow_pct: AirFlow::new(50).unwrap(),
        }),
    )
    .unwrap();
    assert_eq!(through.text, oracle.text);
    assert!(through.text.contains("M67 E1 Q40\n"));
    assert_eq!(through.hooks, []);
}

#[test]
fn s2_c3_a_marker_with_no_config_is_a_hook_switch_and_the_air_marker_needs_a_pump() {
    let text = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S9000\nG0 Z5\n(curvyo addon light 100)\nG0 X1\nM5\nM2\n";
    let t = write_dialect(
        &parse(text).unwrap(),
        "mill-grbl",
        &Facts::default(),
        &Setup::default(),
    )
    .unwrap();
    assert!(t.text.contains("G4 P0\n(curvyo addon light 100)\n"));
    assert_eq!(t.hooks.len(), 1);
}

#[test]
fn s2_c3_c4_c5_c7_each_refusal_row_has_its_golden_and_its_words() {
    let rows = [
        (
            "not_mapped",
            "mill-grblhal",
            "Line 5: output 9 is not mapped on this machine",
        ),
        (
            "digital_word_on_analog",
            "mill-grblhal",
            "Line 5: output 4 is analog and M64 sets a digital output",
        ),
        (
            "analog_word_on_digital",
            "mill-grblhal",
            "Line 5: output 1 is digital and M67 sets an analog output",
        ),
        (
            "q_outside",
            "mill-grblhal",
            "Line 5: Q 130 is outside 0 to 100",
        ),
        (
            "pin_on_mill_grbl",
            "mill-grbl",
            "Line 5: output 1 is a pin and mill-grbl writes no M64",
        ),
        (
            "hook_cannot_stop",
            "mill-grblhal",
            "Line 7: output 2 is on a hook and the machine cannot stop here",
        ),
        (
            "marker_cannot_stop",
            "mill-grblhal",
            "Line 7: add-on light is on a hook and the machine cannot stop here",
        ),
        (
            "laser_air_without_pump",
            "laser-grblhal",
            "Line 5: add-on air is not mapped on this machine",
        ),
    ];
    let folder = dir().join("refuse");
    for (case, key, words) in rows {
        let text = std::fs::read_to_string(folder.join(format!("{case}.ngc"))).unwrap();
        let got = refused(&text, key);
        assert_eq!(got, words, "{case}");
        golden(&folder.join(format!("{case}.txt")), &format!("{got}\n"));
    }
}

#[test]
fn s2_c7_a_hook_output_between_two_cuts_is_refused_and_a_rapid_on_either_side_allows_it() {
    let body = |before: &str, after: &str| {
        format!(
            "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S12000\nG0 Z5\n{before}\nM65 P2\n{after}\nG0 Z5\nM5\nM2\n"
        )
    };
    let cut = "G1 X5 F300";
    assert!(refused(&body(cut, cut), "mill-grblhal").ends_with("cannot stop here"));
    assert!(
        translate(
            &body("G0 X1", cut),
            "mill-grblhal",
            &config(AirChoice::None)
        )
        .is_ok()
    );
    assert!(
        translate(
            &body(cut, "G0 X1"),
            "mill-grblhal",
            &config(AirChoice::None)
        )
        .is_ok()
    );
    // a pin is never refused by the rule
    let pin = body(cut, cut).replace("M65 P2", "M65 P1");
    assert!(translate(&pin, "mill-grblhal", &config(AirChoice::None)).is_ok());
}

/// ADR 57jb decision 2 (permit over refuse): a dwell or a pause between the cuts is a stop, on
/// either side of the change; the `G4 P0` the switch writes itself is not.
#[test]
fn s2_c7_a_dwell_or_a_pause_between_two_cuts_lets_a_hook_output_through() {
    let text = std::fs::read_to_string(dir().join("hook_between_cuts_dwell.ngc")).unwrap();
    let t = translate(&text, "mill-grblhal", &config(AirChoice::None)).unwrap();
    golden(
        &dir().join("hook_between_cuts_dwell.mill-grblhal.gcode"),
        &t.text,
    );
    let cut = "G1 X5 F300";
    let body = |before: &str, after: &str| {
        format!(
            "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S12000\nG0 Z5\n{cut}\n{before}\nM65 P2\n{after}\nG1 X9 F300\nG0 Z5\nM5\nM2\n"
        )
    };
    for (before, after) in [
        ("G4 P2", "G1 X7 F300"),
        ("G1 X7 F300", "M0"),
        ("G4 P0", "G1 X7 F300"),
    ] {
        let got = translate(
            &body(before, after),
            "mill-grblhal",
            &config(AirChoice::None),
        );
        // the switch's own `G4 P0` is no stop: only that case is still refused
        assert_eq!(got.is_ok(), before != "G4 P0", "{before} / {after}");
    }
}

/// A hook switch right after a tool change is written after the change, in the file's order (the
/// tester's open item 3 proved: this job is translated, not refused).
#[test]
fn s2_c3_a_switch_right_after_a_tool_change_is_written_after_it() {
    let job = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nT1 M6\nM62 P2\nM3 S12000\nG0 Z5\n\
               G0 X10 Y10\nM63 P2\nG0 Z5\nM5\nM2\n";
    let t = translate(job, "mill-grblhal", &config(AirChoice::None)).unwrap();
    let at = |needle: &str| {
        t.text
            .find(needle)
            .unwrap_or_else(|| panic!("{needle}:\n{}", t.text))
    };
    assert!(at("M6") < at("(curvyo addon relay 100)"), "{}", t.text);
    assert!(
        at("(curvyo addon relay 100)") < at("(curvyo addon relay 0)"),
        "{}",
        t.text
    );
    assert_eq!(t.hooks.len(), 2, "{}", t.text);
}

#[test]
fn s2_c3_the_first_refusal_in_the_file_wins() {
    let text = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S9000\nG0 Z5\nM64 P1\nM4 S9000\nM64 P9\nG0 X1\nM5\nM2\n";
    assert_eq!(
        refused(text, "mill-smoothie"),
        "Line 5: output 1 is a pin and mill-smoothie writes no M64"
    );
}

#[test]
fn s2_c7_a_switch_before_the_spindle_start_is_written_not_refused() {
    let t = translate(
        &input("spindle_switch_first.ngc"),
        "mill-grblhal",
        &config(AirChoice::None),
    )
    .unwrap();
    golden(
        &dir().join("spindle_switch_first.mill-grblhal.gcode"),
        &t.text,
    );
    assert!(t.text.contains("M64 P3\n"), "{}", t.text);
    assert!(t.text.contains("(curvyo addon relay 100)"), "{}", t.text);
}
