//! The table of `keep_out::crossings` (S15-C4): touching, just outside, just inside, a rapid above,
//! a cut below, an unknown height, rotated footprints, arcs, zero-length moves.

use super::*;

fn p(x: f64, y: f64, z: f64) -> Xyz {
    Xyz::new(x, y, z).unwrap()
}

fn leg(kind: CrossKind, from: Xyz, to: Xyz) -> PathLeg {
    PathLeg {
        from,
        to,
        arc: None,
        kind,
    }
}

fn rect(top: Top) -> KeepOut {
    KeepOut {
        id: "c1".into(),
        name: "Clamp 1".into(),
        footprint: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]],
        top,
    }
}

fn diamond() -> KeepOut {
    KeepOut {
        footprint: vec![[5.0, 0.0], [10.0, 5.0], [5.0, 10.0], [0.0, 5.0]],
        ..rect(Top::Known(Level::new(20.0).unwrap()))
    }
}

fn known(z: f64) -> Top {
    Top::Known(Level::new(z).unwrap())
}

/// A tool of radius 0 (side 2 mm, above 5 mm), the default tolerance.
fn count(legs: &[PathLeg], keep: &[KeepOut]) -> usize {
    crossings(legs, keep, Clearance::for_tool(0.0), Tolerance::DEFAULT).len()
}

fn rapid_at(y: f64, z: f64) -> PathLeg {
    leg(CrossKind::Rapid, p(-20.0, y, z), p(30.0, y, z))
}

#[test]
fn a_rapid_above_the_top_plus_the_clearance_is_clear_and_below_it_is_flagged() {
    let k = [rect(known(20.0))];
    assert_eq!(count(&[rapid_at(5.0, 30.0)], &k), 0);
    assert_eq!(count(&[rapid_at(5.0, 24.0)], &k), 1);
    // Exactly the top plus the clearance is clear (the tolerance reads a float's noise as clear).
    assert_eq!(count(&[rapid_at(5.0, 25.0)], &k), 0);
    assert_eq!(count(&[rapid_at(5.0, 24.995)], &k), 0);
    assert_eq!(count(&[rapid_at(5.0, 24.98)], &k), 1);
}

#[test]
fn a_cut_below_the_top_is_a_cut_crossing_with_its_lowest_z() {
    let k = [rect(known(20.0))];
    let cut = leg(CrossKind::Cut, p(-20.0, 5.0, -3.0), p(30.0, 5.0, -3.0));
    let c = crossings(&[cut], &k, Clearance::for_tool(0.0), Tolerance::DEFAULT);
    assert_eq!(c.len(), 1);
    assert_eq!(
        (c[0].kind, c[0].leg, c[0].id.as_str()),
        (CrossKind::Cut, 0, "c1")
    );
    assert!((c[0].lowest_z.get() + 3.0).abs() < 1e-9);
}

#[test]
fn an_unknown_height_flags_any_entry_at_any_height() {
    let k = [rect(Top::Unknown)];
    assert_eq!(count(&[rapid_at(5.0, 1_000.0)], &k), 1);
    assert_eq!(
        count(&[rapid_at(50.0, 1_000.0)], &k),
        0,
        "off the footprint"
    );
}

#[test]
fn the_sides_touch_and_just_outside_and_just_inside_read_with_the_tolerance() {
    let k = [rect(known(20.0))];
    // Side 2 mm plus 0.01 mm: touching is in, 0.005 mm more is in, 0.02 mm more is out.
    assert_eq!(
        count(&[rapid_at(-2.0, 0.0)], &k),
        1,
        "touching the grown edge"
    );
    assert_eq!(
        count(&[rapid_at(-2.005, 0.0)], &k),
        1,
        "within the tolerance"
    );
    assert_eq!(count(&[rapid_at(-2.02, 0.0)], &k), 0, "just outside");
    assert_eq!(count(&[rapid_at(-1.9, 0.0)], &k), 1, "just inside");
    assert_eq!(
        count(&[rapid_at(0.0, 0.0)], &k),
        1,
        "along the footprint's own edge"
    );
    // The tool's radius grows the keep-out.
    let wide = crossings(
        &[rapid_at(-5.0, 0.0)],
        &k,
        Clearance::for_tool(3.5),
        Tolerance::DEFAULT,
    );
    assert_eq!(wide.len(), 1);
}

#[test]
fn a_move_ending_exactly_on_the_grown_edge_is_flagged_and_one_stopping_short_is_not() {
    let k = [rect(known(20.0))];
    let to_edge = leg(CrossKind::Cut, p(-20.0, 5.0, 0.0), p(-2.0, 5.0, 0.0));
    let short = leg(CrossKind::Cut, p(-20.0, 5.0, 0.0), p(-2.1, 5.0, 0.0));
    assert_eq!(count(&[to_edge], &k), 1);
    assert_eq!(count(&[short], &k), 0);
}

#[test]
fn zero_length_and_entirely_inside_moves() {
    let k = [rect(known(20.0))];
    let dot = |x: f64, y: f64, z: f64| leg(CrossKind::Cut, p(x, y, z), p(x, y, z));
    assert_eq!(count(&[dot(5.0, 5.0, -1.0)], &k), 1);
    assert_eq!(count(&[dot(50.0, 50.0, -1.0)], &k), 0);
    assert_eq!(count(&[dot(5.0, 5.0, 40.0)], &k), 0, "a point above");
    let inside = leg(CrossKind::Cut, p(2.0, 2.0, 0.0), p(8.0, 8.0, 0.0));
    assert_eq!(count(&[inside], &k), 1, "a move entirely inside");
}

#[test]
fn a_rotated_footprint_is_not_its_bounding_box() {
    let k = [diamond()];
    // The diamond's corner box would hold this leg; the diamond (grown 2 mm) does not.
    let corner = leg(CrossKind::Cut, p(0.0, 0.0, 0.0), p(1.0, 1.0, 0.0));
    assert_eq!(count(&[corner], &k), 0);
    let nearer = leg(CrossKind::Cut, p(0.0, 0.0, 0.0), p(2.0, 2.0, 0.0));
    assert_eq!(count(&[nearer], &k), 1);
}

#[test]
fn only_the_part_inside_counts_for_the_lowest_z() {
    let k = [rect(known(0.0))];
    // Descending from Z 30 at X -30 to Z -20 at X 40 along Y 5: inside X -2 to 12 it is at
    // Z 10 down to 0, so it is lower than 4.99 only at its end of that part.
    let down = leg(CrossKind::Rapid, p(-30.0, 5.0, 30.0), p(40.0, 5.0, -20.0));
    let c = crossings(&[down], &k, Clearance::for_tool(0.0), Tolerance::DEFAULT);
    assert_eq!(c.len(), 1);
    assert!(c[0].lowest_z.get().abs() < 0.05, "{:?}", c[0].lowest_z);
    // The same descent finishing before the footprint never goes lower than Z 10 inside it.
    let early = leg(CrossKind::Rapid, p(-30.0, 5.0, 30.0), p(-3.0, 5.0, -20.0));
    assert_eq!(count(&[early], &k), 0);
}

#[test]
fn arcs_are_checked_along_their_curve() {
    let k = [rect(known(20.0))];
    let arc = |centre: [f64; 2], from: (f64, f64), to: (f64, f64), z: f64| PathLeg {
        from: p(from.0, from.1, z),
        to: p(to.0, to.1, z),
        arc: Some(LegArc {
            centre,
            clockwise: false,
        }),
        kind: CrossKind::Cut,
    };
    // A full circle round the footprint's centre, radius 8, passes 0.93 mm from the corners.
    assert_eq!(
        count(&[arc([5.0, 5.0], (13.0, 5.0), (13.0, 5.0), 0.0)], &k),
        1
    );
    // A circle far away is clear, and a quarter turn that stays on the far side too.
    assert_eq!(
        count(&[arc([50.0, 50.0], (60.0, 50.0), (60.0, 50.0), 0.0)], &k),
        0
    );
    let far_quarter = arc([5.0, 5.0], (13.0, 5.0), (5.0, 13.0), 0.0);
    // The chord from (13, 5) to (5, 13) cuts the corner, the arc bulges out and stays 3 mm away
    // along the axes but passes 0.93 mm from the corner at 45 degrees: flagged.
    assert_eq!(count(&[far_quarter], &k), 1);
    let wide = arc([5.0, 5.0], (30.0, 5.0), (5.0, 30.0), 0.0);
    assert_eq!(
        count(&[wide], &k),
        0,
        "a radius of 25 passes the footprint at 15 mm"
    );
}

#[test]
fn a_footprint_of_fewer_than_three_corners_is_no_keep_out() {
    let mut k = rect(Top::Unknown);
    k.footprint.truncate(2);
    assert_eq!(count(&[rapid_at(5.0, 0.0)], &[k]), 0);
}

#[test]
fn every_crossing_names_its_leg_and_keep_out_in_order() {
    let mut second = rect(Top::Unknown);
    second.id = "c2".into();
    second.footprint = vec![[40.0, 0.0], [50.0, 0.0], [50.0, 10.0], [40.0, 10.0]];
    let long = |y: f64, z: f64| leg(CrossKind::Rapid, p(-20.0, y, z), p(60.0, y, z));
    let legs = [long(100.0, 0.0), long(5.0, 0.0), long(5.0, 100.0)];
    let c = crossings(
        &legs,
        &[rect(known(20.0)), second],
        Clearance::for_tool(0.0),
        Tolerance::DEFAULT,
    );
    let named: Vec<_> = c.iter().map(|c| (c.leg, c.id.as_str())).collect();
    // Leg 1 at Z 0 is under c1 and inside c2; leg 2 at Z 100 clears c1 but c2's height is unknown.
    assert_eq!(named, [(1, "c1"), (1, "c2"), (2, "c2")]);
}

#[test]
fn the_defaults_of_the_kinds() {
    assert_eq!(default_height("curvyo.laser/clamp"), Some(20.0));
    assert_eq!(default_height("clamp"), Some(20.0));
    assert_eq!(default_height("curvyo.laser/screw"), Some(8.0));
    assert_eq!(default_height("curvyo.laser/pin"), Some(0.0));
    assert_eq!(default_height("curvyo.laser/stop"), Some(10.0));
    assert_eq!(default_height("curvyo.laser/holder"), None);
    assert_eq!(default_height("curvyo.laser/engraved_grid"), None);
    assert_eq!(default_height("curvyo.laser/surprise"), None);
}

#[test]
fn the_units_refuse_what_is_not_a_number_or_is_negative() {
    assert!(Level::new(f64::NAN).is_none());
    assert!(Reach::new(-1.0).is_none());
    assert!(Tolerance::new(f64::INFINITY).is_none());
    assert!(Xyz::new(f64::NAN, 0.0, 0.0).is_none());
}
