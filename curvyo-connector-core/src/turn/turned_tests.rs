//! The turned text: a golden per word kind, the refusals, the map from two points and its inverse
//! (`specs/x0k2-continue-job` criteria 30 to 32, adrs X12, X13).

use std::fmt::Write as _;

use super::line::Start;
use super::*;
use crate::millimetres::Millimetres;

fn mm(x: f64, y: f64) -> [Millimetres; 2] {
    [Millimetres(x), Millimetres(y)]
}

fn quarter() -> Turn {
    Turn::new(0.0, 1.0).unwrap()
}

/// A quarter turn counter-clockwise, then 100 right and 50 down: `(x, y)` becomes `(100 - y, x - 50)`.
fn map() -> TextMap {
    Rigid {
        turn: quarter(),
        shift: mm(100.0, -50.0),
    }
    .text_map(mm(0.0, 0.0), mm(0.0, 0.0))
}

fn start() -> Start {
    Start {
        inches: false,
        incremental: false,
        plane: 17,
        motion: 0,
        position: [None, None],
        carry: [0.0; 2],
    }
}

fn fixture(name: &str) -> String {
    let path = format!("{}/tests/fixtures/turn/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// (case, first line, the state before it)
fn golden() -> [(&'static str, u32, Start); 6] {
    let inches = Start {
        inches: true,
        ..start()
    };
    [
        ("vector_g1", 4, start()),
        ("arcs_ij", 2, start()),
        ("g53_copied", 2, start()),
        ("g91_passage", 2, start()),
        ("inch_g20", 2, inches),
        ("max_line", 2, start()),
    ]
}

#[test]
fn every_turned_text_matches_its_golden_file() {
    for (case, from, state) in golden() {
        let turned = move_text(&fixture(&format!("{case}.gcode")), from, state, &map())
            .unwrap_or_else(|e| panic!("{case}: {e:?}"));
        assert_eq!(turned, fixture(&format!("{case}.turned")), "{case}");
    }
}

#[test]
fn the_line_count_never_changes_and_the_lines_before_the_entry_stay() {
    for (case, from, state) in golden() {
        let text = fixture(&format!("{case}.gcode"));
        let turned = move_text(&text, from, state, &map()).unwrap();
        assert_eq!(turned.lines().count(), text.lines().count(), "{case}");
        let keep = usize::try_from(from - 1).unwrap();
        assert!(
            turned.lines().take(keep).eq(text.lines().take(keep)),
            "{case}"
        );
    }
}

#[test]
fn a_turned_line_that_grows_past_the_longest_length_is_refused_by_the_check_of_every_line() {
    use crate::gcode_line::{Cause, prepare};
    let text = fixture("max_line.gcode");
    assert!(prepare(&move_text(&text, 2, start(), &map()).unwrap()).is_ok());
    // Y becomes -50.001: one character more.
    let low = Rigid {
        turn: quarter(),
        shift: mm(100.0, -150.0),
    }
    .text_map(mm(0.0, 0.0), mm(0.0, 0.0));
    let grown = move_text(&text, 2, start(), &low).unwrap();
    let refused = prepare(&grown).unwrap_err();
    assert_eq!((refused.line, refused.cause), (2, Cause::TooLong));
}

#[test]
fn the_words_a_turn_cannot_write_are_refused_with_the_line_and_the_word() {
    let table = [
        ("G18\nG2 X30 Z-2 I2 K1\n", "G18"),
        ("G19\nG3 X30 Y2 J2 K1\n", "G19"),
        ("G92 X0 Y0\n", "G92"),
        ("G92.1\n", "G92"),
        ("G10 L2 P1 X5\n", "G10"),
        ("G28 X0\n", "G28"),
        ("G30 Y2\n", "G30"),
        ("G1 X[#1+2]\n", "X[#1+2]"),
        // An axis the text never gave, and one a machine-coordinate move took.
        ("G1 X5\n", "Y unknown"),
        ("G1 Y5\n", "X unknown"),
        ("G0 X1 Y1\nG53 G0 X-10 Y-10\nG1 X5\n", "Y unknown"),
        ("G0 X1 Y1\nG28\nG1 X5\n", "Y unknown"),
    ];
    for (text, word) in table {
        let cannot = move_text(text, 1, start(), &map()).unwrap_err();
        assert_eq!(cannot.word, word, "{text:?}");
        assert!(cannot.text().starts_with("Cannot turn line "), "{text:?}");
    }
    let cannot = move_text("G21\nG0 X1 Y1\nG92 X0\n", 1, start(), &map()).unwrap_err();
    assert_eq!(
        (cannot.line, cannot.text()),
        (3, "Cannot turn line 3: G92".to_owned())
    );
    // Lines before the entry are not looked at; a line without X or Y needs no position.
    assert!(move_text("G92 X0\nG1 Z-1\nM5\n", 2, start(), &map()).is_ok());
}

#[test]
fn a_full_circle_and_a_line_with_only_z_come_through_without_a_position() {
    let text = "G17\nG3 I3\nG1 Z-2 F100\nG91\nG1 Z1\n";
    let turned = move_text(text, 1, start(), &map()).unwrap();
    assert_eq!(turned, "G17\nG3 I0.000 J3.000\nG1 Z-2 F100\nG91\nG1 Z1\n");
}

#[test]
fn the_arc_state_and_the_plane_of_the_entry_count() {
    // The entry stands inside a `G2` in the plane `G18`: refused at its first move.
    let in_arc = Start {
        plane: 18,
        motion: 2,
        position: [Some(0.0), Some(0.0)],
        ..start()
    };
    assert!(move_text("G2 X5 Z-1 I1 K0\n", 1, in_arc, &map()).is_err());
    // A move after a `G17` in the text is a line as any.
    assert!(move_text("G17\nG2 X5 Y5 I1\n", 1, in_arc, &map()).is_ok());
}

#[test]
fn a_plain_shift_takes_the_path_of_slice_two_byte_for_byte() {
    // No fill-in, no change to a `G91` line or an `I`, `J` word: the shift goldens stay as they are.
    let by = TextMap::shifted([1.25, -0.5]);
    let text = "G21 G90\nG0 X10 Y10\nG2 X20 Y10 I5 J0\nG1 Y12\n";
    let moved = move_text(text, 1, start(), &by).unwrap();
    assert_eq!(
        moved,
        "G21 G90\nG0 X11.250 Y9.500\nG2 X21.250 Y9.500 I5 J0\nG1 Y11.500\n"
    );
}

#[test]
fn the_turn_of_two_points_takes_the_marks_to_the_confirmed_places() {
    // The workpiece turned a quarter and moved: mark 1 (0, 0) went to (10, 5), mark 2 (100, 0) to (10, 105).
    let marks = [mm(0.0, 0.0), mm(100.0, 0.0)];
    let heads = [mm(10.0, 5.0), mm(10.0, 105.0)];
    let rigid = Rigid::from_points(marks, heads).unwrap();
    assert!((rigid.turn.degrees() - 90.0).abs() < 1e-9);
    for (mark, head) in marks.iter().zip(heads) {
        let at = rigid.point([mark[0].0, mark[1].0]);
        assert!((at[0] - head[0].0).abs() < 1e-9 && (at[1] - head[1].0).abs() < 1e-9);
    }
    // The midpoints meet when the two jogs differ a little (the error is spread over both).
    let off = [mm(10.0, 5.2), mm(10.0, 105.0)];
    let spread = Rigid::from_points(marks, off).unwrap();
    let mid = spread.point([50.0, 0.0]);
    assert!((mid[0] - 10.0).abs() < 1e-9 && (mid[1] - 55.1).abs() < 1e-9);
}

#[test]
fn two_points_that_do_not_fit_are_refused_with_the_difference_in_words() {
    let marks = [mm(0.0, 0.0), mm(100.0, 0.0)];
    let far = [mm(0.0, 0.0), mm(101.2, 0.0)];
    let near = [mm(0.0, 0.0), mm(98.8, 0.0)];
    let slightly = [mm(0.0, 0.0), mm(100.4, 0.0)];
    let error = Rigid::from_points(marks, far).unwrap_err();
    assert_eq!(
        error.text(),
        "The points are 1.20 mm further apart than the marks"
    );
    let error = Rigid::from_points(marks, near).unwrap_err();
    assert_eq!(
        error.text(),
        "The points are 1.20 mm closer together than the marks"
    );
    assert!(Rigid::from_points(marks, slightly).is_ok());
    // Reference points closer than 10 mm prove no turn.
    let close = [mm(0.0, 0.0), mm(9.0, 0.0)];
    assert_eq!(Rigid::from_points(close, close), Err(PointsError::TooClose));
}

#[test]
fn a_turn_that_moves_the_farther_point_by_a_hundredth_or_less_is_left_out() {
    let marks = [mm(0.0, 0.0), mm(200.0, 0.0)];
    // The chord of 200 mm turned by 0.00005 rad moves its end by 0.005 mm about the midpoint.
    let angle = 0.000_05_f64;
    let tilted = [
        mm(0.0, 0.0),
        mm(200.0 * libm::cos(angle), 200.0 * libm::sin(angle)),
    ];
    let rigid = Rigid::from_points(marks, tilted).unwrap();
    assert!(rigid.turn.is_identity());
    // Twice as much is kept.
    let angle = 0.000_2_f64;
    let tilted = [
        mm(0.0, 0.0),
        mm(200.0 * libm::cos(angle), 200.0 * libm::sin(angle)),
    ];
    assert!(
        !Rigid::from_points(marks, tilted)
            .unwrap()
            .turn
            .is_identity()
    );
}

#[test]
fn a_small_turn_stays_when_the_remainder_lies_far_from_the_points() {
    // 0.005 mm at the points, but a corner 1000 mm from the midpoint moves 0.05 mm.
    let marks = [mm(0.0, 0.0), mm(200.0, 0.0)];
    let angle = 0.000_05_f64;
    let tilted = [
        mm(0.0, 0.0),
        mm(200.0 * libm::cos(angle), 200.0 * libm::sin(angle)),
    ];
    assert!(
        Rigid::from_points_reaching(marks, tilted, 150.0)
            .unwrap()
            .turn
            .is_identity()
    );
    assert!(
        !Rigid::from_points_reaching(marks, tilted, 1000.0)
            .unwrap()
            .turn
            .is_identity()
    );
}

/// A deterministic pseudo-random number in `[0, 1)` (an LCG: no dependency, the same on every run).
#[allow(clippy::cast_precision_loss)] // a 53-bit mantissa is the point
fn random(state: &mut u64) -> f64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    (*state >> 11) as f64 / (1_u64 << 53) as f64
}

#[test]
fn a_point_turned_and_turned_back_is_the_point_within_a_nanometre() {
    let mut seed = 0x5eed_u64;
    for _ in 0..500 {
        let angle = (random(&mut seed) - 0.5) * std::f64::consts::PI;
        let rigid = Rigid {
            turn: Turn::new(libm::cos(angle), libm::sin(angle)).unwrap(),
            shift: mm(
                random(&mut seed) * 400.0 - 200.0,
                random(&mut seed) * 300.0 - 150.0,
            ),
        };
        let p = [
            random(&mut seed) * 800.0 - 400.0,
            random(&mut seed) * 600.0 - 300.0,
        ];
        let back = rigid.inverse_point(rigid.point(p));
        assert!(
            (back[0] - p[0]).abs() < 1e-9 && (back[1] - p[1]).abs() < 1e-9,
            "{rigid:?} {p:?}"
        );
        // The head ring: a head at machine m stands at the design point that went there.
        let run = mm(10.0, 20.0);
        let design = rigid.design_point(
            mm(
                rigid.point([p[0] + 10.0, p[1] + 20.0])[0],
                rigid.point([p[0] + 10.0, p[1] + 20.0])[1],
            ),
            run,
        );
        assert!((design[0] - p[0]).abs() < 1e-9 && (design[1] - p[1]).abs() < 1e-9);
    }
}

#[test]
fn a_text_turned_and_turned_back_gives_its_coordinates_within_the_rounding() {
    let mut seed = 0x00c0_ffee_u64;
    for _ in 0..100 {
        let angle = (random(&mut seed) - 0.5) * std::f64::consts::PI;
        let rigid = Rigid {
            turn: Turn::new(libm::cos(angle), libm::sin(angle)).unwrap(),
            shift: mm(
                random(&mut seed) * 40.0 - 20.0,
                random(&mut seed) * 40.0 - 20.0,
            ),
        };
        let forward = rigid.text_map(mm(5.0, 7.0), mm(1.0, 2.0));
        // A track of absolute moves, some with a single axis, an arc and an incremental passage.
        let mut text = String::from("G21 G90\nG0 X10 Y20\n");
        let mut points = vec![[10.0, 20.0]];
        for _ in 0..20 {
            let (x, y) = (random(&mut seed) * 100.0, random(&mut seed) * 100.0);
            let _ = writeln!(text, "G1 X{x:.3} Y{y:.3} F500");
            points.push([(x * 1000.0).round() / 1000.0, (y * 1000.0).round() / 1000.0]);
        }
        let turned = move_text(&text, 1, start(), &forward).unwrap();
        let back = move_text(&turned, 1, start(), &forward.inverse()).unwrap();
        let read = |t: &str| -> Vec<[f64; 2]> {
            t.lines()
                .filter(|l| l.starts_with("G1") || l.starts_with("G0"))
                .map(|l| {
                    let word = |c: char| {
                        let at = l.find(c).unwrap() + 1;
                        l[at..].split(' ').next().unwrap().parse::<f64>().unwrap()
                    };
                    [word('X'), word('Y')]
                })
                .collect()
        };
        for (got, want) in read(&back).iter().zip(&points) {
            // Two roundings of a thousandth, turned: at most about 0.0015 mm.
            assert!(
                (got[0] - want[0]).abs() < 0.002 && (got[1] - want[1]).abs() < 0.002,
                "{got:?} {want:?}"
            );
        }
    }
}

#[test]
fn the_reach_of_a_remainder_follows_absolute_and_incremental_moves_and_arcs() {
    // (10, 10); (15, -10) by the incremental move; a counter-clockwise half circle about (20, -10)
    // to (25, -10) that dips to (20, -15); a machine-coordinate move that does not count.
    let text = "G21 G90\nG0 X10 Y10\nG91\nG1 X5 Y-20\nG90\nG3 X25 Y-10 I5 J0\nG53 G0 X-300 Y-300\n";
    let r = reach(text, 1, start());
    assert!(r.any());
    assert_eq!(r.min.map(|v| (v * 1e6).round()), [10.0e6, -15.0e6]);
    assert_eq!(r.max.map(|v| (v * 1e6).round()), [25.0e6, 10.0e6]);
    assert!(!reach("G53 G0 X-9\n", 1, start()).any());
}

#[test]
fn a_stored_map_of_slice_two_loads_without_a_turn_and_a_bad_turn_is_refused() {
    let old: Rigid = serde_json::from_str(r#"{"shift":[1.5,-0.75]}"#).unwrap();
    assert_eq!(old.turn, Turn::IDENTITY);
    // No turn is written for a map without one, so the stored files and the goldens stay as they are.
    assert_eq!(
        serde_json::to_string(&old).unwrap(),
        r#"{"shift":[1.5,-0.75]}"#
    );
    let turned = Rigid {
        turn: quarter(),
        shift: mm(1.0, 2.0),
    };
    let json = serde_json::to_string(&turned).unwrap();
    assert_eq!(json, r#"{"turn":{"cos":0.0,"sin":1.0},"shift":[1.0,2.0]}"#);
    assert_eq!(serde_json::from_str::<Rigid>(&json).unwrap(), turned);
    assert!(
        serde_json::from_str::<Rigid>(r#"{"turn":{"cos":2.0,"sin":0.0},"shift":[0,0]}"#).is_err()
    );
    assert!(Turn::new(0.6, 0.7).is_none());
    assert!(Turn::new(f64::NAN, 0.0).is_none());
}

#[test]
fn an_arc_line_in_another_plane_without_x_y_i_j_is_refused() {
    let err = move_text("G18 G2 Z-5 R3\n", 1, start(), &map()).unwrap_err();
    assert_eq!(err.word, "G18");
}

#[test]
fn a_work_system_word_is_refused_with_its_number() {
    let err = move_text("G55\nG1 X1 Y1\n", 1, start(), &map()).unwrap_err();
    assert_eq!(err.word, "G55");
}

#[test]
fn after_a_probe_with_x_the_next_filled_in_axis_is_unknown() {
    // G38.2 X10 leaves X where the probe touched; the next line names only Y.
    let text = "G0 X5 Y5\nG38.2 X10 F50\nG1 Y20\n";
    let err = move_text(text, 1, start(), &map()).unwrap_err();
    assert_eq!(err.word, "X unknown");
    let reach = reach(text, 1, start());
    assert!(reach.any());
}

#[test]
fn two_thousand_turned_g91_steps_end_where_the_map_ends() {
    // `G91 X0.1` turned one degree loses 0.25 um per line when each vector is rounded alone; with
    // the rounding carried the sum stays within the last decimal.
    let (sin, cos) = libm::sincos(1.0_f64 * (core::f64::consts::PI / 180.0));
    let map = Rigid {
        turn: Turn::new(cos, sin).unwrap(),
        shift: mm(0.0, 0.0),
    }
    .text_map(mm(0.0, 0.0), mm(0.0, 0.0));
    let mut text = String::from("G91\n");
    for _ in 0..2000 {
        text.push_str("G1 X0.1\n");
    }
    let turned = move_text(&text, 1, start(), &map).unwrap();
    let (mut x, mut y) = (0.0_f64, 0.0_f64);
    for line in turned.lines().skip(1) {
        for word in line.split_whitespace() {
            match word.split_at(1) {
                ("X", v) => x += v.parse::<f64>().unwrap(),
                ("Y", v) => y += v.parse::<f64>().unwrap(),
                _ => {}
            }
        }
    }
    let want = [200.0 * cos, 200.0 * sin];
    assert!((x - want[0]).abs() < 0.001, "{x} {}", want[0]);
    assert!((y - want[1]).abs() < 0.001, "{y} {}", want[1]);
}

#[test]
fn the_reach_forgets_the_position_after_g28_and_g30_without_axes_like_the_writer() {
    // After `G28` the head is at the stored place the text does not give: `G1 X5` is a move from an
    // unknown point, so the reach must not draw it from (10, 10).
    let text = "G0 X10 Y10\nG28\nG91\nG1 X5 Y5\n";
    let r = reach(text, 1, start());
    assert_eq!(r.max.map(|v| (v * 1e6).round()), [10.0e6, 10.0e6]);
}
