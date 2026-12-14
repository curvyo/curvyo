#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::too_many_lines,
    clippy::unnecessary_wraps,
    missing_docs
)]
//! Acceptance tests of spec `3q0n` slice 1b (setup assistant) for `curvyo-library-core`:
//! S1b-C2 to C9 and C13 (the answers), rules S1 to S5. Written from the specification before the
//! implementation's own tests were read (playbook: tester). The attack is on the safety rules: for
//! every combination of answers and a range of current controller values.

use curvyo_library_core::{
    Answer, Axis, CLASSES, CurrentValues, Drive, HOMING, HomingFeed, JUNCTION, Kind, Kinematics,
    MachineKind, MachineShape, Mark, MillClass, Proposal, Proposed, Rigidity, TOLERANCE, Target,
    propose,
};

type Opt<T> = Option<Answer<T>>;

fn drives() -> Vec<Opt<Drive>> {
    vec![
        None,
        Some(Answer::Unknown),
        Some(Answer::Known(Drive::Belt)),
        Some(Answer::Known(Drive::LeadScrew)),
        Some(Answer::Known(Drive::BallScrew)),
        Some(Answer::Known(Drive::Rack)),
    ]
}

fn rigidities() -> Vec<Opt<Rigidity>> {
    vec![
        None,
        Some(Answer::Unknown),
        Some(Answer::Known(Rigidity::Light)),
        Some(Answer::Known(Rigidity::Medium)),
        Some(Answer::Known(Rigidity::Rigid)),
    ]
}

fn kinematics() -> Vec<Opt<Kinematics>> {
    vec![
        None,
        Some(Answer::Unknown),
        Some(Answer::Known(Kinematics::Gantry)),
        Some(Answer::Known(Kinematics::CoreXy)),
        Some(Answer::Known(Kinematics::MovingBed(Axis::X))),
        Some(Answer::Known(Kinematics::MovingBed(Axis::Y))),
        Some(Answer::Known(Kinematics::MovingBed(Axis::Z))),
    ]
}

fn limits() -> Vec<Opt<bool>> {
    vec![
        None,
        Some(Answer::Unknown),
        Some(Answer::Known(true)),
        Some(Answer::Known(false)),
    ]
}

fn kinds() -> Vec<Opt<MachineKind>> {
    // `propose` takes the kind as its own argument; the stored answer does not change the rows.
    vec![Some(Answer::Known(MachineKind::Mill(MillClass::Heavy)))]
}

/// Every combination of answers (fixed-size, 5 * 6^2 * 4 * 7 * 4 = 20 160 shapes).
fn all_shapes() -> Vec<MachineShape> {
    let mut v = Vec::new();
    for kind in kinds() {
        for rigidity in rigidities() {
            for drive_x in drives() {
                for drive_y in drives() {
                    for drive_z in drives()
                        .into_iter()
                        .filter(|d| !matches!(d, Some(Answer::Known(Drive::Belt | Drive::Rack))))
                    {
                        for kin in kinematics() {
                            for limit_switches in limits() {
                                v.push(MachineShape {
                                    kind,
                                    rigidity,
                                    drive_x,
                                    drive_y,
                                    drive_z,
                                    kinematics: kin,
                                    limit_switches,
                                });
                            }
                        }
                    }
                }
            }
        }
    }
    v
}

fn all_targets() -> Vec<Target> {
    let mut all = Vec::new();
    for a in [Axis::X, Axis::Y, Axis::Z] {
        all.push(Target::MaxRate(a));
        all.push(Target::Acceleration(a));
    }
    all.push(Target::JunctionDeviation);
    for f in [HomingFeed::Seek, HomingFeed::Feed, HomingFeed::PullOff] {
        all.push(Target::HomingFeeds(f));
    }
    all
}

/// The highest cap any class has for a target (used to scale "current" values).
fn scale(target: Target) -> f64 {
    match target {
        Target::MaxRate(_) => 12_000.0,
        Target::Acceleration(_) | Target::HomingFeeds(HomingFeed::Seek) => 1_000.0,
        Target::JunctionDeviation => 0.02,
        Target::HomingFeeds(HomingFeed::Feed) => 100.0,
        Target::HomingFeeds(HomingFeed::PullOff) => 5.0,
    }
}

/// Current-value scenarios: none, then fractions of the scale (including exactly at, just above
/// and far above the cap, zero, and tiny), then a deterministic mix per target.
fn currents() -> Vec<CurrentValues> {
    let fractions = [
        0.0, 0.0001, 0.01, 0.05, 0.1, 0.25, 0.5, 0.999, 1.0, 1.00001, 1.5, 100.0,
    ];
    let mut out = vec![CurrentValues::default()];
    for f in fractions {
        let mut c = CurrentValues::default();
        for t in all_targets() {
            c.insert(t, scale(t) * f);
        }
        out.push(c);
    }
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    for _ in 0..4 {
        let mut c = CurrentValues::default();
        for t in all_targets() {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let pick = (state >> 33) % (fractions.len() as u64 + 1);
            if (pick as usize) < fractions.len() {
                c.insert(t, scale(t) * fractions[pick as usize]);
            }
        }
        out.push(c);
    }
    out
}

fn axes_of(kind: Kind) -> &'static [Axis] {
    match kind {
        Kind::Laser => &[Axis::X, Axis::Y],
        Kind::Mill => &[Axis::X, Axis::Y, Axis::Z],
    }
}

fn by_target(p: &Proposed, t: Target) -> Option<Proposal> {
    p.proposals.iter().copied().find(|x| x.target == t)
}

fn value(shape: MachineShape, kind: Kind, t: Target) -> f64 {
    by_target(&propose(kind, shape, &CurrentValues::default()), t)
        .unwrap_or_else(|| panic!("no proposal for {t:?} on {shape:?}"))
        .value
}

// ---- S1b-C4, S1, S2, S3, S4: the safety rules over every combination ----------------------

#[test]
fn s1b_c04_s1_s2_s3_s4_every_combination_and_current_values_obey_the_rules() {
    let shapes = all_shapes();
    let currents = currents();
    let mut checked = 0u64;
    for kind in [Kind::Laser, Kind::Mill] {
        for shape in &shapes {
            for cur in &currents {
                let out = propose(kind, *shape, cur);
                let again = propose(kind, *shape, cur);
                assert_eq!(out, again, "deterministic");
                if shape.is_empty() {
                    assert!(out.proposals.is_empty(), "skip everything proposes nothing");
                }
                let mut seen = Vec::new();
                for p in &out.proposals {
                    checked += 1;
                    let ctx = format!(
                        "{kind:?} {shape:?} {:?} cur={:?}",
                        p.target,
                        cur.get(p.target)
                    );
                    assert!(!seen.contains(&p.target), "one row per target: {ctx}");
                    seen.push(p.target);
                    // S4 by target: only rate, acceleration, junction, homing feeds; axes of the kind.
                    match p.target {
                        Target::MaxRate(a) | Target::Acceleration(a) => {
                            assert!(axes_of(kind).contains(&a), "axis of the kind: {ctx}");
                        }
                        Target::JunctionDeviation => {
                            assert!(
                                cur.get(p.target).is_some(),
                                "$11 only where the controller has it: {ctx}"
                            );
                        }
                        Target::HomingFeeds(_) => {
                            assert_eq!(
                                shape.limit_switches,
                                Some(Answer::Known(true)),
                                "homing only on yes: {ctx}"
                            );
                        }
                    }
                    assert!(p.typical <= p.cap, "{ctx}");
                    assert!(p.value.is_finite() && p.value > 0.0, "{ctx}");
                    let now = cur.get(p.target);
                    match p.mark {
                        Mark::YourValue => {
                            let now = now.expect("your value needs a current value");
                            assert!(
                                now > p.cap + TOLERANCE,
                                "your value only above the cap: {ctx}"
                            );
                            assert_eq!(p.value, now, "the maker's value is left alone: {ctx}");
                        }
                        Mark::Plain | Mark::Raise => {
                            // S1b-C4: never above the cap; start at most half of typical.
                            assert!(p.value <= p.cap, "above cap: {ctx} value={}", p.value);
                            assert!(
                                p.value <= 0.5 * p.typical + 1e-9,
                                "start above 50% typical: {ctx}"
                            );
                            if let Some(now) = now {
                                assert!(
                                    now <= p.cap + TOLERANCE,
                                    "a value above the cap must not be proposed over: {ctx}"
                                );
                                assert!(
                                    (p.value - now).abs() > TOLERANCE,
                                    "a no-change row: {ctx}"
                                );
                                // S3: higher than the current value is marked; lower is plain.
                                if p.value > now {
                                    assert_eq!(p.mark, Mark::Raise, "unmarked raise: {ctx}");
                                } else {
                                    assert_eq!(p.mark, Mark::Plain, "{ctx}");
                                }
                            } else {
                                assert_eq!(p.mark, Mark::Plain, "{ctx}");
                            }
                        }
                    }
                }
                // Completeness: a controller value that differs and is within the cap always
                // gets a row, a value at the start none (permit; nothing silently skipped).
                for a in axes_of(kind).iter().filter(|_| !shape.is_empty()) {
                    assert!(
                        out.proposals
                            .iter()
                            .any(|p| p.target == Target::MaxRate(*a))
                            || cur.get(Target::MaxRate(*a)).is_some(),
                        "rate row for {a:?}"
                    );
                }
            }
        }
    }
    assert!(checked > 300_000, "the sweep covered {checked} proposals");
}

#[test]
fn s1b_c04_a_current_value_above_the_cap_is_never_proposed_over_or_stepped_to() {
    // S2 / S1b-C5 on every class: a value one unit above the cap stays, marked "your value".
    for kind in [Kind::Laser, Kind::Mill] {
        for shape in all_shapes().into_iter().step_by(37) {
            if shape.is_empty() {
                continue;
            }
            let base = propose(kind, shape, &CurrentValues::default());
            for p in &base.proposals {
                let mut cur = CurrentValues::default();
                cur.insert(p.target, p.cap + 1.0);
                let out = propose(kind, shape, &cur);
                let q = by_target(&out, p.target).expect("still shown");
                assert_eq!(q.mark, Mark::YourValue);
                assert_eq!(q.value, p.cap + 1.0);
            }
        }
    }
}

#[test]
fn s1b_c06_s3_a_lower_current_value_is_a_marked_raise_and_a_higher_one_a_plain_lowering() {
    let shape = MachineShape {
        drive_x: Some(Answer::Known(Drive::Belt)),
        drive_y: Some(Answer::Known(Drive::Belt)),
        kinematics: Some(Answer::Known(Kinematics::Gantry)),
        ..MachineShape::default()
    };
    let mut cur = CurrentValues::default();
    cur.insert(Target::Acceleration(Axis::X), 100.0); // start is 250
    cur.insert(Target::Acceleration(Axis::Y), 900.0); // start is 250, cap 1000
    cur.insert(Target::MaxRate(Axis::X), 3000.0); // equal: no row
    let out = propose(Kind::Laser, shape, &cur);
    let ax = by_target(&out, Target::Acceleration(Axis::X)).unwrap();
    assert_eq!((ax.value, ax.mark), (250.0, Mark::Raise));
    let ay = by_target(&out, Target::Acceleration(Axis::Y)).unwrap();
    assert_eq!((ay.value, ay.mark), (250.0, Mark::Plain));
    assert!(by_target(&out, Target::MaxRate(Axis::X)).is_none());
    // within the tolerance counts as equal
    let mut near = CurrentValues::default();
    near.insert(Target::MaxRate(Axis::X), 3000.0 + TOLERANCE * 0.9);
    assert!(
        by_target(
            &propose(Kind::Laser, shape, &near),
            Target::MaxRate(Axis::X)
        )
        .is_none()
    );
}

// ---- S1b-C3: I do not know / skipped ------------------------------------------------------

fn all_unknown() -> MachineShape {
    MachineShape {
        kind: Some(Answer::Unknown),
        rigidity: Some(Answer::Unknown),
        drive_x: Some(Answer::Unknown),
        drive_y: Some(Answer::Unknown),
        drive_z: Some(Answer::Unknown),
        kinematics: Some(Answer::Unknown),
        limit_switches: Some(Answer::Unknown),
    }
}

#[test]
fn s1b_c03_skipped_everything_proposes_nothing_and_all_unknown_is_the_lowest_class() {
    for kind in [Kind::Laser, Kind::Mill] {
        for cur in currents() {
            assert_eq!(
                propose(kind, MachineShape::default(), &cur),
                Proposed::default()
            );
        }
    }
    // Lowest class of the kind, from the spec table.
    let laser = propose(Kind::Laser, all_unknown(), &CurrentValues::default());
    for a in [Axis::X, Axis::Y] {
        assert_eq!(by_target(&laser, Target::MaxRate(a)).unwrap().value, 2000.0);
        assert_eq!(
            by_target(&laser, Target::Acceleration(a)).unwrap().value,
            100.0
        );
    }
    assert!(by_target(&laser, Target::MaxRate(Axis::Z)).is_none());
    let mill = propose(Kind::Mill, all_unknown(), &CurrentValues::default());
    for a in [Axis::X, Axis::Y] {
        assert_eq!(by_target(&mill, Target::MaxRate(a)).unwrap().value, 500.0);
        assert_eq!(
            by_target(&mill, Target::Acceleration(a)).unwrap().value,
            20.0
        );
    }
    assert_eq!(
        by_target(&mill, Target::MaxRate(Axis::Z)).unwrap().value,
        250.0
    );
    assert_eq!(
        by_target(&mill, Target::Acceleration(Axis::Z))
            .unwrap()
            .value,
        10.0
    );
    // No homing on "I do not know"; no junction without a read.
    for out in [&laser, &mill] {
        assert!(
            out.proposals
                .iter()
                .all(|p| matches!(p.target, Target::MaxRate(_) | Target::Acceleration(_)))
        );
    }
}

#[test]
fn s1b_c03_s3_no_answer_combination_goes_below_the_lowest_class() {
    for kind in [Kind::Laser, Kind::Mill] {
        let floor = propose(kind, all_unknown(), &CurrentValues::default());
        for shape in all_shapes().into_iter().filter(|s| !s.is_empty()) {
            let out = propose(kind, shape, &CurrentValues::default());
            for p in &out.proposals {
                if let Some(f) = by_target(&floor, p.target) {
                    assert!(
                        p.value >= f.value,
                        "{kind:?} {shape:?} {:?}: {} < floor {}",
                        p.target,
                        p.value,
                        f.value
                    );
                }
            }
        }
    }
}

// ---- S1b-C7: homing ------------------------------------------------------------------------

#[test]
fn s1b_c07_homing_rows_only_on_yes_and_only_the_three_feeds() {
    for kind in [Kind::Laser, Kind::Mill] {
        for lim in limits() {
            let shape = MachineShape {
                limit_switches: lim,
                drive_x: Some(Answer::Known(Drive::Belt)),
                ..MachineShape::default()
            };
            let out = propose(kind, shape, &CurrentValues::default());
            let homing: Vec<_> = out
                .proposals
                .iter()
                .filter(|p| matches!(p.target, Target::HomingFeeds(_)))
                .collect();
            if lim == Some(Answer::Known(true)) {
                assert_eq!(homing.len(), 3);
                let v = |f| by_target(&out, Target::HomingFeeds(f)).unwrap().value;
                assert_eq!(v(HomingFeed::Seek), HOMING.seek.start.get());
                assert_eq!(v(HomingFeed::Feed), HOMING.feed.start.get());
                assert_eq!(v(HomingFeed::PullOff), HOMING.pull_off.start.get());
            } else {
                assert!(homing.is_empty(), "{lim:?}");
            }
        }
    }
}

#[test]
fn s1b_c07_s4_the_target_type_has_no_variant_for_steps_travel_direction_homing_laser_or_power() {
    // An exhaustive match without a wildcard: a new variant breaks this test's build.
    for t in all_targets() {
        match t {
            Target::MaxRate(_)
            | Target::Acceleration(_)
            | Target::JunctionDeviation
            | Target::HomingFeeds(HomingFeed::Seek | HomingFeed::Feed | HomingFeed::PullOff) => {}
        }
    }
    // Junction deviation: only where the controller has it, and bounded by its table.
    let shape = MachineShape {
        drive_x: Some(Answer::Known(Drive::Belt)),
        ..MachineShape::default()
    };
    assert!(
        by_target(
            &propose(Kind::Mill, shape, &CurrentValues::default()),
            Target::JunctionDeviation
        )
        .is_none()
    );
    let mut cur = CurrentValues::default();
    cur.insert(Target::JunctionDeviation, 0.01);
    let p = by_target(&propose(Kind::Mill, shape, &cur), Target::JunctionDeviation).unwrap();
    assert_eq!((p.value, p.mark), (JUNCTION.start.get(), Mark::Plain));
    assert_eq!(p.value, 0.005);
    cur.insert(Target::JunctionDeviation, 0.003);
    assert_eq!(
        by_target(&propose(Kind::Mill, shape, &cur), Target::JunctionDeviation)
            .unwrap()
            .mark,
        Mark::Raise
    );
    cur.insert(Target::JunctionDeviation, 0.05);
    assert_eq!(
        by_target(&propose(Kind::Mill, shape, &cur), Target::JunctionDeviation)
            .unwrap()
            .mark,
        Mark::YourValue
    );
}

// ---- S1b-C8 and the golden table of S1b-C9 --------------------------------------------------

fn shape(
    rigidity: Opt<Rigidity>,
    dx: Opt<Drive>,
    dy: Opt<Drive>,
    dz: Opt<Drive>,
    k: Opt<Kinematics>,
) -> MachineShape {
    MachineShape {
        rigidity,
        drive_x: dx,
        drive_y: dy,
        drive_z: dz,
        kinematics: k,
        ..MachineShape::default()
    }
}

fn k(d: Drive) -> Opt<Drive> {
    Some(Answer::Known(d))
}

fn rate_accel(s: MachineShape, kind: Kind, a: Axis) -> (f64, f64) {
    (
        value(s, kind, Target::MaxRate(a)),
        value(s, kind, Target::Acceleration(a)),
    )
}

#[test]
fn s1b_c09_golden_start_values_per_class_from_the_spec_table() {
    let gantry = Some(Answer::Known(Kinematics::Gantry));
    // Laser, belt gantry
    let s = shape(None, k(Drive::Belt), k(Drive::Belt), None, gantry);
    assert_eq!(rate_accel(s, Kind::Laser, Axis::X), (3000.0, 250.0));
    assert_eq!(rate_accel(s, Kind::Laser, Axis::Y), (3000.0, 250.0));
    // Laser, lead screw
    let s = shape(None, k(Drive::LeadScrew), k(Drive::LeadScrew), None, gantry);
    assert_eq!(rate_accel(s, Kind::Laser, Axis::X), (2000.0, 150.0));
    // Laser, moving bed (bed Y): bed axis lowest, the other keeps its drive's class
    let bed = Some(Answer::Known(Kinematics::MovingBed(Axis::Y)));
    let s = shape(None, k(Drive::Belt), k(Drive::Belt), None, bed);
    assert_eq!(rate_accel(s, Kind::Laser, Axis::Y), (2000.0, 100.0));
    assert_eq!(rate_accel(s, Kind::Laser, Axis::X), (3000.0, 250.0));
    // Mill light belt, Z lead screw
    let light = Some(Answer::Known(Rigidity::Light));
    let s = shape(
        light,
        k(Drive::Belt),
        k(Drive::Belt),
        k(Drive::LeadScrew),
        gantry,
    );
    assert_eq!(rate_accel(s, Kind::Mill, Axis::X), (500.0, 20.0));
    assert_eq!(rate_accel(s, Kind::Mill, Axis::Z), (250.0, 10.0));
    // Mill medium lead screw
    let med = Some(Answer::Known(Rigidity::Medium));
    let s = shape(
        med,
        k(Drive::LeadScrew),
        k(Drive::LeadScrew),
        k(Drive::LeadScrew),
        gantry,
    );
    assert_eq!(rate_accel(s, Kind::Mill, Axis::Y), (750.0, 30.0));
    assert_eq!(rate_accel(s, Kind::Mill, Axis::Z), (250.0, 10.0));
    // Mill rigid ball screw / rack; Z ball screw rigid
    let rigid = Some(Answer::Known(Rigidity::Rigid));
    let s = shape(
        rigid,
        k(Drive::BallScrew),
        k(Drive::Rack),
        k(Drive::BallScrew),
        gantry,
    );
    assert_eq!(rate_accel(s, Kind::Mill, Axis::X), (1500.0, 50.0));
    assert_eq!(rate_accel(s, Kind::Mill, Axis::Y), (1500.0, 50.0));
    assert_eq!(rate_accel(s, Kind::Mill, Axis::Z), (500.0, 20.0));
    // "A drive belt on a mill counts as light whatever the rigidity answer."
    let s = shape(
        rigid,
        k(Drive::Belt),
        k(Drive::Belt),
        k(Drive::BallScrew),
        gantry,
    );
    assert_eq!(rate_accel(s, Kind::Mill, Axis::X), (500.0, 20.0));
    // Rigid answer with a lead screw is not above medium; medium frame with ball screw not above medium.
    let s = shape(
        rigid,
        k(Drive::LeadScrew),
        k(Drive::LeadScrew),
        None,
        gantry,
    );
    assert_eq!(rate_accel(s, Kind::Mill, Axis::X), (750.0, 30.0));
    let s = shape(med, k(Drive::BallScrew), k(Drive::BallScrew), None, gantry);
    assert_eq!(rate_accel(s, Kind::Mill, Axis::X), (750.0, 30.0));
    // Z ball screw on a non-rigid frame is not the rigid Z class.
    let s = shape(
        med,
        k(Drive::LeadScrew),
        k(Drive::LeadScrew),
        k(Drive::BallScrew),
        gantry,
    );
    assert_eq!(rate_accel(s, Kind::Mill, Axis::Z), (250.0, 10.0));
}

#[test]
fn s1b_c09_the_class_table_numbers_are_the_specs_and_ordered() {
    // typical and cap per class as printed in the spec table (rate, accel).
    let spec: [(f64, f64, f64, f64, f64, f64); 8] = [
        (2000.0, 4000.0, 8000.0, 100.0, 250.0, 500.0), // laser moving bed
        (2000.0, 4000.0, 8000.0, 150.0, 300.0, 600.0), // laser lead screw
        (3000.0, 6000.0, 12000.0, 250.0, 500.0, 1000.0), // laser belt
        (500.0, 1000.0, 2000.0, 20.0, 40.0, 80.0),     // mill xy light
        (750.0, 1500.0, 3000.0, 30.0, 60.0, 120.0),    // mill xy medium
        (1500.0, 3000.0, 6000.0, 50.0, 100.0, 200.0),  // mill xy rigid
        (250.0, 500.0, 1000.0, 10.0, 20.0, 40.0),      // mill z light
        (500.0, 1000.0, 2000.0, 20.0, 40.0, 80.0),     // mill z rigid
    ];
    let mut got: Vec<_> = CLASSES
        .iter()
        .map(|r| {
            assert!(!r.why.trim().is_empty(), "{:?} cites no reason", r.class);
            let (rt, at) = (r.rate, r.accel);
            assert!(rt.start.get() <= 0.5 * rt.typical.get() && rt.typical.get() <= rt.cap.get());
            assert!(at.start.get() <= 0.5 * at.typical.get() && at.typical.get() <= at.cap.get());
            (
                rt.start.get(),
                rt.typical.get(),
                rt.cap.get(),
                at.start.get(),
                at.typical.get(),
                at.cap.get(),
            )
        })
        .collect();
    got.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mut want = spec.to_vec();
    want.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(got, want);
    // junction 0.005 / 0.01 / 0.02
    assert_eq!(
        (
            JUNCTION.start.get(),
            JUNCTION.typical.get(),
            JUNCTION.cap.get()
        ),
        (0.005, 0.01, 0.02)
    );
    // homing (reviewed with the table): start at most half of typical, typical at most cap, non-empty why.
    assert_ne!(HOMING.why, "");
    assert!(
        HOMING.seek.start.get() <= 0.5 * HOMING.seek.typical.get()
            && HOMING.seek.typical <= HOMING.seek.cap
    );
    assert!(
        HOMING.feed.start.get() <= 0.5 * HOMING.feed.typical.get()
            && HOMING.feed.typical <= HOMING.feed.cap
    );
    assert!(
        HOMING.pull_off.start.get() <= 0.5 * HOMING.pull_off.typical.get()
            && HOMING.pull_off.typical <= HOMING.pull_off.cap
    );
    // seek never faster than the slowest axis start
    let slowest = CLASSES
        .iter()
        .map(|r| r.rate.start.get())
        .fold(f64::MAX, f64::min);
    assert!(HOMING.seek.start.get() <= slowest);
}

#[test]
fn s1b_c08_corexy_gives_x_and_y_the_same_value_and_a_note_in_words() {
    let corexy = Some(Answer::Known(Kinematics::CoreXy));
    for kind in [Kind::Laser, Kind::Mill] {
        for dx in drives() {
            for dy in drives() {
                for rig in rigidities() {
                    let s = shape(rig, dx, dy, k(Drive::BallScrew), corexy);
                    let out = propose(kind, s, &CurrentValues::default());
                    assert!(
                        out.notes.iter().any(|n| n.contains("CoreXY")),
                        "says so in words"
                    );
                    let g = |t| by_target(&out, t).unwrap().value;
                    assert_eq!(g(Target::MaxRate(Axis::X)), g(Target::MaxRate(Axis::Y)));
                    assert_eq!(
                        g(Target::Acceleration(Axis::X)),
                        g(Target::Acceleration(Axis::Y))
                    );
                    // and no higher than either axis would get alone as a gantry
                    let gantry = MachineShape {
                        kinematics: Some(Answer::Known(Kinematics::Gantry)),
                        ..s
                    };
                    let alone = propose(kind, gantry, &CurrentValues::default());
                    for a in [Axis::X, Axis::Y] {
                        assert!(
                            g(Target::MaxRate(a))
                                <= by_target(&alone, Target::MaxRate(Axis::X))
                                    .unwrap()
                                    .value
                                    .min(
                                        by_target(&alone, Target::MaxRate(Axis::Y)).unwrap().value
                                    )
                        );
                    }
                }
            }
        }
    }
    // other kinematics: no CoreXY note
    let g = shape(
        None,
        k(Drive::Belt),
        k(Drive::Belt),
        None,
        Some(Answer::Known(Kinematics::Gantry)),
    );
    assert_eq!(
        propose(Kind::Laser, g, &CurrentValues::default())
            .notes
            .len(),
        0
    );
}

#[test]
fn s1b_c08_a_moving_bed_axis_gets_the_lower_acceleration_than_the_other_axis() {
    for (kind, rig) in [
        (Kind::Laser, None),
        (Kind::Mill, Some(Answer::Known(Rigidity::Rigid))),
    ] {
        for bed_axis in [Axis::X, Axis::Y] {
            let other = if bed_axis == Axis::X {
                Axis::Y
            } else {
                Axis::X
            };
            let s = shape(
                rig,
                k(Drive::BallScrew),
                k(Drive::BallScrew),
                k(Drive::BallScrew),
                Some(Answer::Known(Kinematics::MovingBed(bed_axis))),
            );
            let bed = value(s, kind, Target::Acceleration(bed_axis));
            let rest = value(s, kind, Target::Acceleration(other));
            assert!(bed < rest, "{kind:?} bed {bed_axis:?}: {bed} !< {rest}");
        }
    }
}

// ---- S1b-C13: answers round trip in the record's spelling ------------------------------------

#[test]
fn s1b_c13_the_answers_round_trip_through_their_stored_words() {
    let mut s = MachineShape::default();
    assert!(s.is_empty());
    assert!(
        s.set("kind", "mill_light") && s.set("rigidity", "unknown") && s.set("drive_x", "belt")
    );
    assert!(
        s.set("drive_y", "rack")
            && s.set("drive_z", "ball_screw")
            && s.set("limit_switches", "unknown")
    );
    assert!(!s.is_empty());
    let text = serde_json::to_string(&s).unwrap();
    let back: MachineShape = serde_json::from_str(&text).unwrap();
    assert_eq!(back, s);
    assert_eq!(serde_json::to_string(&back).unwrap(), text);
    // a skipped question is left out of the text
    assert!(!text.contains("kinematics"));
    // an unknown word or field is refused, nothing changes
    let mut t = s;
    assert!(!t.set("drive_x", "magic"));
    assert!(!t.set("steps_per_mm", "80"));
    assert_eq!(t, s);
    assert!(serde_json::from_str::<MachineShape>(r#"{"drive_x":"magic"}"#).is_err());
    assert!(serde_json::from_str::<MachineShape>(r#"{"steps":"80"}"#).is_err());
    // every moving-bed axis and kinematics word survives
    for word in ["gantry", "corexy", "bed_x", "bed_y", "unknown"] {
        let mut m = MachineShape::default();
        if m.set("kinematics", word) {
            let j = serde_json::to_string(&m).unwrap();
            assert_eq!(serde_json::from_str::<MachineShape>(&j).unwrap(), m);
        }
    }
    // an empty object is the empty shape
    assert!(
        serde_json::from_str::<MachineShape>("{}")
            .unwrap()
            .is_empty()
    );
}
