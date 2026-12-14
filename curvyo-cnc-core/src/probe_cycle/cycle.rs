//! The state machine of one cycle (ADR 658s decision 2): [`Cycle::start`] checks the numbers and
//! [`Cycle::step`] takes the maker's press or the controller's answer and says what to do next.
//! A touch is two legs (fast, back 1 mm, slow at 20 %) that must agree within the tolerance;
//! every failure ends the cycle for good, and a cycle that ended answers every event with nothing.

use super::geometry::{edge_zero, hole_centre};
use super::{
    AxisZero, BACK_OFF_MM, ContactLine, CycleKind, LIMIT_MARGIN_MM, MIN_TRAVEL_MM, Mm, Offer,
    Params, Point, ProbeAxis, ProbeLeg, Refusal, Retract, SLOW_SHARE, SLOW_TRAVEL_MM, Sign,
    Z_LIFT_MM, ZOn,
};

/// How a cycle was ended from outside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EndCause {
    /// `ALARM:4`, `ALARM:5` or an `error:` line: the probe did not touch (the controller's words).
    NoContact(String),
    /// The probe pin was closed before the leg.
    Closed,
    /// Stop.
    Stopped,
    /// An alarm, a hold or a reset (the controller's words).
    Alarm(String),
    /// The holder's connection closed, or the dead man ended the leg.
    Lost,
    /// The door opened.
    Door,
}

/// Why a cycle failed.
#[derive(Debug, Clone, PartialEq)]
pub enum FailureKind {
    /// Ended from outside.
    Ended(EndCause),
    /// The two touches of one contact differ by more than the tolerance.
    Disagree {
        /// The fast touch.
        first: Mm,
        /// The slow touch.
        second: Mm,
    },
    /// A leg would have less than 1 mm of room; nothing was sent.
    NoRoom,
}

/// A failure: where the cycle stopped, never continued from.
#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    /// Why.
    pub kind: FailureKind,
    /// The leg (1 based) that was current.
    pub leg: usize,
    /// The last position known.
    pub at: Point,
}

/// What happens to a cycle.
#[derive(Debug, Clone, PartialEq)]
pub enum CycleEvent {
    /// The maker pressed the current leg.
    Press,
    /// The probe touched: the machine position of the contact.
    Contact(Point),
    /// A retract or move ended: the machine position the head stands at.
    Moved(Point),
    /// The cycle was ended from outside.
    Ended(EndCause),
}

/// What the app does next.
#[derive(Debug, Clone, PartialEq)]
pub enum CycleAction {
    /// Write one probing leg.
    Probe(ProbeLeg),
    /// Move the head, a one-leg `MovePath`.
    Retract(Retract),
    /// The result, a proposal.
    Offer(Offer),
    /// The cycle is over; nothing is offered.
    Failed(Failure),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Goto {
    Start,
    MidX,
    Centre,
    Up(f64),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Op {
    Touch {
        axis: ProbeAxis,
        sign: Sign,
        twice: bool,
        wanted: f64,
    },
    Goto(Goto),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Waiting,
    Fast,
    BackMid,
    Slow,
    BackEnd,
    Moving,
    Over,
}

/// One cycle that runs, waits for a press or is over.
#[derive(Debug, Clone, PartialEq)]
pub struct Cycle {
    kind: CycleKind,
    params: Params,
    start: Point,
    ops: Vec<Op>,
    pc: usize,
    phase: Phase,
    first: Option<Mm>,
    contacts: Vec<ContactLine>,
    last: Point,
}

fn program(kind: CycleKind, p: &Params) -> Vec<Op> {
    let t = p.max_travel.get();
    let touch = |axis, sign, twice, wanted| Op::Touch {
        axis,
        sign,
        twice,
        wanted,
    };
    match kind {
        CycleKind::Edge { axis, sign } => vec![touch(axis, sign, true, t)],
        CycleKind::ZTouch(_) => vec![
            touch(ProbeAxis::Z, Sign::Minus, true, t),
            Op::Goto(Goto::Up(Z_LIFT_MM)),
        ],
        CycleKind::Corner { x, y } => vec![
            touch(ProbeAxis::X, x, true, t),
            Op::Goto(Goto::Start),
            touch(ProbeAxis::Y, y, true, t),
        ],
        CycleKind::Centre {
            approx_diameter, ..
        } => {
            let d = approx_diameter.get();
            let first = t.min(d / 2.0 + super::HOLE_MARGIN_MM);
            let second = t.min(d + super::HOLE_MARGIN_MM);
            vec![
                touch(ProbeAxis::X, Sign::Plus, false, first),
                touch(ProbeAxis::X, Sign::Minus, false, second),
                Op::Goto(Goto::MidX),
                touch(ProbeAxis::Y, Sign::Plus, false, first),
                touch(ProbeAxis::Y, Sign::Minus, false, second),
                Op::Goto(Goto::Centre),
            ]
        }
    }
}

impl Cycle {
    /// Checks the numbers and returns the cycle waiting for the press of its first leg.
    ///
    /// # Errors
    /// [`Refusal`]: nothing was sent and nothing will be.
    pub fn start(kind: CycleKind, params: Params, start: Point) -> Result<Self, Refusal> {
        let positive = |m: Mm| m.get() > 0.0;
        if !positive(params.max_travel) || !positive(params.feed) || !positive(params.tolerance) {
            return Err(Refusal::BadNumber);
        }
        let needs_tip = !matches!(kind, CycleKind::ZTouch(_));
        if needs_tip && params.tip_radius.is_none_or(|r| r.get() < 0.0) {
            return Err(Refusal::NoTip);
        }
        if let CycleKind::Centre {
            approx_diameter,
            inside,
        } = kind
        {
            if !inside {
                return Err(Refusal::BossNotBuilt);
            }
            if !positive(approx_diameter) {
                return Err(Refusal::BadNumber);
            }
            if approx_diameter.get() > params.max_travel.get() {
                return Err(Refusal::DiameterTooLarge {
                    diameter: approx_diameter.get(),
                    max: params.max_travel.get(),
                });
            }
        }
        let cycle = Self {
            kind,
            params,
            start,
            ops: program(kind, &params),
            pc: 0,
            phase: Phase::Waiting,
            first: None,
            contacts: Vec::new(),
            last: start,
        };
        for op in &cycle.ops {
            if let Op::Touch {
                axis, sign, wanted, ..
            } = *op
                && cycle.travel(start, axis, sign, wanted).is_none()
            {
                return Err(Refusal::TravelTooShort);
            }
        }
        Ok(cycle)
    }

    /// The leg (1 based) the cycle stands at.
    #[must_use]
    pub fn leg(&self) -> usize {
        self.pc + 1
    }

    /// Whether the cycle ended, with an offer or a failure.
    #[must_use]
    pub fn over(&self) -> bool {
        self.phase == Phase::Over
    }

    /// The last position the cycle knows: the start, or where the last contact or move ended.
    #[must_use]
    pub fn position(&self) -> Point {
        self.last
    }

    /// The contacts read so far.
    #[must_use]
    pub fn contacts(&self) -> &[ContactLine] {
        &self.contacts
    }

    /// The travel of a leg of `wanted` mm from `from`: bounded by the maximum travel and the soft
    /// limit minus 1 mm; `None` below 1 mm.
    fn travel(&self, from: Point, axis: ProbeAxis, sign: Sign, wanted: f64) -> Option<f64> {
        let mut t = wanted.min(self.params.max_travel.get());
        if let Some(limits) = self.params.limits {
            let (lo, hi) = limits[axis.index()];
            let here = from[axis.index()].get();
            let room = match sign {
                Sign::Plus => hi.get() - here,
                Sign::Minus => here - lo.get(),
            };
            t = t.min(room - LIMIT_MARGIN_MM);
        }
        (t >= MIN_TRAVEL_MM - 1e-9).then_some(t)
    }

    fn fail(&mut self, kind: FailureKind) -> Vec<CycleAction> {
        self.phase = Phase::Over;
        vec![CycleAction::Failed(Failure {
            kind,
            leg: self.pc + 1,
            at: self.last,
        })]
    }

    fn seek(&mut self, axis: ProbeAxis, sign: Sign, wanted: f64, slow: bool) -> Vec<CycleAction> {
        let Some(travel) = self.travel(self.last, axis, sign, wanted) else {
            return self.fail(FailureKind::NoRoom);
        };
        let share = if slow { SLOW_SHARE } else { 1.0 };
        // Never faster than configured: whole mm/min rounded down (the line's unit), and a feed
        // under 1 mm/min stays as it is for the connector's refusal, never lifted.
        let wanted_feed = self.params.feed.get() * share;
        let feed = if wanted_feed >= 1.0 {
            wanted_feed.floor()
        } else {
            wanted_feed
        };
        vec![CycleAction::Probe(ProbeLeg {
            axis,
            direction: sign,
            max_travel: Mm(travel),
            feed: Mm(feed),
        })]
    }

    fn back_off(axis: ProbeAxis, sign: Sign, from: Point) -> Vec<CycleAction> {
        let mut to = from;
        let i = axis.index();
        to[i] = Mm(from[i].get() - sign.factor() * BACK_OFF_MM);
        vec![CycleAction::Retract(Retract { to })]
    }

    fn target(&self, goto: Goto) -> Point {
        let value = |axis: ProbeAxis| {
            self.contacts
                .iter()
                .filter(|c| c.axis == axis)
                .map(|c| c.second.get())
                .collect::<Vec<_>>()
        };
        match goto {
            Goto::Start => self.start,
            Goto::Up(mm) => [self.last[0], self.last[1], Mm(self.last[2].get() + mm)],
            Goto::MidX => {
                let x = value(ProbeAxis::X);
                [Mm(f64::midpoint(x[0], x[1])), self.start[1], self.start[2]]
            }
            Goto::Centre => {
                let (x, y) = (value(ProbeAxis::X), value(ProbeAxis::Y));
                [
                    Mm(f64::midpoint(x[0], x[1])),
                    Mm(f64::midpoint(y[0], y[1])),
                    self.start[2],
                ]
            }
        }
    }

    /// Takes `event`: the next actions, none when the event does not fit the state. After a
    /// failure or the offer the cycle answers nothing.
    pub fn step(&mut self, event: CycleEvent) -> Vec<CycleAction> {
        if self.phase == Phase::Over {
            return Vec::new();
        }
        if let CycleEvent::Ended(cause) = event {
            return self.fail(FailureKind::Ended(cause));
        }
        let Some(op) = self.ops.get(self.pc).copied() else {
            return Vec::new();
        };
        match (self.phase, event, op) {
            (
                Phase::Waiting,
                CycleEvent::Press,
                Op::Touch {
                    axis, sign, wanted, ..
                },
            ) => {
                self.phase = Phase::Fast;
                self.seek(axis, sign, wanted, false)
            }
            (Phase::Waiting, CycleEvent::Press, Op::Goto(goto)) => {
                self.phase = Phase::Moving;
                vec![CycleAction::Retract(Retract {
                    to: self.target(goto),
                })]
            }
            (
                Phase::Fast,
                CycleEvent::Contact(at),
                Op::Touch {
                    axis, sign, twice, ..
                },
            ) => {
                self.last = at;
                let value = at[axis.index()];
                if twice {
                    self.first = Some(value);
                    self.phase = Phase::BackMid;
                } else {
                    self.record(axis, sign, None, value);
                    self.phase = Phase::BackEnd;
                }
                Self::back_off(axis, sign, at)
            }
            (Phase::BackMid, CycleEvent::Moved(at), Op::Touch { axis, sign, .. }) => {
                self.last = at;
                self.phase = Phase::Slow;
                self.seek(axis, sign, SLOW_TRAVEL_MM, true)
            }
            (Phase::Slow, CycleEvent::Contact(at), Op::Touch { axis, sign, .. }) => {
                self.last = at;
                let second = at[axis.index()];
                let first = self.first.take().unwrap_or(second);
                if (second.get() - first.get()).abs() > self.params.tolerance.get() + 1e-9 {
                    return self.fail(FailureKind::Disagree { first, second });
                }
                self.record(axis, sign, Some(first), second);
                self.phase = Phase::BackEnd;
                Self::back_off(axis, sign, at)
            }
            (Phase::BackEnd | Phase::Moving, CycleEvent::Moved(at), _) => {
                self.last = at;
                self.pc += 1;
                self.phase = Phase::Waiting;
                if self.pc == self.ops.len() {
                    return self.finish();
                }
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn record(&mut self, axis: ProbeAxis, direction: Sign, first: Option<Mm>, second: Mm) {
        self.contacts.push(ContactLine {
            axis,
            direction,
            first,
            second,
        });
    }

    fn finish(&mut self) -> Vec<CycleAction> {
        self.phase = Phase::Over;
        let r = self.params.tip_radius.unwrap_or(Mm(0.0));
        let c = |i: usize| self.contacts[i];
        let (zeros, diameter) = match self.kind {
            CycleKind::Edge { axis, sign } => (
                vec![AxisZero {
                    axis,
                    at: edge_zero(c(0).second, sign, r),
                }],
                None,
            ),
            CycleKind::ZTouch(on) => {
                let thickness = match on {
                    ZOn::Plate => self.params.plate.get(),
                    ZOn::StockTop => 0.0,
                };
                (
                    vec![AxisZero {
                        axis: ProbeAxis::Z,
                        at: Mm(c(0).second.get() - thickness),
                    }],
                    None,
                )
            }
            CycleKind::Corner { x, y } => (
                vec![
                    AxisZero {
                        axis: ProbeAxis::X,
                        at: edge_zero(c(0).second, x, r),
                    },
                    AxisZero {
                        axis: ProbeAxis::Y,
                        at: edge_zero(c(1).second, y, r),
                    },
                ],
                None,
            ),
            CycleKind::Centre { .. } => {
                let (mx, dx) = hole_centre(c(0).second, c(1).second, r);
                let (my, dy) = hole_centre(c(2).second, c(3).second, r);
                (
                    vec![
                        AxisZero {
                            axis: ProbeAxis::X,
                            at: mx,
                        },
                        AxisZero {
                            axis: ProbeAxis::Y,
                            at: my,
                        },
                    ],
                    Some(Mm(f64::midpoint(dx.get(), dy.get()))),
                )
            }
        };
        vec![CycleAction::Offer(Offer {
            zeros,
            diameter,
            repeatability: self.params.tolerance,
            contacts: self.contacts.clone(),
        })]
    }
}
