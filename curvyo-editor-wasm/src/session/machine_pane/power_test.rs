//! The session side of the Set up tab's Power step: the fire sequence, the readings, the curve and
//! the scale proposal (`specs/3q0n` slice 12, ADR p4a3, UX 16).
//!
//! The rules are `curvyo-laser-core`'s (`PowerRun`, `linearity`, `PowerTest`) and
//! `curvyo-library-core`'s (`correct`); this file brings the link, the profile and the head to
//! them. Nothing fires without a press, nothing is sent but the host's `FireTest`, and the
//! measured scale reaches the head only on the maker's press, never the controller (S12-C10).

use std::time::Duration;

use curvyo_connector_core::FireOutcome;
use curvyo_laser_core::power_ramp::{
    CHECKS, CURVE_STEPS, Ended, GateFacts, PowerRun, PowerTest, linearity, step_percent,
};
use curvyo_library_core::{Life, clock};
use serde::Deserialize;
use serde_json::{Value, json};

use super::power_scale::{Scaled, scale_json};
use crate::session::Session;
use crate::session::test_grid::{ramp_line, ramp_squares};

/// What the app knows of the link and the controller for the step.
#[derive(Debug, Default, Deserialize)]
#[allow(clippy::struct_excessive_bools)] // the panel's independent flags, read as they come
pub(super) struct Ctx {
    #[serde(default)]
    pub(super) cause: Option<String>,
    #[serde(default)]
    pub(super) state: Option<String>,
    #[serde(default)]
    owner: bool,
    /// The controller reports a door state (`Door`, `Pn:D`).
    #[serde(default)]
    door: bool,
    /// No status of the controller has reached the app. Its age, the pins and `$32` are the
    /// connector's to check at the wire; its refusal reads in the failure line.
    #[serde(default)]
    no_status: bool,
    /// The host's clock in milliseconds; without it a proposal does not age.
    #[serde(default)]
    pub(super) now_ms: Option<f64>,
}

impl Ctx {
    fn facts(&self, supported: bool) -> GateFacts<'_> {
        GateFacts {
            owner: self.owner,
            supported,
            link_cause: self.cause.as_deref(),
            state: self.state.as_deref(),
            door_open: self.door,
            no_status: self.no_status,
        }
    }
}

/// One profile's Power step.
#[derive(Debug)]
pub struct PowerModel {
    pub(super) run: PowerRun,
    /// The connector knows `FireTest`; false after an `UnknownType` answer.
    pub(super) supported: bool,
    pub(super) floor: Option<f64>,
    pub(super) saturation: Option<f64>,
    /// The scale proposal's life: armed by the maker's reading at full power, ended by Back,
    /// Stop, a lost link, a state other than Idle, a changed power or ten minutes (S14-C4).
    pub(super) life: Life,
    /// The second reading of the full-power step, as typed (S14-C3).
    pub(super) again: String,
    /// The two readings differ by this many watts: nothing is proposed.
    pub(super) differ: Option<f64>,
    /// The scale was used: the full-power step's press reads Check again (S14-C6).
    pub(super) checking: bool,
}

impl Default for PowerModel {
    fn default() -> Self {
        Self {
            run: PowerRun::default(),
            supported: true,
            floor: None,
            saturation: None,
            life: Life::default(),
            again: String::new(),
            differ: None,
            checking: false,
        }
    }
}

/// The event words of the app.
#[derive(Debug, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
enum Wire {
    Check { index: usize, on: bool },
    Duration { text: String },
    Reading { step: usize, text: String },
    Commit,
    Fire,
    StartOver,
    Ended { answer: Value },
    Status { idle: bool },
    PickFloor { percent: Option<f64> },
    PickSaturation { percent: Option<f64> },
    UseScale,
    Again { text: String },
    Back,
}

/// A reading as the record keeps it and the field shows it.
fn shown(watts: f64) -> String {
    format!("{watts}")
}

/// The ends the host can tell: the connector's `FireEnded`, an error or an old connector.
fn ended_of(answer: &Value) -> Ended {
    match answer.get("kind").and_then(Value::as_str) {
        Some("ended") => match serde_json::from_value::<FireOutcome>(
            answer.get("outcome").cloned().unwrap_or(Value::Null),
        ) {
            Ok(FireOutcome::Done) => Ended::Done,
            Ok(FireOutcome::Stopped) => Ended::Stopped,
            Ok(FireOutcome::Failed { detail }) => Ended::Failed(detail),
            Ok(FireOutcome::Refused { detail }) => Ended::Refused(detail),
            Ok(FireOutcome::Lost) | Err(_) => Ended::Lost,
        },
        Some("unsupported") => Ended::Refused("This connector cannot fire a test".to_owned()),
        Some("error") => Ended::Refused(
            answer
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("The connector refused the step")
                .to_owned(),
        ),
        _ => Ended::Lost,
    }
}

impl Session {
    pub(super) fn power_model(&mut self, id: &str) -> &mut PowerModel {
        if !self.machine_pane.powers.contains_key(id) {
            let stored = self
                .manufacturing
                .machine
                .profiles
                .find(id)
                .map(|p| p.power_test)
                .unwrap_or_default();
            let mut model = PowerModel {
                floor: stored.floor,
                saturation: stored.saturation,
                ..PowerModel::default()
            };
            for (step, watts) in stored.curve.iter().enumerate() {
                if let Some(w) = watts {
                    model.run.set_reading(step, &shown(*w));
                }
            }
            self.machine_pane.powers.insert(id.to_owned(), model);
        }
        self.machine_pane.powers.entry(id.to_owned()).or_default()
    }

    /// The profile's maximum `S`, and whether it is the maker's own laser machine.
    fn power_profile(&self, id: &str) -> Option<u32> {
        let profile = self.manufacturing.machine.profiles.find(id)?;
        Some(u32::from(profile.values.max_power.get()))
    }

    /// The active head, its name and its watts: the page's pick when the page uses this machine,
    /// else the first head; `None` when the machine has no head with a power.
    fn power_head(&self, id: &str) -> Option<(usize, String, f64)> {
        let profile = self.manufacturing.machine.profiles.find(id)?;
        let pick = self
            .active_copy()
            .and_then(|a| a.read.copy.active_head.clone());
        let heads = &profile.values.heads;
        let index = pick
            .and_then(|pick| heads.iter().position(|h| h.id == pick))
            .or_else(|| (!heads.is_empty()).then_some(0))?;
        let head = heads.get(index)?;
        Some((index, head.name.clone(), head.optical_power?.watts()))
    }

    /// Keeps the results in the profile record: a plain library write, no history step.
    fn store_power_test(&mut self, id: &str, now_ms: i64) {
        let Some(model) = self.machine_pane.powers.get(id) else {
            return;
        };
        let mut test = PowerTest {
            floor: model.floor,
            saturation: model.saturation,
            curve: [None; CURVE_STEPS],
        };
        for (slot, watts) in test.curve.iter_mut().zip(model.run.watts()) {
            *slot = watts.map(|w| w.0);
        }
        let machine = &mut self.manufacturing.machine;
        if let Some(write) = machine.profiles.set_power_test(id, test, now_ms) {
            machine.push_library_write(write);
        }
    }

    /// The Power step of profile `id` as JSON (UX 16); `ctx` is the link JSON plus `door`
    /// and `no_status`. A member and a machine that is not a laser get
    /// `{"available":false}`.
    pub fn machine_power_view_json(&mut self, id: &str, ctx: &str) -> String {
        let ctx: Ctx = serde_json::from_str(ctx).unwrap_or_default();
        let Some(s_max) = self.power_profile(id).filter(|_| ctx.owner) else {
            return json!({"available": false}).to_string();
        };
        let head = self.power_head(id);
        let place_cause = self.ramp_place_cause(id);
        let placed = self.placed_ramp(id);
        let ramp_json = |floor: Option<f64>, saturation: Option<f64>| {
            let test = PowerTest {
                floor,
                saturation,
                curve: [None; CURVE_STEPS],
            };
            json!({
                "line": ramp_line(placed.as_ref()),
                "squares": placed.as_ref().map(ramp_squares).unwrap_or_default(),
                "place": {"enabled": place_cause.is_none(), "cause": place_cause},
                "floor": floor,
                "saturation": saturation,
                "picks": test.picks_line(head.as_ref().map(|h| h.2)),
            })
        };
        let model = self.power_model(id);
        let now = ctx.now_ms.map(clock);
        let scaled = head.as_ref().map_or_else(Scaled::empty, |(_, name, old)| {
            scale_json(model, &ctx, name, *old, now)
        });
        let (result, again) = (scaled.result, scaled.again);
        let ramp = ramp_json(model.floor, model.saturation);
        let run = &model.run;
        let facts = ctx.facts(model.supported);
        let cause = run.cause(&facts);
        let current = run.current();
        let duration_text = run.duration_text().to_owned();
        let seconds = run.duration_ms().map_or_else(
            |_| duration_text.clone(),
            |ms| format!("{:.1}", f64::from(ms) / 1000.0),
        );
        let steps: Vec<Value> = (0..CURVE_STEPS)
            .map(|i| {
                let percent = step_percent(i);
                let s =
                    (u64::from(s_max) * u64::from(percent) / 100).clamp(1, u64::from(s_max.max(1)));
                json!({
                    "n": i + 1,
                    "percent": percent,
                    "s": s,
                    "reading": run.readings()[i],
                    "error": run.reading_error(i).map(|e| e.to_string()),
                    "fired": run.fired(i),
                    "current": current == Some(i),
                    "watts": run.watts()[i].map(|w| w.0),
                })
            })
            .collect();
        let lin = linearity(&run.watts());
        let linearity_json = lin.error_percent.map(|e| {
            let at = lin.worst_step.map_or(0, step_percent);
            json!({
                "percent": e, "at": at,
                "text": format!("Linearity error {e:.1} % (at {at} %)"),
            })
        });
        let summary = match (model.floor, run.watts().iter().flatten().count()) {
            (Some(f), n) if n > 0 => format!("Marks from {f} % · curve of {n} readings"),
            (Some(f), _) => format!("Marks from {f} %"),
            (None, n) if n > 0 => format!("Curve of {n} readings"),
            _ => "Not tested".to_owned(),
        };
        json!({
            "available": true,
            "supported": model.supported,
            "checks": CHECKS.iter().enumerate().map(|(i, text)| json!({"text": text, "on": run.checks()[i]})).collect::<Vec<_>>(),
            "duration": {"text": duration_text, "error": run.duration_ms().err()},
            "steps": steps,
            "fire": {
                "enabled": cause.is_none(),
                "cause": cause,
                "label": current.map(|i| format!("Fire {} % for {seconds} s", step_percent(i))),
            },
            "firing": matches!(run.phase(), curvyo_laser_core::power_ramp::Phase::Firing(_)),
            "unconfirmed": run.unconfirmed(),
            "words": run.words(),
            "started": (0..CURVE_STEPS).any(|i| run.fired(i)),
            "linearity": linearity_json,
            "result": result,
            "again": again,
            "check_again": model.checking && !run.fired(CURVE_STEPS - 1),
            "ramp": ramp,
            "floor": model.floor,
            "saturation": model.saturation,
            "summary": summary,
        })
        .to_string()
    }

    /// One event of the step; `{"actions":[..]}`: `fire` is the one thing the host does.
    pub fn machine_power_event(&mut self, id: &str, event: &str, ctx: &str, now_ms: i64) -> String {
        let ctx: Ctx = serde_json::from_str(ctx).unwrap_or_default();
        let Ok(event) = serde_json::from_str::<Wire>(event) else {
            return "{}".to_owned();
        };
        let Some(s_max) = self.power_profile(id).filter(|_| ctx.owner) else {
            return json!({"actions": []}).to_string();
        };
        let mut actions: Vec<Value> = Vec::new();
        let head = self.power_head(id);
        let at = Duration::from_millis(u64::try_from(now_ms).unwrap_or(0));
        let model = self.power_model(id);
        let mut store = false;
        match event {
            Wire::Check { index, on } => model.run.set_check(index, on),
            Wire::Duration { text } => model.run.set_duration(&text),
            Wire::Reading { step, text } => {
                model.run.set_reading(step, &text);
                // The reading at full power is a new measurement: it arms a proposal from the
                // head's power now and drops the old second entry (S14-C3, S14-C4).
                if step == CURVE_STEPS - 1 {
                    model.again.clear();
                    model.differ = None;
                    match head {
                        Some((_, _, old)) => model.life.arm(old, at),
                        None => model.life.discard(),
                    }
                }
            }
            Wire::Again { text } => {
                model.again = text;
                model.differ = None;
                model.life.touch(at);
            }
            Wire::Commit => store = true,
            Wire::Fire => {
                let facts = ctx.facts(model.supported);
                if let Some(order) = model.run.fire(s_max, &facts) {
                    actions.push(json!({
                        "do": "fire", "s": order.s, "dwell_ms": order.dwell_ms, "step": order.step,
                    }));
                }
            }
            Wire::StartOver => model.run.start_over(),
            Wire::Ended { answer } => {
                if answer.get("kind").and_then(Value::as_str) == Some("unsupported") {
                    model.supported = false;
                }
                let ended = ended_of(&answer);
                if !matches!(ended, Ended::Done) {
                    // A step that did not end by itself: no proposal outlives it (safety rule b).
                    model.life.discard();
                }
                model.run.ended(ended);
            }
            Wire::Status { idle } => model.run.status(idle, None),
            Wire::PickFloor { percent } => {
                let pick = percent.filter(|p| p.is_finite() && (0.0..=100.0).contains(p));
                match (pick, model.saturation) {
                    (Some(floor), Some(saturation)) if floor >= saturation => model.run.say(
                        format!(
                            "Not stored: the lowest power that marks ({floor} %) has to be below where it stops getting darker ({saturation} %)."
                        ),
                    ),
                    _ => {
                        model.floor = pick;
                        store = true;
                    }
                }
            }
            Wire::PickSaturation { percent } => {
                let pick = percent.filter(|p| p.is_finite() && (0.0..=100.0).contains(p));
                match (model.floor, pick) {
                    (Some(floor), Some(saturation)) if floor >= saturation => model.run.say(
                        format!(
                            "Not stored: the power where it stops getting darker ({saturation} %) has to be above the lowest power that marks ({floor} %)."
                        ),
                    ),
                    _ => {
                        model.saturation = pick;
                        store = true;
                    }
                }
            }
            Wire::UseScale => self.use_scale(id, &ctx, head.as_ref(), at, now_ms),
            Wire::Back => {
                model.life.discard();
                model.again.clear();
                model.differ = None;
                model.checking = false;
                model.run.leave();
                if model.run.phase() != curvyo_laser_core::power_ramp::Phase::Ready {
                    actions.push(json!({"do": "stop"}));
                }
            }
        }
        if store {
            self.store_power_test(id, now_ms);
        }
        json!({"actions": actions}).to_string()
    }
}
