//! `specs/bkdk-canonical-machine-interface` S2-C3, S2-C4, S2-C8 (bytes): the output changes the
//! writers write, one golden per word and dialect (`CURVYO_BLESS=1` rewrites them). The air's
//! goldens in `curvyo-laser-core` stay as they are.
#![allow(clippy::unwrap_used, missing_docs)]

use std::path::PathBuf;

use machine_formats_core::gcode::{
    ChangeNumbers, Dialect, Extra, Header, HookId, JobTool, Mm, OutputWord, PinNo, Program,
    SpindleSection, Switch, ToolRun, write,
};
use machine_formats_core::laser::{
    AirDrive, BlockChange, Dialect as LaserDialect, LaserBlock, LaserMove, LaserProgram, MoveKind,
    Um, write as write_laser,
};
use machine_formats_core::units::{MmPerMin, PerMille, Rpm};

fn golden(name: &str, text: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/switch")
        .join(name);
    if std::env::var_os("CURVYO_BLESS").is_some() {
        std::fs::write(&path, text).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(want == text, "{name} differs from its golden:\n{text}");
}

fn pin(word: OutputWord, n: u32, level: Option<u8>) -> Switch {
    Switch::Pin {
        word,
        pin: PinNo::new(n).unwrap(),
        level,
    }
}

fn hook(id: &str, value: u8) -> Switch {
    Switch::Hook {
        id: HookId::new(id).unwrap(),
        value,
    }
}

/// Every word on pin 3 (analog on pin 1), then a hook.
fn switches() -> Vec<Switch> {
    vec![
        pin(OutputWord::On, 3, None),
        pin(OutputWord::Off, 3, None),
        pin(OutputWord::OnNow, 3, None),
        pin(OutputWord::OffNow, 3, None),
        pin(OutputWord::Analog, 1, Some(50)),
        pin(OutputWord::AnalogNow, 1, Some(0)),
        hook("relay", 100),
    ]
}

fn spindle_text(dialect: Dialect, switches: &[Switch]) -> String {
    let tool = JobTool {
        name: "Flat".to_owned(),
        description: "Flat 3 mm".to_owned(),
        rpm: Rpm::new(10_000).unwrap(),
    };
    let program = Program {
        runs: vec![ToolRun {
            number: 1,
            first_move: 0,
            tool: tool.clone(),
        }],
        extras: switches
            .iter()
            .map(|s| (0, Extra::Switch(s.clone())))
            .collect(),
        ..Program::default()
    };
    let section = SpindleSection::new(Dialect::Grbl);
    let header = Header {
        title: "Switches",
        tool: &tool,
        safe: Mm(5.0),
        change: ChangeNumbers {
            change_height: Mm(section.change_height_mm.get()),
            spin_up: section.spin_up_s,
            probe: false,
            plate: section.probe.plate_mm,
            probe_feed: section.probe.feed_mm_min,
            probe_distance: Mm(section.probe.distance_mm.get()),
        },
        header_lines: &[],
        footer_lines: &[],
    };
    write(&program, &header, dialect, tool.rpm, None).text
}

#[test]
fn c3_c4_the_spindle_writer_writes_each_word_the_same_on_every_dialect() {
    let want: Vec<String> = switches().iter().flat_map(Switch::lines).collect();
    assert_eq!(
        want,
        [
            "M62 P3",
            "M63 P3",
            "M64 P3",
            "M65 P3",
            "M67 E1 Q50",
            "M68 E1 Q0",
            "G4 P0",
            "(curvyo addon relay 100)"
        ]
    );
    for dialect in Dialect::ALL {
        let text = spindle_text(dialect, &switches());
        let lines: Vec<&str> = text.lines().collect();
        assert!(
            lines.windows(want.len()).any(|w| w == want.as_slice()),
            "{}: the output lines are not written in order:\n{text}",
            dialect.key()
        );
    }
}

#[test]
fn c4_only_grblhal_has_the_pin_words() {
    let with: Vec<&str> = Dialect::ALL
        .iter()
        .filter(|d| d.pin_outputs())
        .map(|d| d.key())
        .collect();
    assert_eq!(with, ["mill-grblhal"]);
    let laser: Vec<&str> = LaserDialect::ALL
        .iter()
        .filter(|d| d.pin_outputs())
        .map(|d| d.key())
        .collect();
    assert_eq!(laser, ["laser-grblhal"]);
}

#[test]
fn c3_c4_the_spindle_goldens() {
    for dialect in [Dialect::Grbl, Dialect::GrblHal] {
        golden(
            &format!("spindle.{}.gcode", dialect.key()),
            &spindle_text(dialect, &switches()),
        );
    }
}

fn block(switches: Vec<Switch>, flow: Option<u8>) -> LaserBlock {
    LaserBlock {
        name: "Cut".to_owned(),
        air: false,
        flow,
        switches: switches.into_iter().map(BlockChange::Output).collect(),
    }
}

fn laser_program(constant_power: bool, blocks: Vec<LaserBlock>, end: Vec<Switch>) -> LaserProgram {
    let moves = (0..blocks.len())
        .zip(1..)
        .map(|(b, x)| LaserMove {
            to: Um::new(1000 * x, 0),
            kind: MoveKind::Burn {
                feed: MmPerMin(600),
                power: PerMille(500),
            },
            block: b,
        })
        .collect();
    LaserProgram {
        title: "Switches".to_owned(),
        machine_name: "Laser".to_owned(),
        homes: false,
        relative: false,
        constant_power,
        max_power: 1000,
        header_lines: Vec::new(),
        footer_lines: Vec::new(),
        home: Um::default(),
        blocks,
        moves,
        marks: None,
        sweeps: Vec::new(),
        notes: None,
        end_switches: end.into_iter().map(BlockChange::Output).collect(),
        origins: Vec::new(),
    }
}

fn laser_text(program: &LaserProgram, dialect: LaserDialect, air: Option<&AirDrive>) -> String {
    String::from_utf8(write_laser(program, dialect, air).unwrap().bytes).unwrap()
}

#[test]
fn c3_c4_the_laser_block_switches_come_before_the_first_move_with_the_laser_off() {
    let program = laser_program(
        true,
        vec![
            block(
                vec![pin(OutputWord::OnNow, 3, None), hook("relay", 100)],
                None,
            ),
            block(vec![hook("relay", 0)], None),
        ],
        vec![pin(OutputWord::OffNow, 3, None)],
    );
    // outputs belong to the GRBL family's rows; Smoothieware and Marlin refuse them (S4-C5, L3)
    for dialect in [LaserDialect::Grbl, LaserDialect::GrblHal] {
        golden(
            &format!("laser_m3.{}.gcode", dialect.key()),
            &laser_text(&program, dialect, None),
        );
    }
    let dynamic = laser_program(
        false,
        vec![block(vec![pin(OutputWord::Analog, 1, Some(50))], None)],
        Vec::new(),
    );
    golden(
        "laser_m4.laser-grblhal.gcode",
        &laser_text(&dynamic, LaserDialect::GrblHal, None),
    );
}

#[test]
fn c8_the_air_lines_and_the_switches_share_a_boundary_air_first() {
    let air = AirDrive::Analog { output: 2 };
    let program = laser_program(
        true,
        vec![block(vec![hook("relay", 100)], Some(40))],
        vec![hook("relay", 0)],
    );
    golden(
        "laser_air_and_switch.laser-grblhal.gcode",
        &laser_text(&program, LaserDialect::GrblHal, Some(&air)),
    );
}

#[test]
fn c8_a_program_without_switches_writes_the_bytes_it_wrote_before() {
    let air = AirDrive::Analog { output: 2 };
    let plain = laser_program(true, vec![block(Vec::new(), Some(40))], Vec::new());
    let text = laser_text(&plain, LaserDialect::GrblHal, Some(&air));
    assert!(text.contains("M67 E2 Q40\n"), "{text}");
    assert!(!text.contains("G4 P0"), "{text}");
}
