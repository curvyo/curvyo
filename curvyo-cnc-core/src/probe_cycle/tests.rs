//! Table tests of the cycles: the geometry of each kind against a scripted world, and every
//! failure at every step (S16-C4 to C7, C9 to C11).

use super::*;
use crate::keep_out::{KeepOut, Top};

fn mm(v: f64) -> Mm {
    Mm::new(v).unwrap()
}

fn pt(x: f64, y: f64, z: f64) -> Point {
    [mm(x), mm(y), mm(z)]
}

fn params(tip: Option<f64>) -> Params {
    Params {
        tip_radius: tip.map(mm),
        max_travel: mm(20.0),
        feed: mm(100.0),
        tolerance: mm(DEFAULT_TOLERANCE_MM),
        plate: mm(15.0),
        limits: None,
    }
}

/// A scripted world: where a probe moving from `from` along `axis`/`sign` touches, if it does.
type World = Box<dyn Fn(Point, ProbeAxis, Sign, f64) -> Option<Point>>;

/// A wall at `at` on `axis` that is touched when the tip's centre reaches `at` going `sign`.
fn wall(axis: ProbeAxis, sign: Sign, at: f64) -> World {
    Box::new(move |from, a, s, travel| {
        if a != axis || s != sign {
            return None;
        }
        let here = from[a.index()].get();
        let d = (at - here) * sign.factor();
        (0.0..=travel + 1e-9).contains(&d).then(|| {
            let mut p = from;
            p[a.index()] = mm(at);
            p
        })
    })
}

/// Walls of a hole of radius `r` around `(cx, cy)`: the tip's centre touches at `r - tip`.
fn hole(cx: f64, cy: f64, r: f64, tip: f64) -> World {
    let reach = r - tip;
    Box::new(move |from, a, s, travel| {
        let c = [cx, cy][a.index()];
        let at = c + s.factor() * reach;
        let d = (at - from[a.index()].get()) * s.factor();
        (a != ProbeAxis::Z && (0.0..=travel + 1e-9).contains(&d)).then(|| {
            let mut p = from;
            p[a.index()] = mm(at);
            p
        })
    })
}

fn all(worlds: Vec<World>) -> World {
    Box::new(move |from, a, s, t| worlds.iter().find_map(|w| w(from, a, s, t)))
}

/// Runs `cycle` against `world`; `end` injects a failure at that event number (0 based).
fn drive(
    cycle: &mut Cycle,
    world: &World,
    end: Option<&(usize, EndCause)>,
) -> (Vec<CycleAction>, usize) {
    let mut seen = Vec::new();
    let mut n = 0usize;
    let mut event = CycleEvent::Press;
    loop {
        if let Some((at, cause)) = end
            && *at == n
        {
            event = CycleEvent::Ended(cause.clone());
        }
        n += 1;
        let actions = cycle.step(event.clone());
        let pos = cycle.position();
        let mut next = None;
        for a in &actions {
            match a {
                CycleAction::Probe(leg) => {
                    next = Some(
                        match world(pos, leg.axis, leg.direction, leg.max_travel.get()) {
                            Some(p) => CycleEvent::Contact(p),
                            None => CycleEvent::Ended(EndCause::NoContact("ALARM:5".to_owned())),
                        },
                    );
                }
                CycleAction::Retract(r) => next = Some(CycleEvent::Moved(r.to)),
                _ => {}
            }
        }
        seen.extend(actions);
        if cycle.over() {
            return (seen, n);
        }
        event = next.unwrap_or(CycleEvent::Press);
        assert!(n < 100, "the cycle does not end");
    }
}

fn offer(actions: &[CycleAction]) -> &Offer {
    actions
        .iter()
        .find_map(|a| match a {
            CycleAction::Offer(o) => Some(o),
            _ => None,
        })
        .expect("an offer")
}

fn near(a: Mm, b: f64) {
    assert!((a.get() - b).abs() < 1e-9, "{} vs {b}", a.get());
}

#[test]
fn s16_c06_edge_zero_golden_table_over_four_directions() {
    // (axis, sign, wall where the ball's centre stops, radius, expected zero)
    let table = [
        (ProbeAxis::X, Sign::Plus, 12.5, 1.5, 14.0),
        (ProbeAxis::X, Sign::Minus, 12.5, 1.5, 11.0),
        (ProbeAxis::Y, Sign::Plus, -3.0, 2.0, -1.0),
        (ProbeAxis::Y, Sign::Minus, -3.0, 2.0, -5.0),
    ];
    for (axis, sign, at, r, expected) in table {
        let start = if sign == Sign::Plus {
            at - 10.0
        } else {
            at + 10.0
        };
        let mut p = [0.0, 0.0, -5.0];
        p[axis.index()] = start;
        let mut c = Cycle::start(
            CycleKind::Edge { axis, sign },
            params(Some(r)),
            pt(p[0], p[1], p[2]),
        )
        .unwrap();
        let (actions, _) = drive(&mut c, &wall(axis, sign, at), None);
        let o = offer(&actions);
        assert_eq!(o.zeros.len(), 1);
        near(o.zeros[0].at, expected);
        assert_eq!(o.zeros[0].axis, axis);
        assert_eq!(o.contacts.len(), 1);
        assert!(o.contacts[0].first.is_some());
        near(o.repeatability, DEFAULT_TOLERANCE_MM);
    }
}

#[test]
fn s16_c06_a_touch_is_fast_then_back_one_mm_then_slow_at_twenty_percent() {
    let mut c = Cycle::start(
        CycleKind::Edge {
            axis: ProbeAxis::X,
            sign: Sign::Plus,
        },
        params(Some(1.0)),
        pt(0.0, 0.0, 0.0),
    )
    .unwrap();
    let (actions, _) = drive(&mut c, &wall(ProbeAxis::X, Sign::Plus, 12.0), None);
    let probes: Vec<_> = actions
        .iter()
        .filter_map(|a| match a {
            CycleAction::Probe(l) => Some(*l),
            _ => None,
        })
        .collect();
    assert_eq!(probes.len(), 2);
    near(probes[0].feed, 100.0);
    near(probes[0].max_travel, 20.0);
    near(probes[1].feed, 20.0);
    near(probes[1].max_travel, SLOW_TRAVEL_MM);
    let moves: Vec<_> = actions
        .iter()
        .filter_map(|a| match a {
            CycleAction::Retract(r) => Some(r.to),
            _ => None,
        })
        .collect();
    near(moves[0][0], 11.0);
    near(moves[1][0], 11.0);
}

#[test]
fn s16_c06_two_contacts_that_disagree_are_discarded_with_both_numbers() {
    let mut c = Cycle::start(
        CycleKind::Edge {
            axis: ProbeAxis::X,
            sign: Sign::Plus,
        },
        params(Some(1.0)),
        pt(0.0, 0.0, 0.0),
    )
    .unwrap();
    assert_eq!(c.step(CycleEvent::Press).len(), 1);
    c.step(CycleEvent::Contact(pt(12.0, 0.0, 0.0)));
    c.step(CycleEvent::Moved(pt(11.0, 0.0, 0.0)));
    let out = c.step(CycleEvent::Contact(pt(12.12, 0.0, 0.0)));
    let [CycleAction::Failed(f)] = out.as_slice() else {
        panic!("{out:?}");
    };
    assert_eq!(
        f.kind,
        FailureKind::Disagree {
            first: mm(12.0),
            second: mm(12.12)
        }
    );
    assert!(c.over());
    assert_eq!(c.step(CycleEvent::Press), Vec::new());
    // within the tolerance it is taken
    let mut c = Cycle::start(
        CycleKind::Edge {
            axis: ProbeAxis::X,
            sign: Sign::Plus,
        },
        params(Some(1.0)),
        pt(0.0, 0.0, 0.0),
    )
    .unwrap();
    c.step(CycleEvent::Press);
    c.step(CycleEvent::Contact(pt(12.0, 0.0, 0.0)));
    c.step(CycleEvent::Moved(pt(11.0, 0.0, 0.0)));
    assert!(matches!(
        c.step(CycleEvent::Contact(pt(12.05, 0.0, 0.0))).as_slice(),
        [CycleAction::Retract(_)]
    ));
}

#[test]
fn s16_c07_z_zero_is_the_contact_minus_the_plate_none_for_the_stock_top() {
    for (on, expected) in [(ZOn::Plate, -45.0 - 15.0), (ZOn::StockTop, -45.0)] {
        let mut c =
            Cycle::start(CycleKind::ZTouch(on), params(None), pt(10.0, 10.0, -30.0)).unwrap();
        let (actions, _) = drive(&mut c, &wall(ProbeAxis::Z, Sign::Minus, -45.0), None);
        let o = offer(&actions);
        near(o.zeros[0].at, expected);
        assert_eq!(o.zeros[0].axis, ProbeAxis::Z);
        // the last move lifts Z by 2 mm from the back-off (contact + 1)
        let lift = actions
            .iter()
            .rev()
            .find_map(|a| match a {
                CycleAction::Retract(r) => Some(r.to),
                _ => None,
            })
            .unwrap();
        near(lift[2], -45.0 + 1.0 + Z_LIFT_MM);
        near(lift[0], 10.0);
    }
}

#[test]
fn s16_c07_z_needs_no_tip_and_only_z_moves() {
    let mut c = Cycle::start(
        CycleKind::ZTouch(ZOn::Plate),
        params(None),
        pt(10.0, 10.0, -30.0),
    )
    .unwrap();
    let (actions, _) = drive(&mut c, &wall(ProbeAxis::Z, Sign::Minus, -45.0), None);
    for a in &actions {
        match a {
            CycleAction::Probe(l) => assert_eq!(l.axis, ProbeAxis::Z),
            CycleAction::Retract(r) => {
                near(r.to[0], 10.0);
                near(r.to[1], 10.0);
            }
            _ => {}
        }
    }
}

#[test]
fn s16_c09_corner_gives_x_and_y_and_goes_back_to_the_start_between() {
    let mut c = Cycle::start(
        CycleKind::Corner {
            x: Sign::Plus,
            y: Sign::Plus,
        },
        params(Some(1.0)),
        pt(0.0, 0.0, -5.0),
    )
    .unwrap();
    let world = all(vec![
        wall(ProbeAxis::X, Sign::Plus, 8.0),
        wall(ProbeAxis::Y, Sign::Plus, 6.0),
    ]);
    let (actions, _) = drive(&mut c, &world, None);
    let o = offer(&actions);
    near(o.zeros[0].at, 9.0);
    near(o.zeros[1].at, 7.0);
    assert_eq!(o.contacts.len(), 2);
    let back = actions
        .iter()
        .filter_map(|a| match a {
            CycleAction::Retract(r) => Some(r.to),
            _ => None,
        })
        .nth(2)
        .unwrap();
    near(back[0], 0.0);
    near(back[1], 0.0);
    near(back[2], -5.0);
}

#[test]
fn s16_c09_hole_centre_is_the_mean_of_opposite_contacts_and_the_diameter_adds_the_ball() {
    let mut c = Cycle::start(
        CycleKind::Centre {
            approx_diameter: mm(12.0),
            inside: true,
        },
        params(Some(1.0)),
        pt(100.3, 50.2, -5.0),
    )
    .unwrap();
    // a hole of true diameter 12 around (100, 50): the ball's centre reaches 5 mm from the middle
    let (actions, _) = drive(&mut c, &hole(100.0, 50.0, 6.0, 1.0), None);
    let o = offer(&actions);
    near(o.zeros[0].at, 100.0);
    near(o.zeros[1].at, 50.0);
    near(o.diameter.unwrap(), 12.0);
    assert_eq!(o.contacts.len(), 4);
    let last = actions
        .iter()
        .rev()
        .find_map(|a| match a {
            CycleAction::Retract(r) => Some(r.to),
            _ => None,
        })
        .unwrap();
    near(last[0], 100.0);
    near(last[1], 50.0);
    near(last[2], -5.0);
}

#[test]
fn s16_c09_a_diameter_above_the_max_travel_is_refused_with_the_number_and_a_boss_is_not_built() {
    let kind = |d, inside| CycleKind::Centre {
        approx_diameter: mm(d),
        inside,
    };
    let err = Cycle::start(kind(20.5, true), params(Some(1.0)), pt(0.0, 0.0, 0.0)).unwrap_err();
    assert_eq!(
        err.to_string(),
        "\u{00d8} 20.500 mm is more than the max travel allows (20.000 mm)."
    );
    assert_eq!(
        Cycle::start(kind(10.0, false), params(Some(1.0)), pt(0.0, 0.0, 0.0)).unwrap_err(),
        Refusal::BossNotBuilt
    );
    assert!(Cycle::start(kind(20.0, true), params(Some(1.0)), pt(0.0, 0.0, 0.0)).is_ok());
}

#[test]
fn s16_c01_a_cycle_that_needs_the_tip_is_refused_without_it_and_numbers_must_be_positive() {
    let edge = CycleKind::Edge {
        axis: ProbeAxis::X,
        sign: Sign::Plus,
    };
    assert_eq!(
        Cycle::start(edge, params(None), pt(0.0, 0.0, 0.0)).unwrap_err(),
        Refusal::NoTip
    );
    let mut p = params(Some(1.0));
    p.feed = mm(0.0);
    assert_eq!(
        Cycle::start(edge, p, pt(0.0, 0.0, 0.0)).unwrap_err(),
        Refusal::BadNumber
    );
}

#[test]
fn s16_c02_the_travel_never_passes_the_soft_limit_minus_one_and_under_one_mm_refuses() {
    let limits = [(mm(-100.0), mm(0.0)); 3];
    let mut p = params(Some(1.0));
    p.limits = Some(limits);
    let edge = CycleKind::Edge {
        axis: ProbeAxis::X,
        sign: Sign::Plus,
    };
    // 10 mm of room: the leg is 9 mm, not the 20 mm maximum
    let mut c = Cycle::start(edge, p, pt(-10.0, -50.0, -5.0)).unwrap();
    let first = c.step(CycleEvent::Press);
    let [CycleAction::Probe(leg)] = first.as_slice() else {
        panic!()
    };
    near(leg.max_travel, 9.0);
    // 1.5 mm of room: 0.5 mm is under 1 mm
    assert_eq!(
        Cycle::start(edge, p, pt(-1.5, -50.0, -5.0)).unwrap_err(),
        Refusal::TravelTooShort
    );
    // exactly 2 mm of room gives exactly 1 mm
    assert!(Cycle::start(edge, p, pt(-2.0, -50.0, -5.0)).is_ok());
}

#[test]
fn s16_c04_every_failure_at_every_step_ends_the_cycle_and_offers_nothing() {
    let causes = [
        EndCause::NoContact("Probe fail".to_owned()),
        EndCause::Closed,
        EndCause::Stopped,
        EndCause::Alarm("Alarm: Hold".to_owned()),
        EndCause::Lost,
        EndCause::Door,
    ];
    let scripts: Vec<(CycleKind, Params, Point, World)> = vec![
        (
            CycleKind::Edge {
                axis: ProbeAxis::X,
                sign: Sign::Plus,
            },
            params(Some(1.0)),
            pt(0.0, 0.0, -5.0),
            wall(ProbeAxis::X, Sign::Plus, 8.0),
        ),
        (
            CycleKind::ZTouch(ZOn::Plate),
            params(None),
            pt(0.0, 0.0, -30.0),
            wall(ProbeAxis::Z, Sign::Minus, -45.0),
        ),
        (
            CycleKind::Corner {
                x: Sign::Minus,
                y: Sign::Minus,
            },
            params(Some(1.0)),
            pt(0.0, 0.0, -5.0),
            all(vec![
                wall(ProbeAxis::X, Sign::Minus, -8.0),
                wall(ProbeAxis::Y, Sign::Minus, -6.0),
            ]),
        ),
        (
            CycleKind::Centre {
                approx_diameter: mm(12.0),
                inside: true,
            },
            params(Some(1.0)),
            pt(100.0, 50.0, -5.0),
            hole(100.0, 50.0, 6.0, 1.0),
        ),
    ];
    for (kind, p, start, world) in scripts {
        let mut whole = Cycle::start(kind, p, start).unwrap();
        let (_, events) = drive(&mut whole, &world, None);
        for at in 0..events {
            for cause in &causes {
                let mut c = Cycle::start(kind, p, start).unwrap();
                let (actions, _) = drive(&mut c, &world, Some(&(at, cause.clone())));
                let failed: Vec<_> = actions
                    .iter()
                    .filter(|a| matches!(a, CycleAction::Failed(_)))
                    .collect();
                assert_eq!(failed.len(), 1, "{kind:?} at {at} {cause:?}");
                assert!(
                    !actions.iter().any(|a| matches!(a, CycleAction::Offer(_))),
                    "{kind:?} at {at}"
                );
                assert!(c.over());
                let CycleAction::Failed(f) = failed[0] else {
                    unreachable!()
                };
                assert_eq!(f.kind, FailureKind::Ended(cause.clone()));
                // nothing continues by itself
                for e in [
                    CycleEvent::Press,
                    CycleEvent::Contact(start),
                    CycleEvent::Moved(start),
                    CycleEvent::Ended(EndCause::Stopped),
                ] {
                    assert!(c.step(e).is_empty(), "{kind:?} at {at}");
                }
            }
        }
    }
}

#[test]
fn s16_c04_a_no_contact_leg_names_the_leg_and_where_it_stopped() {
    let mut c = Cycle::start(
        CycleKind::Corner {
            x: Sign::Plus,
            y: Sign::Plus,
        },
        params(Some(1.0)),
        pt(1.0, 2.0, -3.0),
    )
    .unwrap();
    c.step(CycleEvent::Press);
    let out = c.step(CycleEvent::Ended(EndCause::NoContact(
        "Probe fail".to_owned(),
    )));
    let [CycleAction::Failed(f)] = out.as_slice() else {
        panic!()
    };
    assert_eq!(f.leg, 1);
    assert_eq!(f.at, pt(1.0, 2.0, -3.0));
}

#[test]
fn s16_c11_a_stop_between_legs_ends_the_cycle_too() {
    let mut c = Cycle::start(
        CycleKind::Corner {
            x: Sign::Plus,
            y: Sign::Plus,
        },
        params(Some(1.0)),
        pt(0.0, 0.0, 0.0),
    )
    .unwrap();
    // leg 1 done, the cycle waits for the press of leg 2
    c.step(CycleEvent::Press);
    c.step(CycleEvent::Contact(pt(8.0, 0.0, 0.0)));
    c.step(CycleEvent::Moved(pt(7.0, 0.0, 0.0)));
    c.step(CycleEvent::Contact(pt(8.0, 0.0, 0.0)));
    c.step(CycleEvent::Moved(pt(7.0, 0.0, 0.0)));
    assert_eq!(c.leg(), 2);
    let out = c.step(CycleEvent::Ended(EndCause::Stopped));
    assert!(matches!(out.as_slice(), [CycleAction::Failed(_)]));
    assert!(c.over());
}

#[test]
fn s16_c09_a_leg_runs_only_after_a_press_and_the_previous_contact() {
    let mut c = Cycle::start(
        CycleKind::Edge {
            axis: ProbeAxis::X,
            sign: Sign::Plus,
        },
        params(Some(1.0)),
        pt(0.0, 0.0, 0.0),
    )
    .unwrap();
    // a contact or a move before the press does nothing
    assert_eq!(c.step(CycleEvent::Contact(pt(5.0, 0.0, 0.0))), Vec::new());
    assert_eq!(c.step(CycleEvent::Moved(pt(5.0, 0.0, 0.0))), Vec::new());
    assert!(!c.over());
}

#[test]
fn s16_c10_a_leg_over_a_fixture_names_it_and_without_a_work_offset_it_is_not_checked() {
    let clamp = KeepOut {
        id: "c1".to_owned(),
        name: "Clamp 3".to_owned(),
        footprint: vec![[10.0, -5.0], [20.0, -5.0], [20.0, 5.0], [10.0, 5.0]],
        top: Top::Known(crate::keep_out::Level::new(10.0).unwrap()),
    };
    let from = pt(0.0, 0.0, -5.0);
    let to = pt(30.0, 0.0, -5.0);
    let zero = Some([mm(0.0); 3]);
    assert_eq!(
        check_leg(from, to, zero, std::slice::from_ref(&clamp), mm(1.0)),
        LegCheck::Crosses("Clamp 3".to_owned())
    );
    assert_eq!(
        check_leg(from, to, None, std::slice::from_ref(&clamp), mm(1.0)),
        LegCheck::NotChecked
    );
    let away = pt(0.0, 40.0, -5.0);
    assert_eq!(
        check_leg(from, away, zero, std::slice::from_ref(&clamp), mm(1.0)),
        LegCheck::Clear
    );
}

#[test]
fn s16_c03_the_plan_lists_every_leg_with_its_bound_before_any_press() {
    let p = params(Some(1.0));
    let corner = plan(
        CycleKind::Corner {
            x: Sign::Plus,
            y: Sign::Plus,
        },
        &p,
    );
    let labels: Vec<_> = corner.iter().map(|l| l.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Probe toward X+, twice",
            "Back to the start",
            "Probe toward Y+, twice"
        ]
    );
    assert_eq!(
        corner[0].detail,
        "At most 20.000 mm at 100 mm/min, back 1 mm, again at 20 mm/min"
    );
    let z = plan(CycleKind::ZTouch(ZOn::Plate), &p);
    assert_eq!(z[1].label, "Back up 2 mm");
    let centre = plan(
        CycleKind::Centre {
            approx_diameter: mm(12.0),
            inside: true,
        },
        &p,
    );
    assert_eq!(centre.len(), 6);
    assert_eq!(centre[5].label, "To the centre");
}

#[test]
fn s16_c06_a_feed_is_never_rounded_up_past_the_configured_one() {
    for (feed, fast, slow) in [(100.6, 100.0, 20.0), (104.9, 104.0, 20.0), (3.0, 3.0, 0.6)] {
        let p = Params {
            feed: mm(feed),
            ..params(Some(1.0))
        };
        let kind = CycleKind::Edge {
            axis: ProbeAxis::X,
            sign: Sign::Plus,
        };
        let mut c = Cycle::start(kind, p, pt(0.0, 0.0, 0.0)).unwrap();
        let (actions, _) = drive(&mut c, &wall(ProbeAxis::X, Sign::Plus, 12.0), None);
        let feeds: Vec<f64> = actions
            .iter()
            .filter_map(|a| match a {
                CycleAction::Probe(l) => Some(l.feed.get()),
                _ => None,
            })
            .collect();
        assert_eq!(feeds.len(), 2, "{feed}");
        assert!((feeds[0] - fast).abs() < 1e-9, "{feed}: {feeds:?}");
        assert!((feeds[1] - slow).abs() < 1e-9, "{feed}: {feeds:?}");
    }
}
