//! SPIKE (bkdk stage 2, item 5): a hand-written LinuxCNC-style file read as canonical text and
//! translated to `mill-grbl` and `mill-linuxcnc`, and the foreign words the subset refuses.

use machine_formats_core::cnc;
use machine_formats_core::program::{ChangeStrategy, JobTool, MachineConfig, Mm};
use machine_formats_core::text;

const FILE: &str = "\
(curvyo canonical 1 spindle)
(bracket, hand-written for LinuxCNC)
G21 G90 G17 G94
G64 P0.01
T1 M6
G43
M3 S12000
G0 X10 Y10 Z5
G1 Z-1 F300
G2 X30 Y10 I10 J0 F800
G3 X10 Y10 I-10 J0
G0 Z5
T2 M6
G43
M3 S8000
G98 G83 X50 Y20 Z-6 R0.5 Q2 F150
X60 Y20
X70
G80
M5
G0 Z5
M2
";

fn tools() -> Vec<JobTool> {
    vec![
        JobTool {
            number: 1,
            description: "Flat 3 mm".to_owned(),
            speed: 12000,
        },
        JobTool {
            number: 2,
            description: "Drill 3 mm".to_owned(),
            speed: 8000,
        },
    ]
}

fn config(key: &str, change: ChangeStrategy) -> MachineConfig {
    MachineConfig {
        dialect: key.to_owned(),
        change: Some(change),
        air: None,
        laser_s_max: 0,
        program_header: Vec::new(),
        program_footer: Vec::new(),
        home_first: false,
        clear_z: 5.0,
        peck_reentry: 0.2,
    }
}

const GRBL: &str = "\
(bracket, hand-written for LinuxCNC)
G21 G90 G17 G94
M3 S12000
G0 X10 Y10 Z5
G1 Z-1 F300
G2 X30 Y10 I10 J0 F800
G3 X10 Y10 I-10 J0
G0 Z5
M5
G0 Z30
(Tool change: T2 Drill 3 mm)
M0
M3 S8000
G4 P3
G0 Z5
M3 S8000
G0 X50 Y20
G0 Z0.5
G1 Z-2 F150
G0 Z0.5
G0 Z-1.8
G1 Z-4
G0 Z0.5
G0 Z-3.8
G1 Z-6
G0 Z5
G0 X60
G0 Z0.5
G1 Z-2
G0 Z0.5
G0 Z-1.8
G1 Z-4
G0 Z0.5
G0 Z-3.8
G1 Z-6
G0 Z5
G0 X70
G0 Z0.5
G1 Z-2
G0 Z0.5
G0 Z-1.8
G1 Z-4
G0 Z0.5
G0 Z-3.8
G1 Z-6
G0 Z5
M5
G0 Z5
M30
";

const LINUXCNC: &str = "\
(bracket, hand-written for LinuxCNC)
G21 G90 G17 G94
G40 G49 G80
G64 P0.01
T1 M6
G43
M3 S12000
G0 X10 Y10 Z5
G1 Z-1 F300
G2 X30 Y10 I10 J0 F800
G3 X10 Y10 I-10 J0
G0 Z5
M5
T2 M6
G43
M3 S8000
G4 P3
G0 Z5
M3 S8000
G0 X50 Y20
G98 G83 X50 Y20 Z-6 R0.5 Q2 F150
X60 Y20
X70 Y20
G80
G0 Z5
M5
G0 Z5
M30
";

#[test]
fn a_hand_written_linuxcnc_file_translates_to_grbl_and_linuxcnc() {
    let parsed = text::parse(FILE).unwrap();
    assert_eq!(
        parsed.dropped,
        ["line 4: G64", "line 6: G43", "line 14: G43", "line 19: G80"]
    );
    let manual = ChangeStrategy::ManualPause {
        change_height: Mm(30.0),
        spin_up: 3.0,
        probe: None,
    };
    let grbl = cnc::write(&parsed.program, &tools(), &config("mill-grbl", manual)).unwrap();
    assert_eq!(grbl.text, GRBL, "\n{}", grbl.text);
    let m6 = ChangeStrategy::NativeM6 { spin_up: 3.0 };
    let linuxcnc = cnc::write(&parsed.program, &tools(), &config("mill-linuxcnc", m6)).unwrap();
    assert_eq!(linuxcnc.text, LINUXCNC, "\n{}", linuxcnc.text);
}

#[test]
fn foreign_words_are_refused_with_their_line() {
    let refused = [
        ("O100 sub", "O"),
        ("#1 = 5", "#"),
        ("G1 X[1+2]", "X without a number"),
        ("M101", "M101"),
        ("G28", "G28"),
        ("G53 G0 Z0", "G53"),
        ("G92 X0", "G92"),
        ("G38.2 Z-10 F50", "G38.2"),
        ("G10 L20 P0 Z0", "G10"),
        ("M4 S1000", "M4"),
        ("T3", "T without M6"),
        ("M8", "coolant"),
        ("G1 X1 ; note", "semicolon"),
    ];
    for (line, what) in refused {
        let text = format!("(curvyo canonical 1 spindle)\nG21 G90 G17 G94\n{line}\n");
        let e = text::parse(&text).unwrap_err();
        assert_eq!(e.line, 3, "{line}: {e:?}");
        assert!(e.what.contains(what), "{line}: {e:?}");
    }
    let without = text::parse("G21 G90\nG0 X1\n").unwrap_err();
    assert_eq!(without.line, 1, "no E1 line: {without:?}");
}
