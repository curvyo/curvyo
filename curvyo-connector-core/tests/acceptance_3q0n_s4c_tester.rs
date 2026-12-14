//! Acceptance tests of `specs/3q0n-machine-setup-and-jog` slice 4c (Points on the Jog tab) written by
//! the tester from the criteria and ADR sznq alone: the pure core of the points (`$#`/`$G` text,
//! the lines, `go_legs`, `lower_leg`, `check_path`, the access table and the lock keys).
#![allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::assert_is_empty,
    clippy::unnecessary_wraps,
    clippy::similar_names,
    clippy::expect_used,
    clippy::manual_contains,
    clippy::redundant_closure_for_method_calls,
    clippy::format_collect,
    clippy::single_element_loop
)]

use curvyo_connector_core::{
    AxesPick, ErrorCode, Feed, GoError, GoTarget, Head, Leg, MAX_LEGS, Message, Millimetres, Mode,
    PathError, PointError, PointKey, PointSet, PointsTable, Role, SettingKey, TravelBox, admit,
    check_path, go_legs, lower_leg, point_line, read_points,
};

fn mm(v: f64) -> Option<Millimetres> {
    Some(Millimetres(v))
}

fn row(x: f64, y: f64, z: f64) -> [Option<Millimetres>; 3] {
    [mm(x), mm(y), mm(z)]
}

fn table() -> PointsTable {
    let mut t = PointsTable::default();
    t.offsets.insert(PointKey::G54, row(-100.0, -50.0, -20.0));
    t.offsets.insert(PointKey::G55, row(-200.0, -80.0, -30.0));
    t.offsets.insert(PointKey::G28, row(-5.0, -6.0, -2.0));
    t.offsets.insert(PointKey::G92, row(0.0, 0.0, 0.0));
    t.active = Some(PointKey::G54);
    t
}

const RATES: [Option<Feed>; 3] = [Some(Feed(5000.0)), Some(Feed(4000.0)), Some(Feed(800.0))];

fn mill(raise_to: f64) -> Head {
    Head::Mill {
        raise_to: Millimetres(raise_to),
        top: Some(Millimetres(0.0)),
    }
}

// ---------------------------------------------------------------------------------------------
// S4c-C1 and (h): the `$#` and `$G` parser on odd answers.

fn at(t: &PointsTable, key: PointKey) -> Option<[Option<f64>; 3]> {
    t.offsets.get(&key).map(|r| r.map(|m| m.map(|m| m.0)))
}

#[test]
fn s4c_c01_a_full_answer_is_parsed_and_the_active_system_is_the_gcode_one() {
    let hash = "[G54:-1.000,-2.000,-3.000]\r\n[G55:-10.000,-20.000,-30.000]\r\n[G56:0.000,0.000,0.000]\r\n\
        [G57:0.000,0.000,0.000]\r\n[G58:0.000,0.000,0.000]\r\n[G59:7.500,8.250,9.125]\r\n\
        [G28:-1.000,-1.000,-1.000]\r\n[G30:-2.000,-2.000,-2.000]\r\n[G92:0.000,0.000,0.000]\r\n\
        [TLO:0.000]\r\n[PRB:0.000,0.000,0.000:0]\r\nok\r\n";
    let gc = "[GC:G0 G59 G17 G21 G90 G94 M5 M9 T0 F0 S0]";
    let t = read_points(hash, gc, 1.0);
    assert_eq!(t.offsets.len(), 9);
    assert_eq!(
        at(&t, PointKey::G59),
        Some([Some(7.5), Some(8.25), Some(9.125)])
    );
    assert_eq!(t.active, Some(PointKey::G59));
    assert_eq!(t.tlo, Some(Millimetres(0.0)));
    // The unit factor turns inches into millimetres.
    let inch = read_points("[G54:1.000,2.000,3.000]", gc, 25.4);
    let g54 = at(&inch, PointKey::G54).unwrap();
    assert!((g54[0].unwrap() - 25.4).abs() < 1e-9 && (g54[1].unwrap() - 50.8).abs() < 1e-9);
}

#[test]
fn s4c_c01_h_unanswered_rows_are_absent_never_guessed() {
    // Nothing, an error, garbage.
    for (hash, gc) in [
        ("", ""),
        ("error:8\r\n", "error:8\r\n"),
        ("ok\r\n", "ok\r\n"),
        ("[", "[GC:"),
        ("[G54", "[GC:G0 G54"),
        ("\u{0}\u{1}[]\n[:]\n[G54:]\n", "[GC:]"),
    ] {
        let t = read_points(hash, gc, 1.0);
        assert!(
            t.offsets.values().all(|r| r.iter().all(Option::is_none)),
            "{hash:?} gave {t:?}"
        );
        assert_eq!(t.active, None, "{gc:?}");
        assert_eq!(t.tlo, None);
    }
    // One row only: the others stay absent (no zeros filled in).
    let t = read_points("[G55:1.000,2.000,3.000]\n", "", 1.0);
    assert_eq!(t.offsets.len(), 1);
    assert!(t.row(PointKey::G54).is_none() && t.row(PointKey::G92).is_none());
    assert_eq!(t.row(PointKey::G55), Some([1.0, 2.0, 3.0]));
    // A half-printed row has holes and `row` is None for it.
    let t = read_points("[G54:1.000,2.000]\n", "", 1.0);
    assert_eq!(t.row(PointKey::G54), None);
    assert_ne!(
        at(&t, PointKey::G54),
        Some([Some(1.0), Some(2.0), Some(0.0)])
    );
    // Not-a-number and infinities are never a value.
    let t = read_points("[G54:nan,inf,-inf]\n", "", 1.0);
    assert_eq!(t.row(PointKey::G54), None);
}

#[test]
fn s4c_c01_h_probe_and_tool_length_lines_and_extra_spaces_do_not_confuse_the_rows() {
    let hash = "[PRB:1.000,2.000,3.000:1]\n[TLO:-1.250]\n[G54:  -1.000 , -2.000 ,-3.000 ]\n[G28:4.000,5.000,6.000]\n";
    let t = read_points(hash, "", 1.0);
    assert_eq!(t.tlo, Some(Millimetres(-1.25)));
    // The probe line is no row: the offsets hold only G54 and G28.
    assert!(
        t.offsets
            .keys()
            .all(|k| matches!(k, PointKey::G54 | PointKey::G28))
    );
    assert_eq!(t.row(PointKey::G28), Some([4.0, 5.0, 6.0]));
    // Extra spaces inside a row: either read right or left absent, never read wrong.
    if let Some(r) = t.row(PointKey::G54) {
        assert_eq!(r, [-1.0, -2.0, -3.0]);
    }
    // Four numbers in a row: never shifted into other axes.
    let t = read_points("[G54:1.000,2.000,3.000,4.000]\n", "", 1.0);
    if let Some(r) = t.row(PointKey::G54) {
        assert_eq!(r, [1.0, 2.0, 3.0]);
    }
}

#[test]
fn s4c_c01_h_the_active_system_is_only_a_work_system_word_of_the_gc_line() {
    for (gc, active) in [
        (
            "[GC:G0 G54 G17 G21 G90 G94 M5 M9 T0 F0 S0]",
            Some(PointKey::G54),
        ),
        (
            "[GC:G1 G56 G17 G20 G91 G94 M3 M8 T1 F10 S100]",
            Some(PointKey::G56),
        ),
        ("[GC:G0 G17 G21 G90 G94 M5 M9 T0 F0 S0]", None),
        // G54.1 is no system GRBL has: never read as G54.
        ("[GC:G0 G54.1 G17 G21 G90 G94 M5 M9 T0 F0 S0]", None),
        // G28/G30/G92 words in the text are no system.
        ("[GC:G0 G28 G92 G17]", None),
    ] {
        assert_eq!(read_points("", gc, 1.0).active, active, "{gc}");
    }
}

/// The io layer passes the lines GRBL printed for `$G`, each with a newline. An asynchronous
/// `[MSG:...]` line printed in between (for example the unlock notice) must not hide the active
/// system.
#[test]
fn s4c_c01_h_the_gcode_state_line_amid_other_bracket_lines_still_names_the_active_system() {
    let t = read_points("", "[GC:G0 G55 G17 G21 G90 G94 M5 M9 T0 F0 S0]\n", 1.0);
    assert_eq!(t.active, Some(PointKey::G55));
    let t = read_points(
        "",
        "[MSG:Caution: Unlocked]\n[GC:G0 G57 G17 G21 G90 G94 M5 M9 T0 F0 S0]\n",
        1.0,
    );
    assert_eq!(t.active, Some(PointKey::G57));
}

// ---------------------------------------------------------------------------------------------
// S4c-C3, C4, C5 (e): the lines.

#[test]
fn s4c_c03_c04_the_lines_of_every_row_and_action() {
    let here = |axes| PointSet::Here { axes };
    assert_eq!(
        point_line(PointKey::G28, here(AxesPick::ALL)).unwrap(),
        "G28.1"
    );
    assert_eq!(
        point_line(PointKey::G30, here(AxesPick::XY)).unwrap(),
        "G30.1"
    );
    for (n, key) in [
        PointKey::G54,
        PointKey::G55,
        PointKey::G56,
        PointKey::G57,
        PointKey::G58,
        PointKey::G59,
    ]
    .into_iter()
    .enumerate()
    {
        let p = n + 1;
        assert_eq!(
            point_line(key, here(AxesPick::ALL)).unwrap(),
            format!("G10 L20 P{p} X0 Y0 Z0")
        );
        assert_eq!(
            point_line(key, here(AxesPick::XY)).unwrap(),
            format!("G10 L20 P{p} X0 Y0")
        );
        assert_eq!(
            point_line(key, here(AxesPick::Z)).unwrap(),
            format!("G10 L20 P{p} Z0")
        );
        assert_eq!(
            point_line(
                key,
                here(AxesPick {
                    x: true,
                    y: false,
                    z: true
                })
            )
            .unwrap(),
            format!("G10 L20 P{p} X0 Z0")
        );
        assert_eq!(point_line(key, PointSet::Activate).unwrap(), key.name());
        assert_eq!(
            point_line(
                key,
                PointSet::Values {
                    x: mm(12.5),
                    y: None,
                    z: mm(-3.0)
                }
            )
            .unwrap(),
            format!("G10 L20 P{p} X12.5 Z-3")
        );
        // A system is not cleared.
        assert_eq!(point_line(key, PointSet::Clear), Err(PointError::Malformed));
    }
    assert_eq!(
        point_line(PointKey::G92, here(AxesPick::XY)).unwrap(),
        "G92 X0 Y0"
    );
    assert_eq!(
        point_line(PointKey::G92, here(AxesPick::ALL)).unwrap(),
        "G92 X0 Y0 Z0"
    );
    assert_eq!(point_line(PointKey::G92, PointSet::Clear).unwrap(), "G92.1");
}

#[test]
fn s4c_c03_c04_pairs_that_do_not_exist_and_empty_or_odd_values_are_no_line() {
    let none = AxesPick {
        x: false,
        y: false,
        z: false,
    };
    let typed = PointSet::Values {
        x: mm(1.0),
        y: None,
        z: None,
    };
    for key in [PointKey::G28, PointKey::G30] {
        for how in [typed, PointSet::Activate, PointSet::Clear] {
            assert!(point_line(key, how).is_err(), "{key} {how:?}");
        }
    }
    assert!(point_line(PointKey::G92, PointSet::Activate).is_err());
    // ADR sznq decision 2: `G92` takes Here and Clear only; typed values are for G54 to G59
    // (S4c-C14: "`--x/--y/--z` is accepted only for work-zero rows").
    assert!(
        point_line(PointKey::G92, typed).is_err(),
        "G92 with typed values is a line: {:?}",
        point_line(PointKey::G92, typed)
    );
    assert!(point_line(PointKey::G54, PointSet::Here { axes: none }).is_err());
    assert!(point_line(PointKey::G92, PointSet::Here { axes: none }).is_err());
    let empty = PointSet::Values {
        x: None,
        y: None,
        z: None,
    };
    assert!(point_line(PointKey::G55, empty).is_err());
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let how = PointSet::Values {
            x: mm(bad),
            y: None,
            z: None,
        };
        assert!(point_line(PointKey::G55, how).is_err(), "{bad}");
    }
    // A negative zero and a tiny value never print `-0` or an exponent.
    let line = point_line(
        PointKey::G56,
        PointSet::Values {
            x: mm(-0.0),
            y: mm(1e-9),
            z: mm(123_456.789_123),
        },
    )
    .unwrap();
    assert!(
        !line.contains('e') && !line.contains("-0 ") && !line.contains("-0\n"),
        "{line}"
    );
    assert!(line.starts_with("G10 L20 P3 X0 Y0 Z123456.789"), "{line}");
}

#[test]
fn s4c_point_keys_round_trip_and_map_to_the_system_number() {
    for (name, n) in [
        ("G54", 1),
        ("G55", 2),
        ("G56", 3),
        ("G57", 4),
        ("G58", 5),
        ("G59", 6),
    ] {
        let key: PointKey = name.parse().unwrap();
        assert_eq!(key.system(), Some(n));
        assert_eq!(PointKey::of_system(n), Some(key));
    }
    assert!("G53".parse::<PointKey>().is_err());
    assert!("G54.1".parse::<PointKey>().is_err());
    assert!("".parse::<PointKey>().is_err());
    assert_eq!(PointKey::of_system(0), None);
    assert_eq!(PointKey::of_system(7), None);
    for key in [PointKey::G28, PointKey::G30, PointKey::G92] {
        assert_eq!(key.system(), None);
    }
}

// ---------------------------------------------------------------------------------------------
// S4c-C7 to C9 (a), (b), (f): go_legs and lower_leg.

fn z_never_lowers(legs: &[Leg], from_z: f64) {
    let mut z = from_z;
    for l in legs {
        if let Some(nz) = l.z {
            assert!(nz.0 >= z - 1e-9, "a leg lowers Z from {z} to {}", nz.0);
            z = nz.0;
        }
    }
}

/// A grid over start heights, raise heights and rows: the order is raise, XY and nothing else;
/// Z never goes down; the raise is skipped when already higher; a laser has one XY leg.
#[test]
fn s4c_c07_c09_go_legs_never_lowers_z_and_keeps_the_order_over_a_grid() {
    let t = table();
    for key in [PointKey::G28, PointKey::G54, PointKey::G55, PointKey::G92] {
        for at_z in [-200.0, -60.0, -30.0, -10.0, -9.999, 0.0, 5.0] {
            for raise in [0.0, 0.5, 5.0, 10.0, 25.0, 1000.0] {
                let legs = go_legs(
                    GoTarget::Row(key),
                    &t,
                    [-20.0, -20.0, at_z],
                    mill(raise),
                    RATES,
                )
                .unwrap_or_else(|e| panic!("{key} {at_z} {raise}: {e}"));
                assert!(matches!(legs.len(), 1 | 2), "{legs:?}");
                z_never_lowers(&legs, at_z);
                let last = legs.last().unwrap();
                assert!(
                    last.x.is_some() && last.y.is_some() && last.z.is_none(),
                    "{legs:?}"
                );
                if legs.len() == 2 {
                    assert!(legs[0].x.is_none() && legs[0].y.is_none() && legs[0].z.is_some());
                }
                for l in &legs {
                    assert!(l.feed.0 > 0.0 && l.feed.0.is_finite());
                }
            }
        }
    }
}

#[test]
fn s4c_c07_the_raise_height_is_the_change_height_in_machine_z_with_the_active_offset() {
    // G54 offset z = -20, change height 10 work mm: machine Z -10.
    let legs = go_legs(
        GoTarget::Row(PointKey::G55),
        &table(),
        [0.0, 0.0, -80.0],
        mill(10.0),
        RATES,
    )
    .unwrap();
    assert_eq!(legs.len(), 2);
    assert!((legs[0].z.unwrap().0 - (-10.0)).abs() < 1e-9, "{legs:?}");
    assert_eq!(legs[1].x, mm(-200.0));
    assert_eq!(legs[1].y, mm(-80.0));
    // With a temporary G92 offset of +3 in Z the raise follows it.
    let mut t = table();
    t.offsets.insert(PointKey::G92, row(0.0, 0.0, 3.0));
    let legs = go_legs(
        GoTarget::Row(PointKey::G55),
        &t,
        [0.0, 0.0, -80.0],
        mill(10.0),
        RATES,
    )
    .unwrap();
    assert!((legs[0].z.unwrap().0 - (-7.0)).abs() < 1e-9, "{legs:?}");
    // Already at the raise height (within 0.001): no raise leg.
    let legs = go_legs(
        GoTarget::Row(PointKey::G55),
        &table(),
        [0.0, 0.0, -10.0],
        mill(10.0),
        RATES,
    )
    .unwrap();
    assert_eq!(legs.len(), 1);
    // The raise is capped at the top of the Z travel, never above it.
    let legs = go_legs(
        GoTarget::Row(PointKey::G55),
        &table(),
        [0.0, 0.0, -80.0],
        mill(500.0),
        RATES,
    )
    .unwrap();
    assert_eq!(legs[0].z, mm(0.0));
}

#[test]
fn s4c_c09_a_laser_has_one_xy_leg_and_never_a_z_even_with_any_start() {
    for at_z in [-100.0, -5.0, 0.0, 12.0] {
        for key in [PointKey::G28, PointKey::G54, PointKey::G92] {
            let legs = go_legs(
                GoTarget::Row(key),
                &table(),
                [3.0, 4.0, at_z],
                Head::Laser,
                RATES,
            )
            .unwrap();
            assert_eq!(legs.len(), 1);
            assert!(legs[0].z.is_none() && legs[0].x.is_some() && legs[0].y.is_some());
        }
    }
    // An own point with a Z: still only XY.
    let own = GoTarget::Own {
        x: Millimetres(-10.0),
        y: Millimetres(-20.0),
        z: mm(-5.0),
    };
    let legs = go_legs(own, &table(), [0.0, 0.0, 0.0], Head::Laser, RATES).unwrap();
    assert_eq!(legs.len(), 1);
    assert!(legs[0].z.is_none());
}

#[test]
fn s4c_c07_c08_an_own_point_with_and_without_z_never_lowers_in_go_legs() {
    for z in [None, mm(-7.0), mm(3.0)] {
        let own = GoTarget::Own {
            x: Millimetres(-10.0),
            y: Millimetres(-20.0),
            z,
        };
        for at_z in [-50.0, -5.0, 0.0] {
            let legs = go_legs(own, &table(), [0.0, 0.0, at_z], mill(10.0), RATES).unwrap();
            z_never_lowers(&legs, at_z);
            assert!(legs.last().unwrap().z.is_none());
        }
    }
}

#[test]
fn s4c_c08_lower_leg_exists_only_for_a_point_with_z_and_only_when_the_head_is_there() {
    let t = table();
    // A row has a Z (its offset): the Z-only leg is to that Z.
    let leg = lower_leg(
        GoTarget::Row(PointKey::G55),
        &t,
        [-200.0, -80.0, -10.0],
        RATES,
    )
    .unwrap();
    assert!(leg.x.is_none() && leg.y.is_none());
    assert_eq!(leg.z, mm(-30.0));
    // Not there (more than 0.01 mm away).
    assert_eq!(
        lower_leg(
            GoTarget::Row(PointKey::G55),
            &t,
            [-199.9, -80.0, -10.0],
            RATES
        ),
        Err(GoError::NotThere)
    );
    assert_eq!(
        lower_leg(
            GoTarget::Row(PointKey::G55),
            &t,
            [-200.0, -79.9, -10.0],
            RATES
        ),
        Err(GoError::NotThere)
    );
    // Own point without Z: Z is never lowered by any press.
    let own = GoTarget::Own {
        x: Millimetres(-10.0),
        y: Millimetres(-20.0),
        z: None,
    };
    assert_eq!(
        lower_leg(own, &t, [-10.0, -20.0, 0.0], RATES),
        Err(GoError::NoZ)
    );
    let own = GoTarget::Own {
        x: Millimetres(-10.0),
        y: Millimetres(-20.0),
        z: mm(-8.0),
    };
    assert_eq!(
        lower_leg(own, &t, [-10.0, -20.0, 0.0], RATES).unwrap().z,
        mm(-8.0)
    );
    // An unread row is not guessed.
    assert_eq!(
        lower_leg(GoTarget::Row(PointKey::G59), &t, [0.0; 3], RATES),
        Err(GoError::NotRead)
    );
}

#[test]
fn s4c_c10_an_unread_target_or_unknown_active_system_gives_no_legs() {
    let t = table();
    assert_eq!(
        go_legs(
            GoTarget::Row(PointKey::G59),
            &t,
            [0.0; 3],
            Head::Laser,
            RATES
        ),
        Err(GoError::NotRead)
    );
    let mut no_active = table();
    no_active.active = None;
    // A mill needs the active offset for the raise; the laser needs none for a stored row.
    assert_eq!(
        go_legs(
            GoTarget::Row(PointKey::G55),
            &no_active,
            [0.0; 3],
            mill(10.0),
            RATES
        ),
        Err(GoError::NotRead)
    );
    // An all-zero row is allowed ("at machine zero").
    let mut zero = table();
    zero.offsets.insert(PointKey::G56, row(0.0, 0.0, 0.0));
    let legs = go_legs(
        GoTarget::Row(PointKey::G56),
        &zero,
        [-5.0, -5.0, 0.0],
        Head::Laser,
        RATES,
    )
    .unwrap();
    assert_eq!(legs[0].x, mm(0.0));
    assert_eq!(legs[0].y, mm(0.0));
}

#[test]
fn s4c_c10_go_to_g92_is_the_active_offset_plus_the_temporary_offset() {
    let mut t = table();
    t.offsets.insert(PointKey::G92, row(1.0, 2.0, 3.0));
    let legs = go_legs(
        GoTarget::Row(PointKey::G92),
        &t,
        [0.0; 3],
        Head::Laser,
        RATES,
    )
    .unwrap();
    assert_eq!(legs[0].x, mm(-99.0));
    assert_eq!(legs[0].y, mm(-48.0));
}

#[test]
fn s4c_c07_the_feed_is_the_slowest_rate_of_the_moving_axes_and_never_zero() {
    let legs = go_legs(
        GoTarget::Row(PointKey::G55),
        &table(),
        [0.0, 0.0, -80.0],
        mill(10.0),
        [Some(Feed(9000.0)), Some(Feed(1200.0)), Some(Feed(300.0))],
    )
    .unwrap();
    assert!((legs[0].feed.0 - 300.0).abs() < 1e-9);
    assert!((legs[1].feed.0 - 1200.0).abs() < 1e-9);
    // Unknown or zero rates still give a positive feed.
    for rates in [[None; 3], [Some(Feed(0.0)); 3]] {
        let legs = go_legs(
            GoTarget::Row(PointKey::G55),
            &table(),
            [0.0, 0.0, -80.0],
            mill(10.0),
            rates,
        )
        .unwrap();
        assert!(legs.iter().all(|l| l.feed.0 > 0.0 && l.feed.0.is_finite()));
    }
}

// ---------------------------------------------------------------------------------------------
// S4c-C10, C12 (c): check_path.

fn leg(x: Option<f64>, y: Option<f64>, z: Option<f64>) -> Leg {
    Leg {
        x: x.map(Millimetres),
        y: y.map(Millimetres),
        z: z.map(Millimetres),
        feed: Feed(1000.0),
    }
}

#[test]
fn s4c_c10_homed_a_target_outside_the_travel_is_refused_on_every_axis_and_edge() {
    let b = TravelBox::new([400.0, 300.0], [false, false]).with_z(80.0);
    let check = |l: Leg| check_path(&[l], [0.0; 3], Some(&b), true, Some(true));
    assert_eq!(check(leg(Some(-400.0), Some(-300.0), Some(-80.0))), Ok(()));
    assert_eq!(check(leg(Some(0.0), Some(0.0), Some(0.0))), Ok(()));
    assert_eq!(
        check(leg(Some(-400.01), None, None)),
        Err(PathError::OutsideTravel)
    );
    assert_eq!(
        check(leg(Some(0.01), None, None)),
        Err(PathError::OutsideTravel)
    );
    assert_eq!(
        check(leg(None, Some(-300.01), None)),
        Err(PathError::OutsideTravel)
    );
    assert_eq!(
        check(leg(None, Some(0.5), None)),
        Err(PathError::OutsideTravel)
    );
    assert_eq!(
        check(leg(None, None, Some(-80.5))),
        Err(PathError::OutsideTravel)
    );
    assert_eq!(
        check(leg(None, None, Some(0.5))),
        Err(PathError::OutsideTravel)
    );
    // A later leg outside refuses the whole path (nothing is sent for the first either).
    let path = [leg(None, None, Some(-10.0)), leg(Some(-500.0), None, None)];
    assert_eq!(
        check_path(&path, [0.0; 3], Some(&b), true, Some(true)),
        Err(PathError::OutsideTravel)
    );
}

#[test]
fn s4c_c12_homing_on_and_not_homed_is_home_first_and_homing_off_does_not_check_the_travel() {
    let b = TravelBox::new([400.0, 300.0], [false, false]);
    let far = [leg(Some(-9999.0), None, None)];
    assert_eq!(
        check_path(&far, [0.0; 3], Some(&b), false, Some(true)),
        Err(PathError::HomeRequired)
    );
    // Homing off, not homed: the controller's soft limits decide.
    assert_eq!(
        check_path(&far, [0.0; 3], Some(&b), false, Some(false)),
        Ok(())
    );
    // Unknown `$22` and not homed: not refused as "Home first" (permit over refuse).
    assert_eq!(check_path(&far, [0.0; 3], Some(&b), false, None), Ok(()));
    // The travel unknown: nothing to check.
    assert_eq!(check_path(&far, [0.0; 3], None, true, Some(true)), Ok(()));
}

#[test]
fn s4c_c10_malformed_paths_are_refused_before_any_byte() {
    let ok = leg(Some(-1.0), None, None);
    assert_eq!(
        check_path(&[], [0.0; 3], None, true, None),
        Err(PathError::Malformed)
    );
    assert_eq!(
        check_path(&vec![ok; MAX_LEGS + 1], [0.0; 3], None, true, None),
        Err(PathError::Malformed)
    );
    assert_eq!(
        check_path(&vec![ok; MAX_LEGS], [0.0; 3], None, true, None),
        Ok(())
    );
    assert_eq!(
        check_path(&[leg(None, None, None)], [0.0; 3], None, true, None),
        Err(PathError::Malformed)
    );
    assert_eq!(
        check_path(
            &[leg(Some(f64::NAN), None, None)],
            [0.0; 3],
            None,
            true,
            None
        ),
        Err(PathError::Malformed)
    );
    assert_eq!(
        check_path(
            &[leg(Some(f64::INFINITY), None, None)],
            [0.0; 3],
            None,
            true,
            None
        ),
        Err(PathError::Malformed)
    );
    for feed in [0.0, -5.0, f64::NAN, f64::INFINITY] {
        let mut l = ok;
        l.feed = Feed(feed);
        assert_eq!(
            check_path(&[l], [0.0; 3], None, true, None),
            Err(PathError::Malformed),
            "{feed}"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// S4c-C6: access and lock keys.

fn all_points_messages() -> Vec<Message> {
    let mut v = vec![
        Message::ReadPoints,
        Message::MovePath {
            legs: vec![leg(Some(-1.0), None, None)],
        },
    ];
    for key in PointKey::ALL {
        for how in [
            PointSet::Here {
                axes: AxesPick::ALL,
            },
            PointSet::Activate,
            PointSet::Clear,
            PointSet::Values {
                x: mm(1.0),
                y: None,
                z: None,
            },
        ] {
            v.push(Message::SetPoint { key, how });
        }
    }
    v
}

#[test]
fn s4c_c06_a_member_is_refused_with_owner_required_for_every_points_message() {
    for message in all_points_messages() {
        for mode in [Mode::Configured] {
            assert_eq!(
                admit(mode, Some(Role::Member), &message),
                Err(ErrorCode::OwnerRequired),
                "{message:?}"
            );
            assert_eq!(
                admit(mode, Some(Role::Owner), &message),
                Ok(()),
                "{message:?}"
            );
            assert_eq!(
                admit(mode, None, &message),
                Err(ErrorCode::PairingRequired),
                "{message:?}"
            );
        }
    }
}

#[test]
fn s4c_c06_the_point_keys_are_lock_keys_by_name() {
    for name in [
        "G28",
        "G30",
        "G54",
        "G55",
        "G56",
        "G57",
        "G58",
        "G59",
        "G92",
        "active-system",
    ] {
        let key: SettingKey = name.parse().unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(key.to_string(), name);
        assert_eq!(key.number(), None);
    }
    assert!("G53".parse::<SettingKey>().is_err());
    assert!("G54.1".parse::<SettingKey>().is_err());
    assert_eq!("$110".parse::<SettingKey>().unwrap().number(), Some(110));
}
