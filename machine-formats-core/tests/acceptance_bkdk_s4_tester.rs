//! Tester's acceptance tests of `specs/bkdk-canonical-machine-interface` slice 4 (further G-code
//! laser dialects) at the level of the formats crate: S4-C1 to S4-C7. Written from
//! specification.md and the ADR zy8h row table before the implementation was read; every
//! expectation is a whole text typed here by hand (derived from the GRBL goldens of slices 1 to 3
//! and the ADR's rules per row), never blessed from the writer.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

use machine_formats_core::gcode::MachineConfig;
use machine_formats_core::gcode::canonical::{Facts, Reader, Reason, Setup, parse, write_dialect};
use machine_formats_core::laser::Dialect;
use machine_formats_core::units::{MmPerMin, PerMille};

fn translate(
    job: &str,
    key: &str,
    s_max: u16,
    cfg: Option<&MachineConfig>,
) -> Result<String, String> {
    let setup = Setup {
        config: cfg,
        tools: &[],
        z_travel: None,
    };
    let facts = Facts {
        s_max,
        ..Facts::default()
    };
    write_dialect(&parse(job).unwrap(), key, &facts, &setup)
        .map(|t| t.text)
        .map_err(|r| r.text(Reader::Connector))
}

fn config(text: &str) -> MachineConfig {
    serde_json::from_str(text).unwrap()
}

const AIR: &str = "(curvyo canonical 1 laser)\nG21\nG90\nM4 S0\nM8\nG0 X0 Y0\nG1 X5 Y0 S500 F6000\nM9\nG0 X0 Y0\nM5\nM2\n";
const NO_AIR: &str = "(curvyo canonical 1 laser)\nG21\nG90\nM4 S0\nG0 X0 Y0\nG1 X5 Y0 S500 F6000\nG0 X0 Y0\nM5\nM2\n";
const MARKER: &str = "(curvyo canonical 1 laser)\nG21\nG90\nM4 S0\n(curvyo addon air 50)\nM8\nG0 X0 Y0\nG1 X5 Y0 S500 F6000\nM9\nG0 X0 Y0\nM5\nM2\n";
const RASTER_M4: &str = "(curvyo canonical 1 laser)\nG21\nG90\nM4 S0\nG0 X0 Y0\n(curvyo raster 5)\nG1 X1 Y0 S500 F6000\nG1 X2 Y0 S502\nG1 X3 Y0 S1\nG1 X4 Y0 S1000\nG1 X5 Y0 S1000\nM5\nM2\n";
const RASTER_M3: &str = "(curvyo canonical 1 laser)\nG21\nG90\nM3 S0\nG0 X0 Y0\n(curvyo raster 5)\nG1 X1 Y0 S500 F6000\nG1 X2 Y0 S502\nG1 X3 Y0 S1\nG1 X4 Y0 S1000\nG1 X5 Y0 S1000\nM5\nM2\n";
const HOME: &str = "(curvyo canonical 2 laser)\n(laser_home: home first)\n(curvyo home)\nG21 G90 G17 G94\nM4 S0\nG0 X5 Y5\nG1 X20 Y5 F6000 S500\nM5\nG0 X0 Y0\nM2\n";

// ---------------------------------------------------------------- S4-C2 / S4-C3 air program

#[test]
fn s4_c2_the_air_program_on_grbl_and_fluidnc_is_the_same_whole_text() {
    let want = "G21\nG90\nG17\nM5\nM4 S0\nG0 X0.000 Y0.000\nM8\nG1 X5.000 Y0.000 F6000 S128\nM5\nM9\nG0 X0.000 Y0.000\n";
    assert_eq!(translate(AIR, "laser-grbl", 255, None).unwrap(), want);
    assert_eq!(translate(AIR, "laser-fluidnc", 255, None).unwrap(), want);
}

#[test]
fn s4_c2_the_air_program_on_marlin_is_inline_without_g21_and_g17() {
    let want = "G90\nM5\nM4 I S0\nG0 X0.000 Y0.000\nM8\nG1 X5.000 Y0.000 F6000 S128\nM5 I\nM9\nG0 X0.000 Y0.000\n";
    // Marlin's S is its own 0..255 whatever the caller's maximum
    assert_eq!(translate(AIR, "laser-marlin", 255, None).unwrap(), want);
    assert_eq!(translate(AIR, "laser-marlin", 1000, None).unwrap(), want);
}

#[test]
fn s4_c2_the_air_program_on_smoothie_is_refused_by_name_with_the_line() {
    assert_eq!(
        translate(AIR, "laser-smoothie", 255, None).unwrap_err(),
        "Line 5: Smoothieware has no air assist word yet"
    );
}

#[test]
fn s4_c2_the_same_job_without_air_gives_the_smoothie_fraction_text() {
    let want = "G21\nG90\nG17\nG0 X0.000 Y0.000\nG1 X5.000 Y0.000 F6000 S0.500\nG0 X0.000 Y0.000\n";
    // the controller's maximum is ignored: a fraction of 1
    assert_eq!(
        translate(NO_AIR, "laser-smoothie", 255, None).unwrap(),
        want
    );
    assert_eq!(
        translate(NO_AIR, "laser-smoothie", 1000, None).unwrap(),
        want
    );
}

#[test]
fn s4_c3_fluidnc_equals_grbl_byte_for_byte_on_every_program() {
    for job in [AIR, NO_AIR, MARKER, RASTER_M4, RASTER_M3, HOME] {
        assert_eq!(
            translate(job, "laser-fluidnc", 255, None),
            translate(job, "laser-grbl", 255, None),
            "{job}"
        );
    }
}

// ---------------------------------------------------------------- S4-C3 raster

#[test]
fn s4_c3_the_dynamic_raster_per_dialect() {
    let grbl = "G21\nG90\nG17\nM5\nM4 S0\nG0 X0.000 Y0.000\nG1 X2.000 Y0.000 F6000 S128\nG1 X3.000 Y0.000 S0\nG1 X5.000 Y0.000 S255\nM5\n";
    assert_eq!(translate(RASTER_M4, "laser-grbl", 255, None).unwrap(), grbl);
    assert_eq!(
        translate(RASTER_M4, "laser-fluidnc", 255, None).unwrap(),
        grbl
    );
    // Smoothie: S is a fraction of 1 with three decimals, no M4, no start or end word
    assert_eq!(
        translate(RASTER_M4, "laser-smoothie", 255, None).unwrap(),
        "G21\nG90\nG17\nG0 X0.000 Y0.000\nG1 X1.000 Y0.000 F6000 S0.500\nG1 X2.000 Y0.000 S0.502\nG1 X3.000 Y0.000 S0.001\nG1 X5.000 Y0.000 S1.000\n"
    );
    // Marlin: integer 0 to 255, inline words
    assert_eq!(
        translate(RASTER_M4, "laser-marlin", 1000, None).unwrap(),
        "G90\nM5\nM4 I S0\nG0 X0.000 Y0.000\nG1 X2.000 Y0.000 F6000 S128\nG1 X3.000 Y0.000 S0\nG1 X5.000 Y0.000 S255\nM5 I\n"
    );
}

#[test]
fn s4_c3_c6_the_constant_raster_per_dialect() {
    assert_eq!(
        translate(RASTER_M3, "laser-fluidnc", 255, None).unwrap(),
        "G21\nG90\nG17\nM5\nM3 S0\nM5\nG0 X0.000 Y0.000\nM3 S128\nG1 X2.000 Y0.000 F6000\nM5\nG0 X3.000 Y0.000\nM3 S255\nG1 X5.000 Y0.000\nM5\n"
    );
    assert_eq!(
        translate(RASTER_M3, "laser-marlin", 255, None).unwrap(),
        "G90\nM5\nM3 I S0\nG0 X0.000 Y0.000\nG1 X2.000 Y0.000 F6000 S128\nG0 X3.000 Y0.000\nG1 X5.000 Y0.000 S255\nM5 I\n"
    );
    // no constant mode: refused by name with the line of the mode word, nothing substituted
    assert_eq!(
        translate(RASTER_M3, "laser-smoothie", 255, None).unwrap_err(),
        "Line 4: Smoothieware has no constant power mode"
    );
}

// ---------------------------------------------------------------- S4-C4 home, header, footer

#[test]
fn s4_c4_home_is_the_tables_word_or_a_refusal() {
    let first_code = |t: &str| {
        t.lines()
            .find(|l| !l.starts_with(';'))
            .map(str::to_owned)
            .unwrap()
    };
    assert_eq!(
        first_code(&translate(HOME, "laser-grbl", 255, None).unwrap()),
        "$H"
    );
    assert_eq!(
        first_code(&translate(HOME, "laser-fluidnc", 255, None).unwrap()),
        "$H"
    );
    assert_eq!(
        translate(HOME, "laser-marlin", 255, None).unwrap(),
        "; laser_home: home first\nG28\nG90\nM5\nM4 I S0\nG0 X5.000 Y5.000\nG1 X20.000 Y5.000 F6000 S128\nM5 I\nG0 X0.000 Y0.000\n"
    );
    assert_eq!(
        translate(HOME, "laser-smoothie", 255, None).unwrap_err(),
        "Line 3: Smoothieware cannot home from a job yet"
    );
}

#[test]
fn s4_c4_header_and_footer_lines_are_written_as_typed_with_the_dialects_s_max() {
    let cfg = |d: &str| {
        config(&format!(
            r#"{{"format":1,"laser":{{"dialect":"{d}","header":["; start max {{s_max}}"],"footer":["; end max {{s_max}}"]}}}}"#
        ))
    };
    let t = |d: &str, s_max| translate(NO_AIR, d, s_max, Some(&cfg(d))).unwrap();
    assert_eq!(
        t("laser-smoothie", 1000),
        "G21\nG90\nG17\n; start max 1\nG0 X0.000 Y0.000\nG1 X5.000 Y0.000 F6000 S0.500\nG0 X0.000 Y0.000\n; end max 1\n"
    );
    assert_eq!(
        t("laser-fluidnc", 1000),
        "G21\nG90\nG17\n; start max 1000\nM5\nM4 S0\nG0 X0.000 Y0.000\nG1 X5.000 Y0.000 F6000 S500\nM5\nG0 X0.000 Y0.000\n; end max 1000\n"
    );
    assert_eq!(
        t("laser-marlin", 1000),
        "G90\n; start max 255\nM5\nM4 I S0\nG0 X0.000 Y0.000\nG1 X5.000 Y0.000 F6000 S128\nM5 I\nG0 X0.000 Y0.000\n; end max 255\n"
    );
}

// ---------------------------------------------------------------- S4-C5 refusals by name

const MAP: &str = r#"[
  {"output":1,"kind":"digital","target":{"pin":{"number":3}}},
  {"output":2,"kind":"digital","target":{"hook":{"id":"relay"}}},
  {"output":3,"kind":"analog","target":{"hook":{"id":"air-pump","safe":0}}},
  {"output":4,"kind":"analog","target":{"pin":{"number":1}}}
]"#;

fn cfg_outputs(dialect: &str) -> MachineConfig {
    config(&format!(
        r#"{{"format":2,"laser":{{"dialect":"{dialect}"}},"outputs":{MAP}}}"#
    ))
}

#[test]
fn s4_c5_an_output_block_is_refused_by_name_on_smoothie_and_marlin_and_unchanged_on_grblhal() {
    let job = "(curvyo canonical 1 laser)\nG21\nG90\nM4 S0\nM64 P1\nG0 X0 Y0\nG1 X5 Y0 S500 F6000\nM63 P1\nM5\nM2\n";
    // M64 P1 is line 5
    for (key, want) in [
        (
            "laser-smoothie",
            "Line 5: Smoothieware takes no outputs yet",
        ),
        ("laser-marlin", "Line 5: Marlin takes no outputs yet"),
        (
            "laser-fluidnc",
            "Line 5: output 1 is a pin and laser-fluidnc writes no M64",
        ),
    ] {
        assert_eq!(
            translate(job, key, 255, Some(&cfg_outputs(key))).unwrap_err(),
            want,
            "{key}"
        );
    }
    // grblHAL writes a pin word: the same job is a translation, not a refusal
    let hal = translate(
        job,
        "laser-grblhal",
        255,
        Some(&cfg_outputs("laser-grblhal")),
    )
    .unwrap();
    assert!(
        hal.contains("M64 P3\n") && hal.contains("M63 P3\n"),
        "{hal}"
    );
}

#[test]
fn s4_c5_a_hook_output_is_written_on_fluidnc_and_refused_on_smoothie_and_marlin() {
    // M65 P2 is output 2, the digital hook `relay`: a marker on the GRBL link
    let job = "(curvyo canonical 1 laser)\nG21\nG90\nM4 S0\nG0 X0 Y0\nG1 X5 Y0 S500 F6000\nM65 P2\nG0 X0 Y5\nG1 X5 Y5 S500 F6000\nM5\nM2\n";
    let fluid = translate(
        job,
        "laser-fluidnc",
        255,
        Some(&cfg_outputs("laser-fluidnc")),
    )
    .unwrap();
    // FluidNC rides the GRBL link which takes markers: the same as laser-grbl (ADR zy8h item 6)
    assert_eq!(
        fluid,
        translate(job, "laser-grbl", 255, Some(&cfg_outputs("laser-grbl"))).unwrap()
    );
    assert!(fluid.contains("(curvyo addon relay 0)\n"), "{fluid}");
    assert_eq!(
        translate(
            job,
            "laser-smoothie",
            255,
            Some(&cfg_outputs("laser-smoothie"))
        )
        .unwrap_err(),
        "Line 7: Smoothieware takes no outputs yet"
    );
    assert_eq!(
        translate(job, "laser-marlin", 255, Some(&cfg_outputs("laser-marlin"))).unwrap_err(),
        "Line 7: Marlin takes no outputs yet"
    );
}

#[test]
fn s4_c5_an_analog_air_pump_is_refused_by_name_on_the_three_new_rows() {
    // the air pump through analog output E3 (M67 E3 Q on grblHAL, ADR zy8h decision 2)
    let c = |d: &str| {
        config(&format!(
            r#"{{"format":2,"laser":{{"dialect":"{d}","air":{{"analog":{{"output":3,"default_flow_pct":50}}}}}},"outputs":{MAP}}}"#
        ))
    };
    let pump = "(curvyo canonical 1 laser)\nG21\nG90\nM4 S0\n(curvyo addon air 50)\nM8\nG0 X0 Y0\nG1 X5 Y0 S500 F6000\nM9\nM5\nM2\n";
    for key in ["laser-fluidnc", "laser-smoothie", "laser-marlin"] {
        let e = translate(pump, key, 255, Some(&c(key))).unwrap_err();
        assert!(e.starts_with("Line "), "{key}: {e}");
        assert!(
            !e.is_empty()
                && (e.contains("FluidNC") || e.contains("Smoothieware") || e.contains("Marlin")),
            "{key}: the dialect is named: {e}"
        );
    }
    assert_eq!(
        translate(pump, "laser-fluidnc", 255, Some(&c("laser-fluidnc"))).unwrap_err(),
        "Line 5: FluidNC has no analog air output yet"
    );
    // laser-grblhal keeps writing it
    let hal = translate(pump, "laser-grblhal", 255, Some(&c("laser-grblhal"))).unwrap();
    assert!(hal.contains("M67 E"), "{hal}");
}

#[test]
fn s4_c5_nothing_is_written_when_refused_and_a_job_without_the_block_is_unaffected() {
    // a job without any output or air translates on all five keys
    for key in [
        "laser-grbl",
        "laser-grblhal",
        "laser-smoothie",
        "laser-fluidnc",
        "laser-marlin",
    ] {
        let t = translate(NO_AIR, key, 255, Some(&cfg_outputs(key))).unwrap();
        assert!(t.contains("G1 X5.000 Y0.000 F6000 S"), "{key}: {t}");
    }
}

// ---------------------------------------------------------------- S4-C7 keys and modes

#[test]
fn s4_c7_unknown_keys_and_wrong_modes_keep_their_answers() {
    let parsed = parse(NO_AIR).unwrap();
    let reason = |key: &str| {
        write_dialect(&parsed, key, &Facts::default(), &Setup::default())
            .unwrap_err()
            .reason
    };
    assert!(matches!(reason("laser-xyz"), Reason::UnknownDialect(_)));
    assert!(matches!(reason("mill-smoothie"), Reason::DialectMode(..)));
    let cnc =
        parse("(curvyo canonical 1 spindle)\nG21\nG90\nM3 S1000\nG0 X0 Y0\nM5\nM2\n").unwrap();
    for key in ["laser-smoothie", "laser-fluidnc", "laser-marlin"] {
        let r = write_dialect(&cnc, key, &Facts::default(), &Setup::default())
            .unwrap_err()
            .reason;
        assert!(matches!(r, Reason::DialectMode(..)), "{key}");
    }
}

#[test]
fn s4_c7_the_five_keys_have_one_place_in_order() {
    let keys: Vec<_> = Dialect::ALL.iter().map(|d| d.key()).collect();
    assert_eq!(
        keys,
        [
            "laser-grbl",
            "laser-grblhal",
            "laser-smoothie",
            "laser-fluidnc",
            "laser-marlin"
        ]
    );
    for d in Dialect::ALL {
        assert_eq!(Dialect::parse(d.key()), Some(d));
    }
    assert_eq!(Dialect::parse("laser-xyz"), None);
}

// ---------------------------------------------------------------- S4-C1 guard (independent)

/// No laser dialect word outside `src/laser/dialects/`: string literals in the writer and the
/// translator that spell a controller word. Independent of the implementer's guard test.
#[test]
fn s4_c1_no_dialect_word_literal_outside_the_tables_in_the_laser_writer() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/laser");
    let mut found = Vec::new();
    let mut stack = vec![root.clone()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                if p.file_name().unwrap() != "dialects" {
                    stack.push(p);
                }
                continue;
            }
            // addon.rs (the air pump's M67 drive) and to_laser.rs (refusal sentences) are not the
            // writer; the spec's S4-C1 guards the writer
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            if p.extension().is_none_or(|x| x != "rs")
                || name == "addon.rs"
                || name == "to_laser.rs"
            {
                continue;
            }
            let text = std::fs::read_to_string(&p).unwrap();
            for (n, line) in text.lines().enumerate() {
                let t = line.trim_start();
                if t.starts_with("//") {
                    continue;
                }
                let code = t.split("//").next().unwrap_or("");
                for lit in code.split('"').skip(1).step_by(2) {
                    let bad = [
                        "M3", "M4", "M5", "M8", "M9", "M67", "$H", "G28", "G21", "G17",
                    ]
                    .iter()
                    .any(|w| {
                        lit.split(|c: char| !c.is_alphanumeric() && c != '$')
                            .any(|tok| tok == *w)
                    });
                    if bad {
                        found.push(format!("{}:{}: {lit}", p.display(), n + 1));
                    }
                }
            }
        }
    }
    // test modules inside src files may spell words; list and judge below
    let non_test: Vec<_> = found
        .iter()
        .filter(|f| !f.contains("tests") && !f.contains("test_"))
        .collect();
    assert!(
        non_test.is_empty(),
        "dialect words outside the table: {non_test:#?}"
    );
}

// ---------------------------------------------------------------- S4-C14 guide section

#[test]
fn s4_c14_the_guide_has_its_section_and_names_goldens_that_exist() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let guide = std::fs::read_to_string(root.join("../docs/guides/connector-without-a-machine.md"))
        .unwrap();
    assert!(guide.contains("## Laser dialects without hardware (bkdk slice 4)"));
    for g in ["smoothie", "fluidnc", "marlin"] {
        assert!(guide.contains(&format!("laser_{g}_dynamic.gcode")), "{g}");
        assert!(
            root.join(format!("tests/fixtures/laser_{g}_dynamic.gcode"))
                .exists(),
            "{g}"
        );
    }
    assert!(guide.contains("not from firmware") && guide.contains("is not FluidNC"));
}

/// S4-C5 (fix round 2, tester round 3): the same air-pump marker is refused on Smoothieware and
/// Marlin whether or not a pump drive is configured, with the line, a word and the dialect named,
/// and `laser-grblhal` still writes the pump.
#[test]
fn s4_c5_the_pump_marker_is_refused_by_name_with_and_without_a_drive_configured() {
    let pump = "(curvyo canonical 1 laser)\nG21\nG90\nM4 S0\n(curvyo addon air 50)\nM8\nG0 X0 Y0\nG1 X5 Y0 S500 F6000\nM9\nM5\nM2\n";
    for (key, name) in [
        ("laser-smoothie", "Smoothieware"),
        ("laser-marlin", "Marlin"),
        ("laser-fluidnc", "FluidNC"),
    ] {
        let with_drive = config(&format!(
            r#"{{"format":2,"laser":{{"dialect":"{key}","air":{{"analog":{{"output":3,"default_flow_pct":50}}}}}}}}"#
        ));
        for cfg in [Some(&with_drive), None] {
            let e = translate(pump, key, 255, cfg).unwrap_err();
            assert!(e.starts_with("Line 5: "), "{key}: {e}");
            // with no drive, FluidNC (it has hooks) keeps the generic words; the other two name themselves
            if cfg.is_some() || key != "laser-fluidnc" {
                assert!(e.contains(name), "{key} names its dialect: {e}");
            }
        }
    }
    let hal = config(
        r#"{"format":2,"laser":{"dialect":"laser-grblhal","air":{"analog":{"output":3,"default_flow_pct":50}}}}"#,
    );
    let text = translate(pump, "laser-grblhal", 255, Some(&hal)).unwrap();
    assert!(text.contains("M67 E3"), "{text}");
}

/// S4-C5 (closing round): with no pump configured the marker is refused in the same whole words as the
/// output block for Smoothieware and Marlin (they name themselves); `FluidNC` has hooks, so its words stay the generic ones.
#[test]
fn s4_c5_the_pump_marker_without_a_pump_is_refused_in_whole_words() {
    let pump = "(curvyo canonical 1 laser)\nG21\nG90\nM4 S0\n(curvyo addon air 50)\nM8\nG0 X0 Y0\nG1 X5 Y0 S500 F6000\nM9\nM5\nM2\n";
    for (key, want) in [
        (
            "laser-smoothie",
            "Line 5: Smoothieware has no air assist word yet",
        ),
        ("laser-marlin", "Line 5: Marlin takes no outputs yet"),
        (
            "laser-fluidnc",
            "Line 5: add-on air is not mapped on this machine",
        ),
    ] {
        assert_eq!(translate(pump, key, 255, None).unwrap_err(), want, "{key}");
    }
}

/// S4-C6 (closing round): `laser::write` itself refuses what the row lacks, in plain words, and writes
/// nothing; a job the row can say is written.
#[test]
fn s4_c6_write_refuses_in_whole_words_through_the_public_writer() {
    use machine_formats_core::laser::{LaserBlock, LaserMove, LaserProgram, MoveKind, Um, write};
    let program = |constant: bool, homes: bool| LaserProgram {
        title: "T".to_owned(),
        machine_name: "M".to_owned(),
        homes,
        relative: false,
        constant_power: constant,
        max_power: 1000,
        header_lines: Vec::new(),
        footer_lines: Vec::new(),
        home: Um::new(0, 0),
        blocks: vec![LaserBlock {
            name: "Cut".to_owned(),
            air: false,
            flow: None,
            switches: Vec::new(),
        }],
        moves: vec![LaserMove {
            to: Um::new(5000, 0),
            kind: MoveKind::Burn {
                feed: MmPerMin(600),
                power: PerMille(500),
            },
            block: 0,
        }],
        marks: None,
        sweeps: Vec::new(),
        notes: None,
        end_switches: Vec::new(),
        origins: Vec::new(),
    };
    let words = |c, h, d| write(&program(c, h), d, None).err().map(|e| e.to_string());
    assert_eq!(
        words(true, true, Dialect::Marlin),
        None,
        "Marlin has constant power and a home word"
    );
    assert_eq!(
        words(true, true, Dialect::Smoothie).as_deref(),
        Some("Smoothieware cannot write this job: constant power, homing first")
    );
    assert_eq!(
        words(false, true, Dialect::Smoothie).as_deref(),
        Some("Smoothieware cannot write this job: homing first")
    );
    assert!(words(false, false, Dialect::Smoothie).is_none());
}
