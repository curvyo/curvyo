//! Tests of the setup assistant's rule: golden rows per class, "I do not know", the cap, S4.

use super::*;
use crate::machine_shape::Axis;

fn shape(words: &[(&str, &str)]) -> MachineShape {
    let mut s = MachineShape::default();
    for (field, word) in words {
        assert!(s.set(field, word), "{field} {word}");
    }
    s
}

fn value(p: &Proposed, t: Target) -> Option<f64> {
    p.proposals.iter().find(|r| r.target == t).map(|r| r.value)
}

/// Rate and acceleration of X, Y, Z (a laser has none for Z) as the start values.
fn starts(p: &Proposed) -> Vec<(Target, f64)> {
    p.proposals.iter().map(|r| (r.target, r.value)).collect()
}

fn rate(a: Axis) -> Target {
    Target::MaxRate(a)
}
fn accel(a: Axis) -> Target {
    Target::Acceleration(a)
}

#[test]
fn s1b_c02_a_laser_belt_gantry_gets_the_belt_row() {
    let s = shape(&[
        ("kind", "diode"),
        ("drive_x", "belt"),
        ("drive_y", "belt"),
        ("kinematics", "gantry"),
    ]);
    let p = propose(Kind::Laser, s, &CurrentValues::default());
    assert_eq!(value(&p, rate(Axis::X)), Some(3000.0));
    assert_eq!(value(&p, accel(Axis::Y)), Some(250.0));
    assert_eq!(value(&p, rate(Axis::Z)), None, "a laser has no Z row");
    assert_eq!(p.class_line, "Safe values for a belt-driven gantry");
}

#[test]
fn s1b_c02_a_laser_moving_bed_and_a_lead_screw_get_their_rows() {
    let bed = shape(&[
        ("drive_x", "belt"),
        ("drive_y", "belt"),
        ("kinematics", "bed_y"),
    ]);
    let p = propose(Kind::Laser, bed, &CurrentValues::default());
    assert_eq!(value(&p, rate(Axis::X)), Some(3000.0));
    assert_eq!(value(&p, rate(Axis::Y)), Some(2000.0));
    assert_eq!(value(&p, accel(Axis::Y)), Some(100.0));
    let screw = shape(&[
        ("drive_x", "lead_screw"),
        ("drive_y", "ball_screw"),
        ("kinematics", "gantry"),
    ]);
    let p = propose(Kind::Laser, screw, &CurrentValues::default());
    assert_eq!(value(&p, rate(Axis::X)), Some(2000.0));
    assert_eq!(value(&p, accel(Axis::Y)), Some(150.0));
}

#[test]
fn s1b_c02_a_mill_gets_the_row_of_the_lower_of_its_drive_and_its_frame() {
    let light = [
        ("kind", "mill_light"),
        ("rigidity", "light"),
        ("drive_x", "belt"),
        ("drive_y", "belt"),
        ("drive_z", "ball_screw"),
        ("kinematics", "gantry"),
    ];
    let p = propose(Kind::Mill, shape(&light), &CurrentValues::default());
    // The demo of S1b-C15: light mill, belt X and Y, ball screw Z, gantry.
    assert_eq!(
        starts(&p),
        vec![
            (rate(Axis::X), 500.0),
            (rate(Axis::Y), 500.0),
            (rate(Axis::Z), 250.0),
            (accel(Axis::X), 20.0),
            (accel(Axis::Y), 20.0),
            (accel(Axis::Z), 10.0),
        ]
    );
    let medium = shape(&[
        ("rigidity", "medium"),
        ("drive_x", "lead_screw"),
        ("drive_y", "lead_screw"),
        ("drive_z", "lead_screw"),
        ("kinematics", "gantry"),
    ]);
    let p = propose(Kind::Mill, medium, &CurrentValues::default());
    assert_eq!(value(&p, rate(Axis::X)), Some(750.0));
    assert_eq!(value(&p, accel(Axis::Y)), Some(30.0));
    assert_eq!(value(&p, rate(Axis::Z)), Some(250.0));
    let rigid = shape(&[
        ("rigidity", "rigid"),
        ("drive_x", "ball_screw"),
        ("drive_y", "rack"),
        ("drive_z", "ball_screw"),
        ("kinematics", "gantry"),
    ]);
    let p = propose(Kind::Mill, rigid, &CurrentValues::default());
    assert_eq!(value(&p, rate(Axis::X)), Some(1500.0));
    assert_eq!(value(&p, accel(Axis::Y)), Some(50.0));
    assert_eq!(value(&p, rate(Axis::Z)), Some(500.0));
    assert_eq!(value(&p, accel(Axis::Z)), Some(20.0));
    assert_eq!(
        p,
        propose(
            Kind::Mill,
            shape(&[
                ("rigidity", "rigid"),
                ("drive_x", "ball_screw"),
                ("drive_y", "rack"),
                ("drive_z", "ball_screw"),
                ("kinematics", "gantry"),
            ]),
            &CurrentValues::default()
        ),
        "the same answers give the same rows"
    );
}

#[test]
fn s1b_c03_i_do_not_know_everywhere_takes_the_lowest_class_of_the_kind() {
    let unknown = shape(&[
        ("kind", "unknown"),
        ("rigidity", "unknown"),
        ("drive_x", "unknown"),
        ("drive_y", "unknown"),
        ("drive_z", "unknown"),
        ("kinematics", "unknown"),
        ("limit_switches", "unknown"),
    ]);
    let laser = propose(Kind::Laser, unknown, &CurrentValues::default());
    assert_eq!(value(&laser, rate(Axis::X)), Some(2000.0));
    assert_eq!(value(&laser, accel(Axis::X)), Some(100.0));
    let mill = propose(Kind::Mill, unknown, &CurrentValues::default());
    assert_eq!(value(&mill, rate(Axis::X)), Some(500.0));
    assert_eq!(value(&mill, accel(Axis::Z)), Some(10.0));
    assert_eq!(laser.proposals.len(), 4);
    assert_eq!(
        mill.proposals.len(),
        6,
        "no homing row on an unknown answer"
    );
}

#[test]
fn s1b_c03_nothing_answered_proposes_nothing() {
    let mut current = CurrentValues::default();
    current.insert(rate(Axis::X), 20_040.0);
    for kind in [Kind::Laser, Kind::Mill] {
        let p = propose(kind, MachineShape::default(), &current);
        assert!(p.proposals.is_empty() && p.notes.is_empty());
    }
}

/// Every combination of answers, each question also not answered or unknown.
fn every_shape() -> Vec<MachineShape> {
    let kinds = [
        "",
        "unknown",
        "diode",
        "co2",
        "mill_light",
        "mill_medium",
        "mill_heavy",
    ];
    let frames = ["", "unknown", "light", "medium", "rigid"];
    let drives = ["", "unknown", "belt", "lead_screw", "ball_screw", "rack"];
    let moves = ["", "unknown", "gantry", "corexy", "bed_x", "bed_y"];
    let limits = ["", "unknown", "yes", "no"];
    let mut all = Vec::new();
    for k in kinds {
        for f in frames {
            for x in drives {
                for y in drives {
                    for z in drives {
                        for m in moves {
                            for l in limits {
                                all.push(shape(&[
                                    ("kind", k),
                                    ("rigidity", f),
                                    ("drive_x", x),
                                    ("drive_y", y),
                                    ("drive_z", z),
                                    ("kinematics", m),
                                    ("limit_switches", l),
                                ]));
                            }
                        }
                    }
                }
            }
        }
    }
    all
}

#[test]
fn s1b_c04_no_proposal_exceeds_its_cap_and_each_is_a_start_value() {
    let starts_in_table: Vec<f64> = crate::CLASSES
        .iter()
        .flat_map(|r| [r.rate.start.get(), r.accel.start.get()])
        .chain([
            JUNCTION.start.get(),
            HOMING.seek.start.get(),
            HOMING.feed.start.get(),
            HOMING.pull_off.start.get(),
        ])
        .collect();
    let mut current = CurrentValues::default();
    current.insert(Target::JunctionDeviation, 0.01);
    for s in every_shape() {
        for kind in [Kind::Laser, Kind::Mill] {
            for p in propose(kind, s, &current).proposals {
                assert!(p.value <= p.cap, "{s:?} {p:?}");
                assert!(starts_in_table.contains(&p.value), "{s:?} {p:?}");
                assert_eq!(p.mark, Mark::Plain);
            }
        }
    }
}

#[test]
fn s1b_c05_a_value_above_the_cap_stays_and_is_shown_as_the_makers() {
    let s = shape(&[
        ("drive_x", "belt"),
        ("drive_y", "belt"),
        ("kinematics", "gantry"),
    ]);
    let mut current = CurrentValues::default();
    current.insert(rate(Axis::X), 20_040.0);
    current.insert(rate(Axis::Y), 12_000.0);
    let p = propose(Kind::Laser, s, &current);
    let x = p
        .proposals
        .iter()
        .find(|r| r.target == rate(Axis::X))
        .unwrap();
    assert_eq!((x.mark, x.value), (Mark::YourValue, 20_040.0));
    let y = p
        .proposals
        .iter()
        .find(|r| r.target == rate(Axis::Y))
        .unwrap();
    assert_eq!(
        (y.mark, y.value),
        (Mark::Plain, 3000.0),
        "the cap itself is not above it"
    );
}

#[test]
fn s1b_c06_a_proposal_higher_than_the_value_is_marked_and_an_equal_one_is_left_out() {
    let s = shape(&[
        ("drive_x", "belt"),
        ("drive_y", "belt"),
        ("kinematics", "gantry"),
    ]);
    let mut current = CurrentValues::default();
    current.insert(rate(Axis::X), 500.0);
    current.insert(rate(Axis::Y), 3000.0);
    current.insert(accel(Axis::X), 800.0);
    let p = propose(Kind::Laser, s, &current);
    let mark = |t| p.proposals.iter().find(|r| r.target == t).map(|r| r.mark);
    assert_eq!(mark(rate(Axis::X)), Some(Mark::Raise));
    assert_eq!(mark(rate(Axis::Y)), None, "already the proposal");
    assert_eq!(
        mark(accel(Axis::X)),
        Some(Mark::Plain),
        "lowering is an ordinary row"
    );
}

#[test]
fn s1b_c07_homing_rows_come_only_on_yes_and_only_the_three_feeds() {
    let mut current = CurrentValues::default();
    current.insert(Target::JunctionDeviation, 0.01);
    for s in every_shape() {
        for kind in [Kind::Laser, Kind::Mill] {
            let p = propose(kind, s, &current);
            let homing = p
                .proposals
                .iter()
                .filter(|r| matches!(r.target, Target::HomingFeeds(_)))
                .count();
            let yes = s.limit_switches == Some(Answer::Known(true));
            assert_eq!(homing, if yes && !s.is_empty() { 3 } else { 0 }, "{s:?}");
            if kind == Kind::Laser {
                assert!(p.proposals.iter().all(|r| r.target != rate(Axis::Z)));
            }
        }
    }
}

#[test]
fn s1b_c07_the_junction_deviation_is_proposed_only_where_the_controller_has_it() {
    let s = shape(&[("kind", "diode")]);
    let none = propose(Kind::Laser, s, &CurrentValues::default());
    assert!(
        none.proposals
            .iter()
            .all(|r| r.target != Target::JunctionDeviation)
    );
    let mut current = CurrentValues::default();
    current.insert(Target::JunctionDeviation, 0.01);
    let with = propose(Kind::Laser, s, &current);
    assert_eq!(value(&with, Target::JunctionDeviation), Some(0.005));
}

#[test]
fn s1b_c08_corexy_gives_x_and_y_the_same_and_a_moving_bed_the_lower_acceleration() {
    let s = shape(&[
        ("drive_x", "belt"),
        ("drive_y", "lead_screw"),
        ("kinematics", "corexy"),
    ]);
    let p = propose(Kind::Laser, s, &CurrentValues::default());
    assert_eq!(value(&p, rate(Axis::X)), value(&p, rate(Axis::Y)));
    assert_eq!(value(&p, accel(Axis::X)), value(&p, accel(Axis::Y)));
    assert_eq!(
        value(&p, accel(Axis::X)),
        Some(150.0),
        "the lower of the two"
    );
    assert_eq!(p.notes, vec![COREXY_NOTE], "the maker is told in words");
    let mill = shape(&[
        ("rigidity", "rigid"),
        ("drive_x", "ball_screw"),
        ("drive_y", "ball_screw"),
        ("kinematics", "bed_x"),
    ]);
    let p = propose(Kind::Mill, mill, &CurrentValues::default());
    assert_eq!(
        value(&p, accel(Axis::X)),
        Some(20.0),
        "the bed axis is gentler"
    );
    assert_eq!(value(&p, accel(Axis::Y)), Some(50.0));
    assert_eq!(value(&p, rate(Axis::X)), Some(1500.0));
}

#[test]
fn s1b_c02_the_machine_kind_does_not_change_the_numbers() {
    let a = shape(&[
        ("kind", "diode"),
        ("drive_x", "belt"),
        ("kinematics", "gantry"),
    ]);
    let b = shape(&[
        ("kind", "co2"),
        ("drive_x", "belt"),
        ("kinematics", "gantry"),
    ]);
    assert_eq!(
        propose(Kind::Laser, a, &CurrentValues::default()).proposals,
        propose(Kind::Laser, b, &CurrentValues::default()).proposals
    );
}
