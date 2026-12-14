#![allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::too_many_lines,
    clippy::doc_markdown,
    missing_docs
)]
//! Acceptance tests of spec `3q0n` slice 11 (S11-C4, C6) for the mill's air move legs, written from
//! the specification and ADR p4a3 before the implementation's tests were read (playbook: tester).
//! The attack: a mark never leaves the travel, never lowers Z, never exceeds the commanded length,
//! and a hostile length gives no legs.

use curvyo_connector_core::{Feed, MarkAxis, MarkError, Millimetres, TravelBox, mill_legs};

fn travel() -> TravelBox {
    TravelBox::new([300.0, 200.0], [false, false]).with_z(60.0)
}

#[test]
fn s11_c4_every_leg_is_inside_the_travel_and_z_never_goes_down() {
    let t = travel();
    let top = Some(Millimetres(0.0));
    let mut made = 0;
    for axis in [MarkAxis::X, MarkAxis::Y, MarkAxis::Z] {
        for len in [
            0.001, 1.0, 10.0, 59.0, 100.0, 199.9, 299.9, 300.0, 300.002, 1e6,
        ] {
            for start in [
                [-300.0, -200.0, -60.0],
                [-250.0, -100.0, -20.0],
                [-1.0, -1.0, 0.0],
            ] {
                let r = mill_legs(start, axis, Millimetres(len), Some(&t), top, Feed(500.0));
                match r {
                    Ok(legs) => {
                        made += 1;
                        let mut at = start;
                        for leg in &legs {
                            let to = leg.target(at);
                            assert!(to[0] >= t.min[0] - 0.0011 && to[0] <= t.max[0] + 0.0011);
                            assert!(to[1] >= t.min[1] - 0.0011 && to[1] <= t.max[1] + 0.0011);
                            let z = t.z.unwrap();
                            assert!(to[2] >= z[0] - 0.0011 && to[2] <= z[1] + 0.0011, "Z {to:?}");
                            assert!(to[2] >= at[2] - 1e-9, "a leg lowers Z: {at:?} -> {to:?}");
                            at = to;
                        }
                        let i = match axis {
                            MarkAxis::X => 0,
                            MarkAxis::Y => 1,
                            MarkAxis::Z => 2,
                        };
                        assert!((at[i] - start[i] - len).abs() < 1e-6, "{axis:?} {len}");
                    }
                    Err(MarkError::OutsideTravel { .. }) => {}
                    Err(e) => panic!("{e:?}"),
                }
            }
        }
    }
    assert!(made > 10);
}

#[test]
fn s11_c6_outside_the_travel_is_refused_with_the_number() {
    let e = mill_legs(
        [-50.0, -100.0, -20.0],
        MarkAxis::X,
        Millimetres(100.0),
        Some(&travel()),
        None,
        Feed(500.0),
    )
    .unwrap_err();
    let text = e.to_string();
    assert!(text.contains("50.000"), "{text}");
    assert!(text.contains("300"), "{text}");
}

#[test]
fn s11_c6_hostile_length_gives_no_legs() {
    for len in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            mill_legs(
                [0.0; 3],
                MarkAxis::X,
                Millimetres(len),
                None,
                None,
                Feed(500.0)
            ),
            Err(MarkError::NotALength),
            "{len}"
        );
    }
    // Nonsense start positions never panic.
    for start in [[f64::NAN; 3], [f64::INFINITY; 3], [f64::MAX; 3]] {
        let _ = mill_legs(
            start,
            MarkAxis::X,
            Millimetres(10.0),
            Some(&travel()),
            Some(Millimetres(0.0)),
            Feed(500.0),
        );
    }
}

#[test]
fn s11_c4_z_top_only_when_given_and_never_for_a_z_mark() {
    let start = [-100.0, -100.0, -30.0];
    let with = mill_legs(
        start,
        MarkAxis::X,
        Millimetres(50.0),
        Some(&travel()),
        Some(Millimetres(-1.0)),
        Feed(500.0),
    )
    .unwrap();
    assert_eq!(with.len(), 2);
    assert_eq!(
        (with[0].x, with[0].y, with[0].z),
        (None, None, Some(Millimetres(-1.0)))
    );
    let without = mill_legs(
        start,
        MarkAxis::X,
        Millimetres(50.0),
        None,
        None,
        Feed(500.0),
    )
    .unwrap();
    assert_eq!(without.len(), 1);
    let z = mill_legs(
        start,
        MarkAxis::Z,
        Millimetres(10.0),
        Some(&travel()),
        Some(Millimetres(-1.0)),
        Feed(500.0),
    )
    .unwrap();
    assert_eq!(z.len(), 1);
    assert!(z[0].x.is_none() && z[0].y.is_none());
}
