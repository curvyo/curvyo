//! The virtual GRBL against `specs/0161-cnc-output` criterion 89: `G2` and `G3` in the centre
//! and radius forms, cut into chords within `$12`, and GRBL 1.1's arc errors.

use std::fmt::Write as _;

use super::tests::{last_position, router, stream, text};
use super::*;

fn grbl() -> VirtualGrbl {
    let mut g = VirtualGrbl::new(GrblSettings::default());
    g.take_output();
    g
}

fn settle(g: &mut VirtualGrbl) -> String {
    let mut out = String::new();
    for _ in 0..10_000 {
        out += &text(&g.advance(0.05));
        if !g.moving() {
            break;
        }
    }
    out + &text(&g.advance(0.05))
}

fn answer(line: &str) -> String {
    let mut g = grbl();
    g.receive(format!("G0 X10 Y10\n{line}\n").as_bytes());
    settle(&mut g)
}

#[test]
fn c89_the_arc_errors_are_grbl_1_1s() {
    // From (10, 10), as GRBL 1.1's `error_codes_en_US.csv` and `gcode.c` define them.
    let table = [
        ("G2 X20 Y10 I5 J0 F500", "ok\r\nok\r\n"),
        ("G2 Z-1 I5 F500", "ok\r\nerror:32\r\n"),
        ("G2 X20 Y10 F500", "ok\r\nerror:35\r\n"),
        ("G2 X20 Y10 I5.1 J0 F500", "ok\r\nerror:33\r\n"),
        ("G2 X20 Y10 I5 J0.004 F500", "ok\r\nok\r\n"),
        ("G2 X20 Y10 R4 F500", "ok\r\nerror:34\r\n"),
        ("G2 X10 Y10 R4 F500", "ok\r\nerror:33\r\n"),
        ("G1 X20 I5 F500", "ok\r\nerror:36\r\n"),
        ("G2 X20 Y10 I5 J0", "ok\r\nerror:22\r\n"),
    ];
    for (line, want) in table {
        assert_eq!(answer(line), want, "{line}");
    }
}

#[test]
fn c89_traced_positions_lie_within_0_002_mm_of_the_arc_in_both_forms() {
    for line in [
        "G2 X20 Y10 I5 J0 F600",
        "G2 X20 Y10 R5 F600",
        "G3 X20 Y10 R-5 F600",
    ] {
        let north = line.starts_with("G2");
        let mut g = grbl();
        g.receive(format!("G0 X10 Y10\n{line}\n").as_bytes());
        assert_eq!(settle(&mut g), "ok\r\nok\r\n", "{line}");
        let arc: Vec<[f64; 3]> = g.executed.iter().skip(1).map(|e| e.target).collect();
        assert!(arc.len() > 30, "{line}: {} chords", arc.len());
        let mut from = [10.0, 10.0];
        for p in &arc {
            let r = libm::hypot(p[0] - 15.0, p[1] - 10.0);
            assert!((r - 5.0).abs() < 1e-4, "{line}: {p:?}");
            let mid = [
                f64::midpoint(from[0], p[0]) - 15.0,
                f64::midpoint(from[1], p[1]) - 10.0,
            ];
            assert!(5.0 - libm::hypot(mid[0], mid[1]) <= 0.002_1, "{line}");
            // From the west, `G2` (clockwise) runs over the north and `G3` over the south.
            if (p[1] - 10.0).abs() > 1e-6 {
                assert_eq!(p[1] > 10.0, north, "{line}: {p:?}");
            }
            from = [p[0], p[1]];
        }
        let end = arc.last().unwrap();
        assert!((end[0] - 20.0).abs() < 1e-9 && (end[1] - 10.0).abs() < 1e-9);
    }
}

#[test]
fn c89_the_planner_times_an_arc_as_its_chords() {
    let s = GrblSettings::default();
    let arc = plan_time("G1 X10 F600\nG3 X-10 Y0 I-10 J0\n", &s);
    let chords = arc_segments(
        [10.0, 0.0, 0.0],
        [-10.0, 0.0, 0.0],
        [-10.0, 0.0],
        10.0,
        false,
        0.002,
    )
    .iter()
    .fold(String::new(), |mut out, p| {
        let _ = writeln!(out, "X{:.6} Y{:.6}", p[0], p[1]);
        out
    });
    let lines = plan_time(&format!("G1 X10 F600\n{chords}"), &s);
    assert!((arc.total.get() - lines.total.get()).abs() < 1e-6);
    // 10 mm and a half circle of 31.4 mm at 600 mm/min, accelerations aside.
    let half = (10.0 + std::f64::consts::PI * 10.0) / 10.0;
    assert!(arc.total.get() > half, "{}", arc.total.get());
}

/// The GRBL goldens of slices 1 and 7 that no earlier test streams (criteria 88, 89): every
/// other GRBL golden already runs in `tests.rs` and `tests_c6.rs`, now with its arcs.
const ARC_GOLDENS: [&str; 3] = [
    include_str!("../../../curvyo-cnc-core/tests/fixtures/cnc_grbl_profile_outside.nc"),
    include_str!("../../../curvyo-cnc-core/tests/fixtures/cnc_grbl_profile_inside.nc"),
    include_str!("../../../curvyo-cnc-core/tests/fixtures/cnc_grbl_arcs.nc"),
];

#[test]
fn c89_the_arc_goldens_run_to_their_last_move_without_an_error() {
    for job in ARC_GOLDENS {
        assert!(job.contains("\nG2 ") || job.contains("\nG3 "));
        let mut g = VirtualGrbl::new(router());
        g.take_output();
        let replies = stream(&mut g, job);
        assert!(replies.iter().all(|r| r == "ok"), "{replies:?}");
        assert!(g.faults.is_empty(), "{:?}", g.faults);
        let (end, want) = (g.position(), last_position(job));
        for axis in 0..3 {
            assert!((end[axis] - want[axis]).abs() < 1e-3, "{end:?} {want:?}");
        }
    }
}
