//! `specs/bkdk-canonical-machine-interface` S4-C2, S4-C3, S4-C4 (bytes) and S4-C7 for the five laser rows (ADR zy8h): one typed
//! program written in every dialect against stored goldens (`CURVYO_BLESS=1` rewrites them), the FluidNC-equals-GRBL comparison
//! and the three facts of the Smoothie and Marlin rows. Every word of the three new rows is unverified against real firmware.
#![allow(clippy::unwrap_used, missing_docs)]

use std::path::PathBuf;

use machine_formats_core::gcode::canonical::{Facts, Reason, Setup, parse, write_dialect};
use machine_formats_core::laser::{
    AirDrive, BlockChange, Dialect, LaserBlock, LaserMove, LaserProgram, MoveKind, SweepRun, Um,
    write,
};
use machine_formats_core::units::{MmPerMin, PerMille};

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn golden(name: &str, text: &str) {
    let path = dir().join(name);
    if std::env::var_os("CURVYO_BLESS").is_some() {
        std::fs::write(&path, text).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(want == text, "{name} differs from its golden:\n{text}");
}

fn um(x: i64, y: i64) -> Um {
    Um::new(x * 1000, y * 1000)
}

/// Two operations: a cut (with air when `air`) and a raster of three stretches (500, dark, 502 per mille), the job homing first,
/// a header and a footer line typed by the owner.
fn program(air: bool, constant: bool, max_power: u16) -> LaserProgram {
    let block = |name: &str, air: bool| LaserBlock {
        name: name.to_owned(),
        air,
        flow: None,
        switches: Vec::<BlockChange>::new(),
    };
    let mv = |to: Um, kind: MoveKind, block: usize| LaserMove { to, kind, block };
    LaserProgram {
        title: "Two operations".to_owned(),
        machine_name: "Test laser".to_owned(),
        homes: true,
        relative: false,
        constant_power: constant,
        max_power,
        header_lines: vec!["; start, max {s_max}".to_owned()],
        footer_lines: vec!["; done, max {s_max}".to_owned()],
        home: um(0, 0),
        blocks: vec![block("Cut", air), block("Raster", false)],
        moves: vec![
            mv(um(10, 5), MoveKind::Travel, 0),
            mv(
                um(30, 5),
                MoveKind::Burn {
                    feed: MmPerMin(1200),
                    power: PerMille(800),
                },
                0,
            ),
            mv(
                um(30, 25),
                MoveKind::Burn {
                    feed: MmPerMin(1200),
                    power: PerMille(800),
                },
                0,
            ),
            mv(um(10, 30), MoveKind::Travel, 1),
            mv(
                um(25, 30),
                MoveKind::Sweep {
                    sweep: 0,
                    feed: MmPerMin(6000),
                },
                1,
            ),
            mv(um(0, 0), MoveKind::Travel, 2),
        ],
        marks: None,
        sweeps: vec![vec![
            SweepRun {
                to: um(15, 30),
                power: PerMille(500),
            },
            SweepRun {
                to: um(20, 30),
                power: PerMille(0),
            },
            SweepRun {
                to: um(25, 30),
                power: PerMille(502),
            },
        ]],
        notes: None,
        end_switches: Vec::new(),
        origins: Vec::new(),
    }
}

fn text(dialect: Dialect, air: bool, constant: bool, max_power: u16) -> String {
    let drive: Option<&AirDrive> = None;
    let mut program = program(air, constant, max_power);
    // Smoothieware has no home word: `write` refuses a homing job there, the translation does before it
    program.homes = dialect != Dialect::Smoothie;
    String::from_utf8(write(&program, dialect, drive).unwrap().bytes).unwrap()
}

fn lines(text: &str) -> Vec<&str> {
    text.lines().collect()
}

#[test]
fn s4_c2_each_dialect_has_a_golden_of_its_own() {
    for (dialect, air, name) in [
        (Dialect::Grbl, true, "grbl"),
        (Dialect::GrblHal, true, "grblhal"),
        (Dialect::FluidNc, true, "fluidnc"),
        // a dialect without air words gets the program without air; with air it is a refusal (L3), never these bytes
        (Dialect::Smoothie, false, "smoothie"),
        (Dialect::Marlin, true, "marlin"),
    ] {
        golden(
            &format!("laser_{name}_dynamic.gcode"),
            &text(dialect, air, false, 1000),
        );
        if dialect != Dialect::Smoothie {
            golden(
                &format!("laser_{name}_constant.gcode"),
                &text(dialect, air, true, 1000),
            );
        }
    }
}

#[test]
fn s4_c6_write_refuses_what_the_row_cannot_say_instead_of_dropping_it() {
    use machine_formats_core::laser::Lack;
    let refused = |dialect: Dialect, air: bool, constant: bool, homes: bool| {
        let mut p = program(air, constant, 1000);
        p.homes = homes;
        write(&p, dialect, None).err().map(|e| (e.dialect, e.lacks))
    };
    // constant power is never turned dynamic; a home or air word is never dropped
    assert_eq!(
        refused(Dialect::Smoothie, true, true, true),
        Some((
            "Smoothieware",
            vec![Lack::AirAssist, Lack::ConstantPower, Lack::Home]
        ))
    );
    assert_eq!(
        refused(Dialect::Smoothie, false, false, true),
        Some(("Smoothieware", vec![Lack::Home]))
    );
    assert_eq!(refused(Dialect::Grbl, true, true, true), None);
    assert_eq!(refused(Dialect::Marlin, true, true, true), None);
}

#[test]
fn s4_c3_fluidnc_equals_grbl_byte_for_byte() {
    for constant in [false, true] {
        let (grbl, fluid) = (
            text(Dialect::Grbl, true, constant, 1000),
            text(Dialect::FluidNc, true, constant, 1000),
        );
        let differing: Vec<String> = lines(&grbl)
            .iter()
            .zip(lines(&fluid))
            .enumerate()
            .filter(|(_, (a, b))| **a != *b)
            .map(|(n, (a, b))| format!("line {}: laser-grbl `{a}`, laser-fluidnc `{b}`", n + 1))
            .collect();
        assert!(
            differing.is_empty() && grbl == fluid,
            "laser-fluidnc differs from laser-grbl:\n{}",
            differing.join("\n")
        );
    }
}

#[test]
fn s4_c3_smoothie_writes_s_as_a_fraction_and_no_m_words() {
    let smoothie = text(Dialect::Smoothie, false, false, 1000);
    assert!(smoothie.contains(" S0.800"), "{smoothie}");
    assert!(smoothie.contains(" S0.500") && smoothie.contains(" S0.502"));
    assert!(smoothie.contains(" S0.000"), "a dark stretch is G1 S0.000");
    assert!(!smoothie.lines().any(|l| l.starts_with('M')), "{smoothie}");
    assert!(smoothie.contains("; start, max 1\n"), "{{s_max}} is 1");
    // G0 stays dark and carries no S
    assert!(
        smoothie
            .lines()
            .filter(|l| l.starts_with("G0 "))
            .all(|l| !l.contains('S'))
    );
    // the controller's S is unknown at the start, so the first burn states its own
    assert!(smoothie.contains("G1 X30.000 Y5.000 F1200 S0.800\n"));
}

#[test]
fn s4_c3_marlin_is_inline_with_integer_s_up_to_255() {
    let dynamic = text(Dialect::Marlin, true, false, 1000);
    let want_start = "G28\nG90\n; start, max 255\nM5\nM4 I S0\n";
    assert!(dynamic.contains(want_start), "{dynamic}");
    assert!(!dynamic.contains("G21") && !dynamic.contains("G17"));
    // 80 % of 255 = 204; 50 % = 127.5 rounds to 128; 50.2 % = 128.0 -> 128 (one stretch)
    assert!(dynamic.contains(" S204"), "{dynamic}");
    assert!(dynamic.contains(" S128"));
    assert!(dynamic.lines().all(|l| !l.starts_with("M3 S")));
    assert!(dynamic.contains("M9\n"), "air off is written");
    assert!(dynamic.contains("M5 I\n"), "the end word is M5 I");
    let constant = text(Dialect::Marlin, true, true, 1000);
    assert!(constant.contains("M5\nM3 I S0\n"), "{constant}");
    // no M5 and no M3 around a travel: G0 is unpowered
    assert!(
        constant.lines().filter(|l| l.starts_with('M')).count() < 8,
        "{constant}"
    );
    assert!(!constant.contains("M3 S") && !constant.contains("M5\nG0"));
    // the S maximum of the caller is ignored
    assert_eq!(
        text(Dialect::Marlin, true, false, 1000),
        text(Dialect::Marlin, true, false, 255)
    );
}

#[test]
fn s4_c4_the_first_line_after_the_comments_is_the_home_word_of_the_row() {
    let first = |dialect: Dialect, air: bool| {
        let t = text(dialect, air, false, 1000);
        t.lines().find(|l| !l.starts_with(';')).unwrap().to_owned()
    };
    assert_eq!(first(Dialect::Grbl, true), "$H");
    assert_eq!(first(Dialect::GrblHal, true), "$H");
    assert_eq!(first(Dialect::FluidNc, true), "$H");
    assert_eq!(first(Dialect::Marlin, true), "G28");
    // Smoothieware writes no home word (the job is refused by the translation, L3)
    assert_eq!(first(Dialect::Smoothie, false), "G21");
}

#[test]
fn s4_c4_the_header_and_footer_lines_are_written_as_typed_with_the_rows_scale() {
    for (dialect, air, max) in [
        (Dialect::Grbl, true, "1000"),
        (Dialect::FluidNc, true, "1000"),
        (Dialect::Smoothie, false, "1"),
        (Dialect::Marlin, true, "255"),
    ] {
        let t = text(dialect, air, false, 1000);
        assert!(t.contains(&format!("; start, max {max}\n")), "{t}");
        assert!(t.contains(&format!("; done, max {max}\n")));
    }
}

#[test]
fn s4_c7_keys_have_one_place_and_unknown_or_wrong_mode_keys_are_refused() {
    let keys: Vec<&str> = Dialect::ALL.iter().map(|d| d.key()).collect();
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
    for dialect in Dialect::ALL {
        assert_eq!(Dialect::parse(dialect.key()), Some(dialect));
    }
    let job = std::fs::read_to_string(dir().join("canonical/air_no_pump.ngc")).unwrap();
    let parsed = parse(&job).unwrap();
    let refuse = |key: &str| {
        write_dialect(&parsed, key, &Facts::default(), &Setup::default())
            .unwrap_err()
            .reason
    };
    assert!(matches!(refuse("laser-xyz"), Reason::UnknownDialect(_)));
    assert!(matches!(refuse("mill-smoothie"), Reason::DialectMode(..)));
}
