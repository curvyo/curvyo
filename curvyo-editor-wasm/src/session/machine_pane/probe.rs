//! The session side of the Jog tab's Probe section (`specs/3q0n` slice 16, ADR 658s, UX 18): it
//! runs one cycle of `curvyo-cnc-core` (`Cycle`) for the host, which writes the legs and answers
//! with what the controller said. Nothing here talks to a controller; a leg is only ever the one
//! the maker pressed, the legs are checked against the page's fixtures first, and the result is a
//! proposal through `curvyo-library-core`'s `correct`, written only by the maker's Apply as one
//! `SetPoint` for the active work system (`ActiveValues`: the connector reads `$G` first and
//! refuses when another system is active).

use curvyo_cnc_core::KeepOut;
use curvyo_cnc_core::probe_cycle::{
    Cycle, CycleAction, CycleEvent, CycleKind, DEFAULT_TOLERANCE_MM, DEFAULT_XY_TRAVEL_MM,
    EndCause, Failure, LegCheck, Mm, Offer, Params, Point, ProbeAxis, Sign, ZOn, check_leg, plan,
};
use std::collections::{BTreeMap, BTreeSet};

use curvyo_connector_core::{Millimetres, probe_request_refusal};
use curvyo_library_core::{Accuracy, Drift, LengthMm, Life, drift, state_is_idle};
use serde::Deserialize;
use serde_json::{Value, json};

use super::probe_view::failure_json;
use crate::session::Session;

/// One profile's cycle: the running machine, the proposal it ended in or the failure it ended on.
#[derive(Debug, Default)]
pub struct ProbeModel {
    pub(super) cycle: Option<Cycle>,
    pub(super) kind: Option<CycleKind>,
    pub(super) params: Option<Params>,
    pub(super) work_offset: Option<[Mm; 3]>,
    pub(super) offer: Option<Offer>,
    pub(super) failure: Option<Failure>,
    /// The words of a refusal that never started a leg.
    pub(super) refusal: Option<String>,
    pub(super) running: bool,
    /// The offer's life: ended by Stop, a lost link, a state other than Idle, a changed offset
    /// or ten minutes without the maker (safety rule b, S14-C4).
    pub(super) life: Life,
    /// The contacts of the last finished cycle: a second run of the same cycle is compared with
    /// them (S14-C3, S14-C8). Kept over a new start, never stored.
    pub(super) earlier: Option<Earlier>,
    /// The second run agreed with the first: a large offset may be applied (S14-C3).
    pub(super) confirmed: bool,
    /// The second run differed with nothing changed: no value, Home offered (S14-C8).
    pub(super) lost: Option<f64>,
    /// The axes whose offer the maker applied (their rows are gone; Check again shows).
    pub(super) applied: BTreeSet<char>,
    /// The axis whose `SetPoint` went out and whose answer has not come: its row waits, and
    /// only a confirmed write moves it to `applied`.
    pub(super) pending: Option<char>,
    /// The work offset of each axis when its row was first asked for (a change makes it stale).
    pub(super) seen: BTreeMap<char, f64>,
}

/// The contact of each axis, machine coordinate, with the cycle that found them.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Earlier {
    pub(super) kind: CycleKind,
    pub(super) zeros: Vec<(char, f64)>,
}

impl ProbeModel {
    /// A finished cycle's offer. A second run of the same cycle is compared with the first: the
    /// two agree (a large offset may then be applied) or the position was lost between them, and
    /// then nothing is offered and no cause is guessed (S14-C3, S14-C8).
    fn take_offer(&mut self, offer: Offer) {
        let zeros: Vec<(char, f64)> = offer
            .zeros
            .iter()
            .map(|z| (z.axis.letter(), z.at.get()))
            .collect();
        let accuracy = Accuracy(LengthMm(offer.repeatability.get()));
        let mut lost = None;
        let mut compared = false;
        if let (Some(before), Some(kind)) = (&self.earlier, self.kind)
            && before.kind == kind
        {
            for (axis, at) in &zeros {
                if let Some((_, first)) = before.zeros.iter().find(|(a, _)| a == axis) {
                    compared = true;
                    if let Drift::PositionLost { difference } = drift(*first, *at, accuracy) {
                        lost = Some(difference.0);
                    }
                }
            }
        }
        // A run that disagrees is lost and so is its comparison: the next run is a first one
        // again and needs its own agreeing second (S14-C3, S14-C8).
        if let Some(kind) = self.kind
            && lost.is_none()
        {
            self.earlier = Some(Earlier { kind, zeros });
        } else {
            self.earlier = None;
        }
        self.confirmed = compared && lost.is_none();
        self.lost = lost;
        if lost.is_none() {
            self.offer = Some(offer);
            self.life.discard();
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum CycleReq {
    Edge {
        axis: String,
        sign: String,
    },
    Z {
        on: String,
    },
    Corner {
        x: String,
        y: String,
    },
    Centre {
        diameter: f64,
        #[serde(default = "yes")]
        inside: bool,
    },
}

fn yes() -> bool {
    true
}

#[derive(Deserialize)]
struct Request {
    cycle: CycleReq,
    #[serde(default)]
    tip_diameter: Option<f64>,
    #[serde(default)]
    max_travel: Option<f64>,
    #[serde(default)]
    tolerance: Option<f64>,
    feed: f64,
    #[serde(default)]
    plate: f64,
    /// Soft travel limits `[[min, max]; 3]` in machine mm, when known.
    #[serde(default)]
    limits: Option<[[f64; 2]; 3]>,
    /// The work zero in machine mm, when known (fixtures are checked only with it).
    #[serde(default)]
    work_offset: Option<[f64; 3]>,
    /// The head's machine position now.
    head: [f64; 3],
    /// The controller's state name: a cycle starts only from Idle (S14-C5).
    #[serde(default)]
    state: Option<String>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Wire {
    Contact {
        at: [f64; 3],
    },
    Moved {
        at: [f64; 3],
    },
    Ended {
        cause: String,
        #[serde(default)]
        text: String,
    },
}

fn sign(text: &str) -> Option<Sign> {
    match text {
        "plus" => Some(Sign::Plus),
        "minus" => Some(Sign::Minus),
        _ => None,
    }
}

fn mm(v: f64) -> Option<Mm> {
    Mm::new(v)
}

fn point(p: [f64; 3]) -> Option<Point> {
    Some([mm(p[0])?, mm(p[1])?, mm(p[2])?])
}

fn kind_of(req: &CycleReq) -> Option<CycleKind> {
    Some(match req {
        CycleReq::Edge { axis, sign: s } => CycleKind::Edge {
            axis: match axis.as_str() {
                "x" => ProbeAxis::X,
                "y" => ProbeAxis::Y,
                _ => return None,
            },
            sign: sign(s)?,
        },
        CycleReq::Z { on } => CycleKind::ZTouch(match on.as_str() {
            "plate" => ZOn::Plate,
            "stock_top" => ZOn::StockTop,
            _ => return None,
        }),
        CycleReq::Corner { x, y } => CycleKind::Corner {
            x: sign(x)?,
            y: sign(y)?,
        },
        CycleReq::Centre { diameter, inside } => CycleKind::Centre {
            approx_diameter: mm(*diameter)?,
            inside: *inside,
        },
    })
}

fn params_of(req: &Request) -> Option<Params> {
    let limits = match req.limits {
        Some(l) => Some([
            (mm(l[0][0])?, mm(l[0][1])?),
            (mm(l[1][0])?, mm(l[1][1])?),
            (mm(l[2][0])?, mm(l[2][1])?),
        ]),
        None => None,
    };
    Some(Params {
        tip_radius: match req.tip_diameter {
            Some(d) => Some(mm(d / 2.0)?),
            None => None,
        },
        max_travel: mm(req.max_travel.unwrap_or(DEFAULT_XY_TRAVEL_MM))?,
        feed: mm(req.feed)?,
        tolerance: mm(req.tolerance.unwrap_or(DEFAULT_TOLERANCE_MM))?,
        plate: mm(req.plate)?,
        limits,
    })
}

/// The connector's own bounds of a leg (`probe_request_refusal`): a cycle whose numbers would
/// hand out a leg the connector refuses does not start.
fn connector_refusal(params: &Params) -> Option<String> {
    probe_request_refusal(Millimetres(params.max_travel.get()), params.feed.get())
        .map(|r| r.to_string())
}

fn cause_of(kind: &str, text: &str) -> Option<EndCause> {
    Some(match kind {
        "no_contact" => EndCause::NoContact(text.to_owned()),
        "closed" => EndCause::Closed,
        "stopped" => EndCause::Stopped,
        "alarm" => EndCause::Alarm(text.to_owned()),
        "lost" => EndCause::Lost,
        "door" => EndCause::Door,
        _ => return None,
    })
}

impl Session {
    pub(super) fn probe_model(&mut self, id: &str) -> &mut ProbeModel {
        self.machine_pane.probes.entry(id.to_owned()).or_default()
    }

    /// The legs of a request as the maker reads them before any press, with the refusal that
    /// would stop the cycle, if any. Starts nothing.
    pub fn machine_probe_plan_json(&mut self, request: &str) -> String {
        let Ok(req) = serde_json::from_str::<Request>(request) else {
            return json!({"error": "Not a probe request"}).to_string();
        };
        let (Some(kind), Some(params), Some(head)) =
            (kind_of(&req.cycle), params_of(&req), point(req.head))
        else {
            return json!({"error": "A number is not usable"}).to_string();
        };
        let refusal = connector_refusal(&params).or_else(|| {
            Cycle::start(kind, params, head)
                .err()
                .map(|e| e.to_string())
        });
        let legs: Vec<Value> = plan(kind, &params)
            .into_iter()
            .map(|l| json!({"label": l.label, "detail": l.detail, "state": "waiting"}))
            .collect();
        // Fixtures are in work coordinates: without the work zero no leg can be checked, so the
        // cycle needs the maker's "Fixtures not checked" row (S16-C10).
        let unchecked =
            req.work_offset.and_then(point).is_none() && !self.probe_keep_outs().is_empty();
        json!({"legs": legs, "refusal": refusal, "fixtures_unchecked": unchecked}).to_string()
    }

    /// Starts the cycle `request` names: `{"started":true,"legs":[..]}` or the refusal, nothing
    /// sent. The maker's checklist and the Start rows are the host's; the cycle runs only on the
    /// presses that follow.
    pub fn machine_probe_start(&mut self, id: &str, request: &str) -> String {
        let Ok(req) = serde_json::from_str::<Request>(request) else {
            return json!({"error": "Not a probe request"}).to_string();
        };
        let (Some(kind), Some(params), Some(head)) =
            (kind_of(&req.cycle), params_of(&req), point(req.head))
        else {
            return json!({"error": "A number is not usable"}).to_string();
        };
        let model = self.probe_model(id);
        let earlier = model.earlier.take();
        *model = ProbeModel {
            earlier,
            ..ProbeModel::default()
        };
        // No probe is read while a job runs or the machine is not idle (S14-C5). A request that
        // names no state is not an idle machine.
        if !state_is_idle(req.state.as_deref()) {
            let refusal = match req.state.as_deref() {
                Some("Running" | "Paused" | "Receiving") => "A job is running",
                None => "The machine's state is not known",
                _ => "The machine is not idle",
            };
            model.refusal = Some(refusal.to_owned());
            return json!({"started": false, "refusal": refusal}).to_string();
        }
        if let Some(refusal) = connector_refusal(&params) {
            model.refusal = Some(refusal.clone());
            return json!({"started": false, "refusal": refusal}).to_string();
        }
        match Cycle::start(kind, params, head) {
            Ok(cycle) => {
                model.cycle = Some(cycle);
                model.kind = Some(kind);
                model.params = Some(params);
                model.work_offset = req.work_offset.and_then(point);
                self.machine_probe_view_json(id)
            }
            Err(refusal) => {
                model.refusal = Some(refusal.to_string());
                json!({"started": false, "refusal": refusal.to_string()}).to_string()
            }
        }
    }

    /// The maker pressed the current leg: the one message to send (`{"send":..}` a `Probe`, or
    /// `{"move":..}` a one-leg path), a refusal naming the fixture or the bound with nothing sent,
    /// or `{}` when no cycle waits for a press (a leg still runs, the cycle is over).
    pub fn machine_probe_press(&mut self, id: &str) -> String {
        let model = self.probe_model(id);
        if model.running {
            // The leg in flight stays the one that runs: a second press changes nothing.
            return "{}".to_owned();
        }
        let Some(cycle) = model.cycle.as_mut() else {
            return "{}".to_owned();
        };
        let actions = cycle.step(CycleEvent::Press);
        self.vetted_actions(id, actions)
    }

    /// The fixtures of the active CNC page, in work coordinates.
    fn probe_keep_outs(&self) -> Vec<KeepOut> {
        self.active_cnc()
            .map(|p| self.cnc_keep_outs(&p))
            .unwrap_or_default()
    }

    /// Checks every leg `actions` would hand out (a press's, and the back-offs and slow seeks
    /// that follow an event) before one goes out: a leg into a fixture's keep-out or outside the
    /// connector's bounds ends the cycle with words and nothing sent (S16-C2, C10).
    fn vetted_actions(&mut self, id: &str, actions: Vec<CycleAction>) -> String {
        let keep = self.probe_keep_outs();
        let model = self.probe_model(id);
        let (Some(cycle), Some(params)) = (model.cycle.as_ref(), model.params) else {
            return self.probe_actions(id, actions);
        };
        let from = cycle.position();
        let leg_no = cycle.leg();
        let tip = params.tip_radius.or(Mm::new(0.0)).unwrap_or(params.feed);
        let work = model.work_offset;
        for action in &actions {
            let to = match action {
                CycleAction::Probe(leg) => {
                    if let Some(refusal) =
                        probe_request_refusal(Millimetres(leg.max_travel.get()), leg.feed.get())
                    {
                        return self.end_refused(id, format!("Leg {leg_no}: {refusal}"));
                    }
                    let mut to = from;
                    let i = leg.axis.index();
                    to[i] = Mm::new(from[i].get() + leg.direction.factor() * leg.max_travel.get())
                        .unwrap_or(from[i]);
                    to
                }
                CycleAction::Retract(r) => r.to,
                _ => continue,
            };
            if let LegCheck::Crosses(name) = check_leg(from, to, work, &keep, tip) {
                return self.end_refused(
                    id,
                    format!("Leg {leg_no} would cross {name} below its top."),
                );
            }
        }
        self.probe_actions(id, actions)
    }

    /// A leg is not handed out: the cycle is over with `words`, the maker repositions and
    /// retries; nothing was sent for it.
    fn end_refused(&mut self, id: &str, words: String) -> String {
        let model = self.probe_model(id);
        *model = ProbeModel {
            refusal: Some(words),
            ..ProbeModel::default()
        };
        let mut out = json!({"refusal": model.refusal});
        out["view"] = serde_json::from_str(&self.machine_probe_view_json(id)).unwrap_or_default();
        out.to_string()
    }

    /// What the controller said about the leg that runs: a contact, the end of a move, or the
    /// end of the cycle from outside. The next message to send, the proposal, or the failure.
    pub fn machine_probe_event(&mut self, id: &str, event: &str) -> String {
        let Ok(wire) = serde_json::from_str::<Wire>(event) else {
            return "{}".to_owned();
        };
        let model = self.probe_model(id);
        let Some(cycle) = model.cycle.as_mut() else {
            return "{}".to_owned();
        };
        let event = match wire {
            Wire::Contact { at } => point(at).map(CycleEvent::Contact),
            Wire::Moved { at } => point(at).map(CycleEvent::Moved),
            Wire::Ended { cause, text } => cause_of(&cause, &text).map(CycleEvent::Ended),
        };
        let Some(event) = event else {
            return "{}".to_owned();
        };
        let actions = cycle.step(event);
        self.vetted_actions(id, actions)
    }

    fn probe_actions(&mut self, id: &str, actions: Vec<CycleAction>) -> String {
        let model = self.probe_model(id);
        let mut out = json!({});
        // A leg runs while a message is out; once its answer led to none, the cycle waits for
        // the next press (or is over).
        model.running = false;
        for action in actions {
            match action {
                CycleAction::Probe(leg) => {
                    model.running = true;
                    out["send"] = json!({
                        "type": "Probe",
                        "axis": leg.axis.letter().to_string(),
                        "direction": if leg.direction == Sign::Plus { "plus" } else { "minus" },
                        "max_travel": leg.max_travel.get(),
                        "feed": leg.feed.get(),
                    });
                }
                CycleAction::Retract(r) => {
                    model.running = true;
                    out["move"] = json!({"to": r.to.map(Mm::get)});
                }
                CycleAction::Offer(offer) => {
                    model.running = false;
                    model.take_offer(offer);
                }
                CycleAction::Failed(f) => {
                    model.running = false;
                    out["failure"] = failure_json(&f);
                    model.failure = Some(f);
                    model.cycle = None;
                }
            }
        }
        out["view"] = serde_json::from_str(&self.machine_probe_view_json(id)).unwrap_or_default();
        out.to_string()
    }

    /// Whether the profile has a Probe section and the numbers it probes with: the Probe switch,
    /// feed and plate thickness of its tool change (`0161` criteria 75 to 77).
    pub fn machine_probe_defaults_json(&self, id: &str) -> String {
        let Some(profile) = self.cnc_profile(id) else {
            return json!({"available": false}).to_string();
        };
        let change = &profile.values.change;
        json!({
            "available": change.probe,
            "feed": change.probe_feed.get(),
            "plate": change.plate.get(),
        })
        .to_string()
    }

    /// Ends the cycle: nothing was applied (Stop, a closed section, a new profile).
    pub fn machine_probe_end(&mut self, id: &str) {
        self.machine_pane.probes.remove(id);
    }
}
