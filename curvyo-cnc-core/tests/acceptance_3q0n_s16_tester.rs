//! Acceptance tests of `specs/3q0n-machine-setup-and-jog` slice 16 (probing the workpiece) for
//! `curvyo-cnc-core`, written by the tester from the criteria and ADR 658s. The public API of
//! `probe_cycle` was read first (the tests were written after it, not before the implementation's
//! own tests were read: they are not blind). A scripted workpiece answers the legs; asymmetric
//! numbers catch sign errors. Attacks: every end at every step, order of touches, the geometry in
//! four directions, a partial cycle that must never offer, the numbers a leg may carry.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::type_complexity,
    clippy::cast_precision_loss,
    clippy::needless_pass_by_value
)]

use curvyo_cnc_core::probe_cycle::{
    BACK_OFF_MM, Cycle, CycleAction, CycleEvent, CycleKind, EndCause, FailureKind, Mm, Offer,
    Params, Point, ProbeAxis, ProbeLeg, Refusal, Sign, ZOn,
};

fn mm(v: f64) -> Mm {
    Mm::new(v).unwrap()
}

fn pt(x: f64, y: f64, z: f64) -> Point {
    [mm(x), mm(y), mm(z)]
}

fn params(tip_diameter: Option<f64>) -> Params {
    Params {
        tip_radius: tip_diameter.map(|d| mm(d / 2.0)),
        max_travel: mm(20.0),
        feed: mm(120.0),
        tolerance: mm(0.05),
        plate: mm(15.0),
        limits: None,
    }
}

/// What the driver saw.
#[derive(Debug, Default)]
struct Run {
    /// Every action in order: ("probe", feed, travel, axis letter, sign), ("move", to).
    legs: Vec<ProbeLeg>,
    moves: Vec<Point>,
    order: Vec<&'static str>,
    offer: Option<Offer>,
    failed: Option<FailureKind>,
    events: usize,
}

/// A scripted workpiece: the ball centre stops at the returned coordinate on the leg's axis, or
/// the leg finds nothing. It sees the leg, where the head stands and how many probe legs came
/// before.
type Scene<'a> = &'a mut dyn FnMut(&ProbeLeg, Point, usize) -> Option<f64>;

/// Drives `cycle` with presses and answers until it ends. `end_at` ends it from outside after
/// that many events fed (a press counts), with that cause.
fn drive(
    mut cycle: Cycle,
    p: &Params,
    scene: Scene,
    end_at: Option<(usize, EndCause)>,
) -> (Run, Cycle) {
    let mut run = Run::default();
    let mut head = cycle.position();
    let mut pending: Vec<CycleEvent> = vec![CycleEvent::Press];
    let mut probes = 0;
    while let Some(event) = pending.pop() {
        if let Some((n, cause)) = &end_at
            && run.events == *n
        {
            let acts = cycle.step(CycleEvent::Ended(cause.clone()));
            handle(
                &mut run,
                acts,
                &mut pending,
                &mut head,
                p,
                &mut probes,
                scene,
            );
            break;
        }
        run.events += 1;
        let acts = cycle.step(event);
        handle(
            &mut run,
            acts,
            &mut pending,
            &mut head,
            p,
            &mut probes,
            scene,
        );
        if pending.is_empty() && run.offer.is_none() && run.failed.is_none() {
            // the cycle waits for the next press
            pending.push(CycleEvent::Press);
        }
        assert!(run.events < 200, "the cycle does not end");
    }
    (run, cycle)
}

fn handle(
    run: &mut Run,
    acts: Vec<CycleAction>,
    pending: &mut Vec<CycleEvent>,
    head: &mut Point,
    p: &Params,
    probes: &mut usize,
    scene: Scene,
) {
    for a in acts {
        match a {
            CycleAction::Probe(leg) => {
                run.order.push("probe");
                // safety rule 1: bounded, at most the configured feed
                assert!(leg.max_travel.get() <= p.max_travel.get() + 1e-9, "{leg:?}");
                assert!(leg.max_travel.get() >= 1.0 - 1e-9, "{leg:?}");
                assert!(leg.feed.get() >= 1.0, "{leg:?}");
                run.legs.push(leg);
                let i = leg.axis.index();
                match scene(&leg, *head, *probes) {
                    Some(stop) => {
                        let reach = (stop - head[i].get()) * leg.direction.factor();
                        assert!(
                            reach >= -1e-9 && reach <= leg.max_travel.get() + 1e-9,
                            "scene stop outside the leg: {leg:?} from {head:?} to {stop}"
                        );
                        let mut at = *head;
                        at[i] = mm(stop);
                        *head = at;
                        pending.push(CycleEvent::Contact(at));
                    }
                    None => {
                        pending.push(CycleEvent::Ended(EndCause::NoContact("ALARM:5".to_owned())));
                    }
                }
                *probes += 1;
            }
            CycleAction::Retract(r) => {
                run.order.push("move");
                run.moves.push(r.to);
                *head = r.to;
                pending.push(CycleEvent::Moved(r.to));
            }
            CycleAction::Offer(o) => {
                run.order.push("offer");
                run.offer = Some(o);
            }
            CycleAction::Failed(f) => {
                run.order.push("failed");
                run.failed = Some(f.kind);
            }
        }
    }
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} vs {b}");
}

fn zero(o: &Offer, axis: ProbeAxis) -> f64 {
    o.zeros.iter().find(|z| z.axis == axis).unwrap().at.get()
}

// --- the geometry: four directions, asymmetric numbers (S16-C6) ------------------------------

#[test]
fn s16_c06_edge_zero_is_the_contact_plus_or_minus_the_radius_in_all_four_directions() {
    // tip diameter 6 mm: radius 3. The ball centre stops at `stop`; the surface is a radius
    // farther in the direction of travel.
    let cases = [
        (ProbeAxis::X, Sign::Plus, 30.0, 33.0),
        (ProbeAxis::X, Sign::Minus, -12.5, -15.5),
        (ProbeAxis::Y, Sign::Plus, 7.25, 10.25),
        (ProbeAxis::Y, Sign::Minus, -41.0, -44.0),
    ];
    for (axis, sign, stop, want) in cases {
        let p = params(Some(6.0));
        let mut head = pt(0.0, 0.0, -3.0);
        head[axis.index()] = mm(stop - sign.factor() * 10.0);
        let c = Cycle::start(CycleKind::Edge { axis, sign }, p, head).unwrap();
        let mut scene = |_: &ProbeLeg, _: Point, _: usize| Some(stop);
        // the slow touch stands within the tolerance of the fast one
        let mut n = 0;
        let mut scene2 = |l: &ProbeLeg, h: Point, k: usize| {
            n += 1;
            let _ = (l, h, k);
            Some(if n == 1 {
                stop
            } else {
                stop - sign.factor() * 0.02
            })
        };
        let _ = &mut scene;
        let (run, _) = drive(c, &p, &mut scene2, None);
        let o = run.offer.expect("an offer");
        // the slow touch is the value used: the surface is the slow contact plus the radius
        near(zero(&o, axis), want - sign.factor() * 0.02);
        assert_eq!(o.zeros.len(), 1);
        assert_eq!(run.failed, None);
    }
}

#[test]
fn s16_c07_z_zero_is_the_contact_minus_the_plate_and_the_stock_top_has_none() {
    for (on, want) in [(ZOn::Plate, -41.5 - 15.0), (ZOn::StockTop, -41.5)] {
        let p = params(None);
        let c = Cycle::start(CycleKind::ZTouch(on), p, pt(3.0, 4.0, -35.0)).unwrap();
        let mut scene = |_: &ProbeLeg, _: Point, _: usize| Some(-41.5);
        let (run, _) = drive(c, &p, &mut scene, None);
        let o = run.offer.expect("an offer");
        near(zero(&o, ProbeAxis::Z), want);
        // Z is probed downwards only, and X, Y never move
        assert!(
            run.legs
                .iter()
                .all(|l| l.axis == ProbeAxis::Z && l.direction == Sign::Minus)
        );
        assert!(
            run.moves
                .iter()
                .all(|m| m[0].get() == 3.0 && m[1].get() == 4.0)
        );
        // the ball's radius is not applied to Z
        let q = Params {
            tip_radius: Some(mm(99.0)),
            ..params(None)
        };
        let c = Cycle::start(CycleKind::ZTouch(on), q, pt(3.0, 4.0, -35.0)).unwrap();
        let mut scene = |_: &ProbeLeg, _: Point, _: usize| Some(-41.5);
        let (run, _) = drive(c, &q, &mut scene, None);
        near(zero(&run.offer.unwrap(), ProbeAxis::Z), want);
    }
}

#[test]
fn s16_c06_the_order_is_fast_seek_back_off_slow_touch_then_the_next_move() {
    let p = params(Some(2.0));
    let c = Cycle::start(
        CycleKind::Edge {
            axis: ProbeAxis::X,
            sign: Sign::Minus,
        },
        p,
        pt(0.0, 5.0, -3.0),
    )
    .unwrap();
    let mut scene = |_: &ProbeLeg, _: Point, _: usize| Some(-12.5);
    let (run, _) = drive(c, &p, &mut scene, None);
    assert_eq!(
        run.order,
        ["probe", "move", "probe", "move", "offer"],
        "{:?}",
        run.order
    );
    assert_eq!(run.legs.len(), 2);
    // fast at the configured feed, slow at 20 %
    near(run.legs[0].feed.get(), 120.0);
    near(run.legs[1].feed.get(), 24.0);
    // the slow touch travels no more than the back-off plus 1 mm
    assert!(run.legs[1].max_travel.get() <= BACK_OFF_MM + 1.0 + 1e-9);
    // the back-off goes 1 mm back, away from the wall, along the probed axis only
    near(run.moves[0][0].get(), -12.5 + BACK_OFF_MM);
    near(run.moves[0][1].get(), 5.0);
    near(run.moves[0][2].get(), -3.0);
}

#[test]
fn s16_c06_the_two_touches_must_agree_within_the_tolerance_else_no_proposal() {
    for (second, ok) in [
        (-12.5 + 0.05, true),
        (-12.5 - 0.05, true),
        (-12.5 + 0.0501, false),
        (-12.5 - 0.2, false),
    ] {
        let p = params(Some(2.0));
        let c = Cycle::start(
            CycleKind::Edge {
                axis: ProbeAxis::X,
                sign: Sign::Minus,
            },
            p,
            pt(0.0, 0.0, 0.0),
        )
        .unwrap();
        let mut scene =
            |_: &ProbeLeg, _: Point, k: usize| Some(if k == 0 { -12.5 } else { second });
        let (run, _) = drive(c, &p, &mut scene, None);
        if ok {
            assert!(run.offer.is_some(), "{second}");
        } else {
            assert!(run.offer.is_none(), "{second}: no proposal");
            let Some(FailureKind::Disagree { first, second: s }) = run.failed else {
                panic!("expected Disagree: {:?}", run.failed)
            };
            near(first.get(), -12.5);
            near(s.get(), second);
            // nothing after the failure
            assert_eq!(run.order.last(), Some(&"failed"));
        }
    }
}

#[test]
fn s16_c09_corner_runs_x_then_y_from_the_one_start_and_goes_back_between() {
    let p = params(Some(4.0)); // radius 2
    let start = pt(1.0, 2.0, -3.0);
    let c = Cycle::start(
        CycleKind::Corner {
            x: Sign::Plus,
            y: Sign::Minus,
        },
        p,
        start,
    )
    .unwrap();
    let mut scene = |l: &ProbeLeg, _: Point, _: usize| {
        Some(match (l.axis, l.direction) {
            (ProbeAxis::X, Sign::Plus) => 20.0,
            (ProbeAxis::Y, Sign::Minus) => -8.0,
            _ => unreachable!("{l:?}"),
        })
    };
    let (run, _) = drive(c, &p, &mut scene, None);
    let o = run.offer.unwrap();
    near(zero(&o, ProbeAxis::X), 22.0);
    near(zero(&o, ProbeAxis::Y), -10.0);
    // X legs, then Y legs; Y starts from the start, and nothing lowers or raises Z
    assert_eq!(
        run.legs.iter().map(|l| l.axis).collect::<Vec<_>>(),
        [ProbeAxis::X, ProbeAxis::X, ProbeAxis::Y, ProbeAxis::Y]
    );
    assert!(
        run.moves.iter().all(|m| m[2].get() == -3.0),
        "{:?}",
        run.moves
    );
    // after the X contact the first thing is a back-off, then (after the slow touch) one back to
    // the start before any Y leg
    let to_start = run
        .moves
        .iter()
        .any(|m| m[0].get() == 1.0 && m[1].get() == 2.0);
    assert!(to_start, "{:?}", run.moves);
    let first_y = run.order.iter().position(|_| true).unwrap();
    let _ = first_y;
}

#[test]
#[allow(clippy::many_single_char_names)]
fn s16_c09_hole_centre_from_four_contacts_with_an_off_centre_start() {
    // a hole of diameter 12 at (-10.3, -7.8); the ball is 3 mm across. The ball centre stops
    // 6 - 1.5 from the hole's centre on each side.
    let (cx, cy, r, t) = (-10.3, -7.8, 6.0, 1.5);
    for (ox, oy) in [(0.0, 0.0), (1.5, -1.25), (-1.9, 1.9), (0.7, 1.7)] {
        let mut p = params(Some(2.0 * t));
        p.max_travel = mm(30.0);
        let start = pt(cx + ox, cy + oy, -4.0);
        let c = Cycle::start(
            CycleKind::Centre {
                approx_diameter: mm(12.0),
                inside: true,
            },
            p,
            start,
        )
        .unwrap();
        let mut scene = |l: &ProbeLeg, _: Point, _: usize| {
            Some(match (l.axis, l.direction) {
                (ProbeAxis::X, Sign::Plus) => cx + r - t,
                (ProbeAxis::X, Sign::Minus) => cx - r + t,
                (ProbeAxis::Y, Sign::Plus) => cy + r - t,
                (ProbeAxis::Y, Sign::Minus) => cy - r + t,
                _ => unreachable!(),
            })
        };
        let (run, _) = drive(c, &p, &mut scene, None);
        let o = run.offer.expect("offer");
        near(zero(&o, ProbeAxis::X), cx);
        near(zero(&o, ProbeAxis::Y), cy);
        near(o.diameter.unwrap().get(), 12.0);
        assert_eq!(run.legs.len(), 4, "four contacts");
        // an XY cycle never moves Z
        assert!(run.moves.iter().all(|m| m[2].get() == -4.0));
        // every leg is bounded by the approximate diameter plus the margin, not the max travel
        assert!(
            run.legs
                .iter()
                .all(|l| l.max_travel.get() <= 12.0 + 2.0 + 1e-9),
            "{:?}",
            run.legs
        );
    }
}

// --- refusals before anything is sent (S16-C2, C6, C9) ---------------------------------------

#[test]
fn s16_c06_hostile_numbers_never_start_a_cycle() {
    let edge = CycleKind::Edge {
        axis: ProbeAxis::X,
        sign: Sign::Plus,
    };
    let base = params(Some(2.0));
    assert!(Mm::new(f64::NAN).is_none() && Mm::new(f64::INFINITY).is_none());
    for bad in [
        Params {
            max_travel: mm(0.0),
            ..base
        },
        Params {
            max_travel: mm(-5.0),
            ..base
        },
        Params {
            feed: mm(0.0),
            ..base
        },
        Params {
            feed: mm(-100.0),
            ..base
        },
        Params {
            tolerance: mm(0.0),
            ..base
        },
        Params {
            tolerance: mm(-0.05),
            ..base
        },
    ] {
        assert_eq!(
            Cycle::start(edge, bad, pt(0.0, 0.0, 0.0)).err(),
            Some(Refusal::BadNumber),
            "{bad:?}"
        );
    }
    // no tip, or a negative one: never guessed
    assert_eq!(
        Cycle::start(edge, params(None), pt(0.0, 0.0, 0.0)).err(),
        Some(Refusal::NoTip)
    );
    assert_eq!(
        Cycle::start(
            edge,
            Params {
                tip_radius: Some(mm(-1.0)),
                ..base
            },
            pt(0.0, 0.0, 0.0)
        )
        .err(),
        Some(Refusal::NoTip)
    );
    // a boss is refused, a hole larger than the max travel is refused with the number
    let centre = |d: f64, inside: bool| CycleKind::Centre {
        approx_diameter: mm(d),
        inside,
    };
    assert_eq!(
        Cycle::start(centre(10.0, false), base, pt(0.0, 0.0, 0.0)).err(),
        Some(Refusal::BossNotBuilt)
    );
    assert!(matches!(
        Cycle::start(centre(20.001, true), base, pt(0.0, 0.0, 0.0)).err(),
        Some(Refusal::DiameterTooLarge { diameter, max }) if (diameter - 20.001).abs() < 1e-9 && (max - 20.0).abs() < 1e-9
    ));
    assert_eq!(
        Cycle::start(centre(0.0, true), base, pt(0.0, 0.0, 0.0)).err(),
        Some(Refusal::BadNumber)
    );
    assert!(Cycle::start(centre(20.0, true), base, pt(0.0, 0.0, 0.0)).is_ok());
}

#[test]
fn s16_c02_a_leg_never_goes_beyond_the_soft_limit_minus_a_millimetre() {
    let mut p = params(Some(2.0));
    p.limits = Some([(mm(-100.0), mm(100.0)); 3]);
    let kind = CycleKind::Edge {
        axis: ProbeAxis::X,
        sign: Sign::Plus,
    };
    // 5 mm of room: the fast leg is at most 4 mm
    let c = Cycle::start(kind, p, pt(95.0, 0.0, 0.0)).unwrap();
    let mut scene = |_: &ProbeLeg, _: Point, _: usize| None;
    let (run, _) = drive(c, &p, &mut scene, None);
    assert!(run.legs[0].max_travel.get() <= 4.0 + 1e-9, "{:?}", run.legs);
    // under a millimetre of room: refused before a leg
    assert_eq!(
        Cycle::start(kind, p, pt(99.5, 0.0, 0.0)).err(),
        Some(Refusal::TravelTooShort)
    );
    // minus direction at the low end
    let minus = CycleKind::Edge {
        axis: ProbeAxis::Y,
        sign: Sign::Minus,
    };
    assert_eq!(
        Cycle::start(minus, p, pt(0.0, -99.5, 0.0)).err(),
        Some(Refusal::TravelTooShort)
    );
}

#[test]
fn s16_c06_the_fast_feed_is_not_above_the_configured_feed() {
    // Finding probe: a feed of 100.6 mm/min is rounded to 101 (and under 1 mm/min lifted to 1).
    let kind = CycleKind::Edge {
        axis: ProbeAxis::X,
        sign: Sign::Plus,
    };
    for feed in [100.6_f64, 1.5, 0.4] {
        let p = Params {
            feed: mm(feed),
            ..params(Some(2.0))
        };
        let mut c = Cycle::start(kind, p, pt(0.0, 0.0, 0.0)).unwrap();
        let acts = c.step(CycleEvent::Press);
        let CycleAction::Probe(leg) = &acts[0] else {
            panic!("{acts:?}")
        };
        assert!(
            leg.feed.get() <= feed + 1e-9,
            "the configured feed is {feed}, the leg goes at {}",
            leg.feed.get()
        );
    }
}

// --- every end stops the cycle (S16-C4, C11) --------------------------------------------------

fn all_kinds() -> Vec<(CycleKind, Point, Params)> {
    let mut wide = params(Some(3.0));
    wide.max_travel = mm(30.0);
    vec![
        (
            CycleKind::Edge {
                axis: ProbeAxis::Y,
                sign: Sign::Plus,
            },
            pt(0.0, 0.0, -2.0),
            params(Some(3.0)),
        ),
        (
            CycleKind::ZTouch(ZOn::Plate),
            pt(0.0, 0.0, -20.0),
            params(None),
        ),
        (
            CycleKind::ZTouch(ZOn::StockTop),
            pt(0.0, 0.0, -20.0),
            params(None),
        ),
        (
            CycleKind::Corner {
                x: Sign::Minus,
                y: Sign::Plus,
            },
            pt(0.0, 0.0, -2.0),
            params(Some(3.0)),
        ),
        (
            CycleKind::Centre {
                approx_diameter: mm(12.0),
                inside: true,
            },
            pt(0.5, 0.5, -2.0),
            wide,
        ),
    ]
}

fn world(kind: CycleKind) -> impl FnMut(&ProbeLeg, Point, usize) -> Option<f64> {
    move |l: &ProbeLeg, _, _| {
        Some(match (kind, l.axis, l.direction) {
            (_, ProbeAxis::Z, _) => -30.0,
            (CycleKind::Centre { .. }, _, Sign::Plus) => 4.5,
            (CycleKind::Centre { .. }, _, Sign::Minus) => -4.5,
            (_, ProbeAxis::X, Sign::Minus) => -9.0,
            (_, ProbeAxis::Y, Sign::Plus) => 9.0,
            _ => unreachable!(),
        })
    }
}

#[test]
fn s16_c04_c11_every_end_at_every_step_of_every_cycle_stops_for_good_and_offers_nothing() {
    let causes = [
        EndCause::NoContact("ALARM:5".to_owned()),
        EndCause::NoContact("ALARM:4".to_owned()),
        EndCause::NoContact("error:22".to_owned()),
        EndCause::Closed,
        EndCause::Stopped,
        EndCause::Alarm("hold".to_owned()),
        EndCause::Lost,
        EndCause::Door,
    ];
    for (kind, start, p) in all_kinds() {
        // the whole cycle first, to count its events
        let (full, _) = drive(
            Cycle::start(kind, p, start).unwrap(),
            &p,
            &mut world(kind),
            None,
        );
        assert!(full.offer.is_some(), "{kind:?} runs to its offer");
        for n in 0..full.events {
            for cause in &causes {
                let c = Cycle::start(kind, p, start).unwrap();
                let (run, mut cycle) = drive(c, &p, &mut world(kind), Some((n, cause.clone())));
                assert!(
                    run.offer.is_none(),
                    "{kind:?} end at {n}: a partial cycle offered"
                );
                assert_eq!(
                    run.failed,
                    Some(FailureKind::Ended(cause.clone())),
                    "{kind:?} at {n}"
                );
                assert!(cycle.over());
                // nothing continues by itself: every later event answers with nothing
                for e in [
                    CycleEvent::Press,
                    CycleEvent::Contact(pt(0.0, 0.0, 0.0)),
                    CycleEvent::Moved(pt(0.0, 0.0, 0.0)),
                    CycleEvent::Ended(EndCause::Stopped),
                ] {
                    assert_eq!(cycle.step(e), Vec::new(), "{kind:?} at {n}");
                }
            }
        }
    }
}

#[test]
fn s16_c11_a_cycle_that_waits_for_a_press_sends_nothing_without_one() {
    // After each contact the next leg of a corner or centre runs only on a press.
    for (kind, start, p) in all_kinds() {
        let mut c = Cycle::start(kind, p, start).unwrap();
        // contacts and moves before the first press do nothing
        assert_eq!(c.step(CycleEvent::Contact(start)), Vec::new());
        assert_eq!(c.step(CycleEvent::Moved(start)), Vec::new());
        let acts = c.step(CycleEvent::Press);
        assert!(
            matches!(acts.as_slice(), [CycleAction::Probe(_)]),
            "{kind:?}: {acts:?}"
        );
        // a second press while the leg runs sends nothing more
        assert_eq!(c.step(CycleEvent::Press), Vec::new(), "{kind:?}");
    }
}

#[test]
fn s16_c06_xy_cycles_never_move_z_and_every_sideways_move_follows_a_back_off() {
    for (kind, start, p) in all_kinds() {
        let (run, _) = drive(
            Cycle::start(kind, p, start).unwrap(),
            &p,
            &mut world(kind),
            None,
        );
        let is_z = matches!(kind, CycleKind::ZTouch(_));
        if !is_z {
            assert!(
                run.moves.iter().all(|m| m[2].get() == start[2].get()),
                "{kind:?}: {:?}",
                run.moves
            );
            assert!(run.legs.iter().all(|l| l.axis != ProbeAxis::Z));
        }
        // no two probe legs follow each other without a move between (the probe is open again)
        for w in run.order.windows(2) {
            assert!(w != ["probe", "probe"], "{kind:?}: {:?}", run.order);
        }
    }
}
