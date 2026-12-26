//! `specs/bkdk-canonical-machine-interface` S1b-C32 to S1b-C36 (Frage r4q1, ADR bw87 note of
//! 2026-12-26): the extensions E6 to E8 of canonical 2 as typed program, text and translation.
//! The goldens are in `tests/fixtures/canonical/` (`CURVYO_BLESS=1` rewrites them); the refusals
//! of the table are in `tests/fixtures/refuse/`.
#![allow(clippy::unwrap_used, missing_docs)]

use std::path::PathBuf;

use machine_formats_core::gcode::canonical::{
    Facts, Instruction, JobMode, Length, Program, Reader, Refusal, Setup, ToolNo, Translation,
    parse, write, write_dialect,
};
use machine_formats_core::gcode::{Coord, MachineConfig};

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/canonical")
}

fn input(case: &str) -> String {
    std::fs::read_to_string(dir().join(format!("{case}.ngc"))).unwrap()
}

fn config(case: &str) -> MachineConfig {
    let text = std::fs::read_to_string(dir().join(format!("{case}.config.json"))).unwrap();
    serde_json::from_str(&text).unwrap()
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
    text: &str,
    key: &str,
    config: Option<&MachineConfig>,
    z_travel: Option<[f64; 2]>,
) -> Result<Translation, Refusal> {
    let setup = Setup {
        config,
        tools: &[],
        z_travel: z_travel.map(|[low, high]| [Coord::new(low).unwrap(), Coord::new(high).unwrap()]),
    };
    write_dialect(&parse(text).unwrap(), key, &Facts::default(), &setup)
}

fn refusal(text: &str, config: &MachineConfig, z_travel: Option<[f64; 2]>) -> String {
    translate(text, "mill-grbl", Some(config), z_travel)
        .unwrap_err()
        .text(Reader::Connector)
}

#[test]
fn s1b_c36_the_goldens_parse_and_write_back_the_same_bytes() {
    for case in ["change_raised", "stock_centre", "laser_home"] {
        let text = input(case);
        let parsed = parse(&text).unwrap();
        assert_eq!(write(&parsed.program).text, text, "{case}");
        assert_eq!(parsed.program.version(), 2, "{case}");
    }
}

#[test]
fn s1b_c36_the_writer_writes_the_lowest_version_that_holds_the_program() {
    let mut p = Program::new(JobMode::Spindle);
    p.body = vec![Instruction::End];
    assert!(write(&p).text.starts_with("(curvyo canonical 1 spindle)\n"));
    p.stock_centre = Some([Length(1_000), Length(2_500)]);
    let text = write(&p).text;
    assert!(text.starts_with("(curvyo canonical 2 spindle)\n(curvyo stock_centre 1 2.5)\nG21"));
    assert_eq!(parse(&text).unwrap().program, p);
    let mut q = Program::new(JobMode::Laser);
    q.home_first = true;
    q.body = vec![Instruction::End];
    let text = write(&q).text;
    assert!(text.starts_with("(curvyo canonical 2 laser)\n(curvyo home)\nG21"));
    assert_eq!(parse(&text).unwrap().program, q);
    // a raise needs version 2 too, and its change keeps its own line as the block
    let mut r = Program::new(JobMode::Spindle);
    r.body = vec![
        Instruction::ToolChange {
            tool: ToolNo(1),
            safe_z: None,
        },
        Instruction::ToolChange {
            tool: ToolNo(2),
            safe_z: Some(Length(-3_000)),
        },
        Instruction::End,
    ];
    let written = write(&r);
    assert!(written.text.starts_with("(curvyo canonical 2 spindle)\n"));
    assert_eq!(written.lines, [3, 5, 6], "the T line is the block");
    let parsed = parse(&written.text).unwrap();
    assert_eq!(parsed.program, r);
    assert_eq!(parsed.lines, written.lines);
    assert_eq!(parsed.safe_z_lines, [(1, 4)]);
}

#[test]
fn s1b_c36_the_header_comments_stay_the_header_before_e7_and_e8() {
    let parsed = parse(&input("stock_centre")).unwrap();
    assert_eq!(parsed.program.header.len(), 1);
    assert_eq!(
        parsed.program.stock_centre,
        Some([Length(50_000), Length(37_500)])
    );
    let parsed = parse(&input("laser_home")).unwrap();
    assert!(parsed.program.home_first);
    assert_eq!(parsed.program.header.len(), 1);
}

#[test]
fn s1b_c32_a_raised_change_is_written_at_its_safe_z_and_the_probe_still_reaches() {
    let text = input("change_raised");
    let cfg = config("change_raised");
    let raised = translate(&text, "mill-grbl", Some(&cfg), None).unwrap();
    golden("change_raised.mill-grbl.gcode", &raised.text);
    // the same job without the raise: the changer's own safe Z
    let plain = text.replace("(curvyo change_safe_z -3)\n", "");
    let plain = translate(&plain, "mill-grbl", Some(&cfg), None)
        .unwrap()
        .text;
    assert_ne!(raised.text, plain);
    assert!(raised.text.contains("G53 G0 Z-3\n"), "{}", raised.text);
    assert!(!plain.contains("G53 G0 Z-3\n"));
}

#[test]
fn s1b_c32_the_connector_refuses_a_raise_it_cannot_take_and_never_clamps() {
    let text = input("change_raised");
    let cfg = config("change_raised");
    // the changer's safe Z is -5
    let below = text.replace("change_safe_z -3", "change_safe_z -20");
    assert_eq!(
        refusal(&below, &cfg, None),
        "Line 11: change safe Z -20 is below the changer's safe Z (Z -5)"
    );
    let above = text.replace("change_safe_z -3", "change_safe_z 5");
    assert_eq!(
        refusal(&above, &cfg, Some([-60.0, 0.0])),
        "Line 11: change safe Z 5 is above the Z travel (Z -60 to 0)"
    );
    // where the travel is not known, the top is not checked
    assert!(translate(&above, "mill-grbl", Some(&cfg), None).is_ok());
    // a machine without a changer with written moves
    let no_changer: MachineConfig =
        serde_json::from_str(r#"{"format":1,"spindle":{"dialect":"mill-grbl"}}"#).unwrap();
    assert_eq!(
        refusal(&text, &no_changer, None),
        "Line 11: a raised change needs a changer with written moves"
    );
    let none = translate(&text, "mill-grbl", None, None)
        .unwrap_err()
        .text(Reader::Connector);
    assert_eq!(
        none,
        "Line 11: a raised change needs a changer with written moves"
    );
}

#[test]
fn s1b_c32_a_raise_equal_to_the_changers_safe_z_changes_nothing() {
    let text = input("change_raised");
    let cfg = config("change_raised");
    let same = text.replace("change_safe_z -3", "change_safe_z -5");
    let plain = text.replace("(curvyo change_safe_z -3)\n", "");
    assert_eq!(
        translate(&same, "mill-grbl", Some(&cfg), None)
            .unwrap()
            .text,
        translate(&plain, "mill-grbl", Some(&cfg), None)
            .unwrap()
            .text
    );
}

#[test]
fn s1b_c34_the_stock_centre_is_the_touch_point_of_a_plate_on_the_workpiece() {
    let text = input("stock_centre");
    let cfg = config("stock_centre");
    let t = translate(&text, "mill-grbl", Some(&cfg), None).unwrap();
    golden("stock_centre.mill-grbl.gcode", &t.text);
    assert!(t.text.contains("G0 X50 Y37.5\n"), "{}", t.text);
    // a stored touch point wins over the job's centre
    let mut with_point = cfg.clone();
    let json = serde_json::to_string(&with_point).unwrap().replace(
        r#""plate_on_stock":{"thickness_mm":10.0}"#,
        r#""plate_on_stock":{"at_mm":[7.0,8.0],"thickness_mm":10.0}"#,
    );
    with_point = serde_json::from_str(&json).unwrap();
    let t = translate(&text, "mill-grbl", Some(&with_point), None).unwrap();
    assert!(
        t.text.contains("G0 X7 Y8\n") && !t.text.contains("X50"),
        "{}",
        t.text
    );
    // a hand-written file that has neither
    let bare = text
        .replace("(curvyo stock_centre 50 37.5)\n", "")
        .replace("canonical 2", "canonical 1");
    assert_eq!(
        refusal(&bare, &cfg, None),
        "Line 11: a plate on the workpiece needs its touch point in the machine config or the job's stock centre"
    );
}

#[test]
fn s1b_c35_home_first_is_the_homing_command_where_the_dialect_writer_puts_it() {
    let text = input("laser_home");
    let t = translate(&text, "laser-grbl", None, None).unwrap();
    golden("laser_home.laser-grbl.gcode", &t.text);
    let lines: Vec<&str> = t.text.lines().collect();
    let home = lines.iter().position(|l| *l == "$H").unwrap();
    assert_eq!(
        lines[home + 1],
        "G21",
        "$H stands after the header, before G21"
    );
    let plain = translate(
        &text
            .replace("(curvyo home)\n", "")
            .replace("canonical 2", "canonical 1"),
        "laser-grbl",
        None,
        None,
    )
    .unwrap()
    .text;
    assert!(!plain.contains("$H"));
    assert_eq!(t.text.replace("$H\n", ""), plain);
}
