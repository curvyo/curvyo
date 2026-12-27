//! `specs/bkdk-canonical-machine-interface` S4-C2 (canonical), S4-C4, S4-C5, S4-C6 (ADR zy8h decision 3): a canonical laser job
//! translated for the `FluidNC`, Smoothieware and Marlin rows, bytes against goldens and what a row cannot say refused with its line
//! and the controller's name before any byte. Goldens and `.txt` refusals are in `tests/fixtures/canonical/` (`CURVYO_BLESS=1`
//! rewrites them). Every word of the three rows is unverified against real firmware.
#![allow(clippy::unwrap_used, missing_docs)]

use std::path::PathBuf;

use machine_formats_core::gcode::canonical::{
    Facts, Reader, Refusal, Setup, Translation, parse, write_dialect,
};
use machine_formats_core::gcode::{
    AirChoice, AirFlow, HookId, LaserSection, MachineConfig, OutputEntry, OutputKind, OutputNo,
    OutputTarget, PinNo,
};
use machine_formats_core::laser::Dialect;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/canonical")
}

fn input(case: &str) -> String {
    std::fs::read_to_string(dir().join(format!("{case}.ngc"))).unwrap()
}

fn golden(name: &str, text: &str) {
    let path = dir().join(name);
    if std::env::var_os("CURVYO_BLESS").is_some() {
        std::fs::write(&path, text).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(want == text, "{name} differs from its golden:\n{text}");
}

fn translate(
    case: &str,
    key: &str,
    s_max: u16,
    config: Option<&MachineConfig>,
) -> Result<Translation, Refusal> {
    let setup = Setup {
        config,
        tools: &[],
        z_travel: None,
    };
    let facts = Facts { s_max, air: None };
    write_dialect(&parse(&input(case)).unwrap(), key, &facts, &setup)
}

/// The bytes golden `<case>.<key>[.s<max>].gcode`.
fn bytes(case: &str, key: &str, s_max: Option<u16>, config: Option<&MachineConfig>) -> String {
    let name = s_max.map_or(format!("{case}.{key}.gcode"), |m| {
        format!("{case}.{key}.s{m}.gcode")
    });
    let t = translate(case, key, s_max.unwrap_or(1000), config).unwrap();
    golden(&name, &t.text);
    t.text
}

/// The refusal golden `<case>.<key>.txt`: the text a connector and the app show, one line, no byte written.
fn refused(case: &str, key: &str, config: Option<&MachineConfig>) -> String {
    let text = translate(case, key, 1000, config)
        .unwrap_err()
        .text(Reader::Connector);
    golden(&format!("{case}.{key}.txt"), &format!("{text}\n"));
    text
}

fn config(dialect: Dialect, air: AirChoice, outputs: Vec<OutputEntry>) -> MachineConfig {
    let mut section = LaserSection::new(dialect);
    section.air = air;
    MachineConfig {
        spindle: None,
        laser: Some(section),
        outputs,
    }
}

fn entry(output: u32, kind: OutputKind, target: OutputTarget) -> OutputEntry {
    OutputEntry {
        output: OutputNo::new(output).unwrap(),
        name: None,
        kind,
        target,
    }
}

fn pin(n: u32) -> OutputTarget {
    OutputTarget::Pin {
        number: PinNo::new(n).unwrap(),
    }
}

fn air_hook() -> Vec<OutputEntry> {
    vec![entry(
        3,
        OutputKind::Analog,
        OutputTarget::Hook {
            id: HookId::new("air").unwrap(),
            safe: AirFlow::new(0).unwrap(),
        },
    )]
}

fn marker() -> AirChoice {
    AirChoice::Marker {
        hook: HookId::new("air").unwrap(),
        default_flow_pct: AirFlow::new(50).unwrap(),
    }
}

fn analog() -> AirChoice {
    AirChoice::Analog {
        output: machine_formats_core::gcode::AirOutput::new(3).unwrap(),
        default_flow_pct: AirFlow::new(50).unwrap(),
    }
}

#[test]
fn s4_c2_air_assist_is_m8_m9_on_fluidnc_and_marlin_and_a_refusal_on_smoothieware() {
    for key in ["laser-fluidnc", "laser-marlin"] {
        let text = bytes("air_no_pump", key, None, None);
        assert!(text.contains("M8\n") && text.contains("M9\n"), "{text}");
    }
    assert_eq!(
        refused("air_no_pump", "laser-smoothie", None),
        "Line 5: Smoothieware has no air assist word yet"
    );
    // the same job without air is Smoothieware's bytes
    let text = bytes("no_air", "laser-smoothie", None, None);
    assert!(!text.contains("M8") && !text.contains("M5"), "{text}");
}

#[test]
fn s4_c5_the_air_pump_marker_is_written_on_fluidnc_as_on_grbl_and_refused_on_the_others() {
    let on = |dialect| config(dialect, marker(), air_hook());
    let text = bytes(
        "air_pump",
        "laser-fluidnc",
        None,
        Some(&on(Dialect::FluidNc)),
    );
    assert!(text.contains("(curvyo addon air 50)\n"), "{text}");
    let grbl = translate("air_pump", "laser-grbl", 1000, Some(&on(Dialect::Grbl))).unwrap();
    assert_eq!(text, grbl.text, "FluidNC speaks GRBL's marker");
    assert_eq!(
        refused("air_pump", "laser-smoothie", None),
        "Line 5: Smoothieware has no air assist word yet"
    );
    assert_eq!(
        refused("air_pump", "laser-marlin", Some(&on(Dialect::Marlin))),
        "Line 5: Marlin takes no outputs yet"
    );
}

#[test]
fn s4_c5_the_pump_marker_names_the_dialect_also_with_no_pump_configured() {
    assert_eq!(
        refused("air_pump", "laser-marlin", None),
        "Line 5: Marlin takes no outputs yet"
    );
}

#[test]
fn s4_c5_an_analog_air_pump_is_refused_on_the_three_rows_but_dropped_on_grbl() {
    for (dialect, key, name) in [
        (Dialect::FluidNc, "laser-fluidnc", "FluidNC"),
        (Dialect::Marlin, "laser-marlin", "Marlin"),
    ] {
        let cfg = config(dialect, analog(), air_hook());
        let e = translate("air_pump", key, 1000, Some(&cfg)).unwrap_err();
        assert_eq!(
            e.text(Reader::Connector),
            format!("Line 5: {name} has no analog air output yet")
        );
    }
    let cfg = config(Dialect::Grbl, analog(), air_hook());
    assert!(translate("air_no_pump", "laser-grbl", 1000, Some(&cfg)).is_ok());
}

#[test]
fn s4_c5_outputs_and_markers_are_refused_by_name_where_the_row_reaches_none() {
    let text = "(curvyo canonical 1 laser)\nG21\nG90\nM4 S0\nM64 P1\nG0 X0 Y0\nM5\nM2\n";
    let marker_text = text.replace("M64 P1", "(curvyo addon relay 1)");
    for key in ["laser-smoothie", "laser-marlin"] {
        for job in [text, marker_text.as_str()] {
            let name = if key == "laser-marlin" {
                "Marlin"
            } else {
                "Smoothieware"
            };
            let e = write_dialect(
                &parse(job).unwrap(),
                key,
                &Facts::default(),
                &Setup::default(),
            )
            .unwrap_err();
            assert_eq!(
                e.text(Reader::Connector),
                format!("Line 5: {name} takes no outputs yet")
            );
        }
    }
    // FluidNC takes S2-C4's words for a pin it cannot write
    let cfg = config(
        Dialect::FluidNc,
        AirChoice::None,
        vec![entry(1, OutputKind::Digital, pin(3))],
    );
    let e = write_dialect(
        &parse(text).unwrap(),
        "laser-fluidnc",
        &Facts::default(),
        &Setup {
            config: Some(&cfg),
            ..Setup::default()
        },
    )
    .unwrap_err();
    assert_eq!(
        e.text(Reader::Connector),
        "Line 5: output 1 is a pin and laser-fluidnc writes no M64"
    );
}

#[test]
fn s4_c6_constant_power_is_m3_i_on_marlin_and_fluidnc_and_refused_on_smoothieware() {
    for key in ["laser-fluidnc", "laser-marlin"] {
        let text = bytes("raster_grey_m3", key, Some(255), None);
        assert!(
            text.contains(if key == "laser-marlin" {
                "M3 I S0\n"
            } else {
                "M3 S0\n"
            }),
            "{text}"
        );
    }
    assert_eq!(
        refused("raster_grey_m3", "laser-smoothie", None),
        "Line 4: Smoothieware has no constant power mode"
    );
}

#[test]
fn s4_c2_s4_c4_the_dynamic_raster_is_written_per_row_with_its_own_scale() {
    let fluid = bytes("raster_grey_m4", "laser-fluidnc", Some(255), None);
    assert!(
        fluid.contains("S128\n") && fluid.contains("M4 S0\n"),
        "{fluid}"
    );
    let smoothie = bytes("raster_grey_m4", "laser-smoothie", Some(255), None);
    assert!(
        smoothie.contains("S0.500\n") && !smoothie.contains("M4"),
        "{smoothie}"
    );
    let marlin = bytes("raster_grey_m4", "laser-marlin", Some(255), None);
    assert!(
        marlin.contains("M4 I S0\n") && marlin.contains("M5 I\n"),
        "{marlin}"
    );
}

#[test]
fn s4_c4_homing_is_dollar_h_on_fluidnc_g28_on_marlin_and_a_refusal_on_smoothieware() {
    assert!(bytes("laser_home", "laser-fluidnc", None, None).contains("$H\n"));
    assert!(bytes("laser_home", "laser-marlin", None, None).contains("G28\n"));
    assert_eq!(
        refused("laser_home", "laser-smoothie", None),
        "Line 3: Smoothieware cannot home from a job yet"
    );
}

#[test]
fn s4_c5_a_refusal_is_the_first_line_of_the_file_and_names_nothing_written() {
    // home at line 3 comes before the M8 at line 9
    let text = input("laser_home").replace("M5\nG0 X0 Y0", "M8\nG0 X5 Y0\nM9\nM5\nG0 X0 Y0");
    let e = write_dialect(
        &parse(&text).unwrap(),
        "laser-smoothie",
        &Facts::default(),
        &Setup::default(),
    )
    .unwrap_err();
    assert_eq!(
        e.text(Reader::Connector),
        "Line 3: Smoothieware cannot home from a job yet"
    );
    // the grblHAL and GRBL rows refuse none of this
    for key in ["laser-grbl", "laser-grblhal"] {
        assert!(translate("laser_home", key, 1000, None).is_ok());
        assert!(translate("raster_grey_m3", key, 255, None).is_ok());
    }
}
