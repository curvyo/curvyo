//! The session side of the Calibrate step: the events in, the actions for the app out
//! (`specs/3q0n` slice 11, ADR p4a3, UX 15).
//!
//! The rules are `curvyo-library-core`'s (`correct`, the `CalibrateRun` machine) and
//! `curvyo-connector-core`'s (`mill_legs`, `check_path`); this file brings the controller's last
//! read, the head's place and the travel to them. The proposal lives in the run only: it is never
//! a row of the Settings model, so Settings' Write never carries it (UX D37).

use std::collections::BTreeSet;
use std::time::Duration;

use curvyo_connector_core::{
    MarkAxis, SettingKey, SettingText, SettingWrite, WriteReason, WriteValue,
};
use curvyo_library_core::{
    Axis, CalAction, CalEvent, CalPhase, CalResult, CalibrateRun, Fact, Kind, steps_text,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::enabling::{Link, write_cause};
use super::test_run::Head;
use super::test_run_wire::fact_of;
use crate::session::Session;

/// The air move's feed in mm/min (a **Proposal**: slow enough to mark with a pencil).
pub(super) const MARK_FEED: f64 = 1000.0;

/// One profile's Calibrate step and what belongs to it.
#[derive(Debug, Default)]
pub struct CalibrateModel {
    pub(super) run: CalibrateRun,
    /// The checklist lines the maker ticked; they clear when a Mark ends.
    pub(super) checked: BTreeSet<String>,
    /// The laser's power in percent and speed in mm/min as typed.
    pub(super) power: Option<String>,
    pub(super) speed: Option<String>,
    /// The words of the last failure.
    pub(super) words: Option<String>,
    /// A write of the proposal is in flight.
    pub(super) writing: bool,
    /// The last state and link the run was told, so only a change is an event.
    pub(super) last: Option<Fact>,
    pub(super) lost: bool,
    /// Per axis: the value written, or "checked" after a Within tolerance (the done summary).
    pub(super) done: [Option<String>; 3],
}

/// The event words of the app.
#[derive(Debug, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
enum Wire {
    Axis { axis: String },
    Commanded { text: String },
    Power { text: String },
    Speed { text: String },
    Confirm { line: String, on: bool },
    Mark,
    PathEnded,
    PathStopped { text: Option<String> },
    Measured { text: String },
    Again { text: String },
    Write,
    Written { answer: Value },
    Stop,
    Back,
}

pub(super) fn axis_letter(axis: Axis) -> &'static str {
    match axis {
        Axis::X => "X",
        Axis::Y => "Y",
        Axis::Z => "Z",
    }
}

pub(super) fn axis_of(word: &str) -> Option<Axis> {
    match word {
        "X" => Some(Axis::X),
        "Y" => Some(Axis::Y),
        "Z" => Some(Axis::Z),
        _ => None,
    }
}

pub(super) fn mark_axis(axis: Axis) -> MarkAxis {
    match axis {
        Axis::X => MarkAxis::X,
        Axis::Y => MarkAxis::Y,
        Axis::Z => MarkAxis::Z,
    }
}

/// `$100` to `$102`.
pub(super) fn key_of(axis: Axis) -> SettingKey {
    SettingKey::of(100 + axis as u16)
}

/// Feeds one event to the run and turns its actions into JSON.
fn feed(model: &mut CalibrateModel, event: CalEvent, now: Duration, out: &mut Vec<Value>) {
    for action in model.run.step(event, now) {
        match action {
            CalAction::Cancel => out.push(json!({"do": "cancel"})),
        }
    }
}

impl CalibrateModel {
    fn index(&self) -> usize {
        self.run.axis() as usize
    }
}

impl Session {
    /// The last read's number for `key`; only the read, never an edit (S11-C1).
    pub(super) fn read_number(&self, id: &str, key: &SettingKey) -> Option<f64> {
        self.machine_pane
            .models
            .get(id)?
            .read
            .as_ref()?
            .table
            .get(key)
            .and_then(SettingText::number)
    }

    /// The span of `axis` from the last read's travel.
    pub(super) fn axis_travel(&self, id: &str, axis: Axis) -> Option<f64> {
        let travel = self.points_rates(id).1?;
        match axis {
            Axis::X => Some(travel.max[0] - travel.min[0]),
            Axis::Y => Some(travel.max[1] - travel.min[1]),
            Axis::Z => travel.z.map(|[low, high]| high - low),
        }
    }

    pub(super) fn calibrate_allowed(&self, id: &str, link: &Link) -> bool {
        link.owner && self.shape_of(id).is_some()
    }

    /// What the controller says now goes into the run: the axis's value and travel, the state.
    fn calibrate_context(&mut self, id: &str, link: &Link, head: &Head, now: Duration) {
        let axis = self
            .machine_pane
            .calibrations
            .get(id)
            .map_or(Axis::X, |m| m.run.axis());
        let old = self.read_number(id, &key_of(axis));
        let travel = self.axis_travel(id, axis);
        let fact = fact_of(link, head);
        let model = self.calibrate_model(id);
        model.run.step(CalEvent::Context { old, travel }, now);
        // Only a change is an event: a repeated Ready would compute the proposal again and wipe
        // a second measurement, a repeated Busy would drop what was typed.
        if model.last != Some(fact) {
            model.last = Some(fact);
            model.run.step(CalEvent::StateChanged(fact), now);
        }
        let lost = link.cause.is_some();
        if lost && !model.lost {
            model.run.step(CalEvent::Lost, now);
        }
        model.lost = lost;
        model.writing = model.writing && !lost;
    }

    /// A change of state, link or the clock told to the step: the actions it asks for.
    pub fn machine_calibrate_sync(&mut self, id: &str, ctx: &str, now_ms: i64) -> String {
        let link: Link = serde_json::from_str(ctx).unwrap_or_default();
        let head: Head = serde_json::from_str(ctx).unwrap_or_default();
        if !self.calibrate_allowed(id, &link) {
            return json!({"actions": []}).to_string();
        }
        let before = self.marking(id);
        self.calibrate_context(
            id,
            &link,
            &head,
            Duration::from_millis(u64::try_from(now_ms).unwrap_or(0)),
        );
        let cancel = before && !self.marking(id);
        json!({"actions": if cancel { vec![json!({"do": "cancel"})] } else { Vec::new() }})
            .to_string()
    }

    fn marking(&self, id: &str) -> bool {
        self.machine_pane
            .calibrations
            .get(id)
            .is_some_and(|m| m.run.phase() == CalPhase::Marking)
    }

    /// One event of the app; the actions to do as `{"actions":[..]}`, `{}` for an event that is
    /// not one.
    pub fn machine_calibrate_event(
        &mut self,
        id: &str,
        event: &str,
        ctx: &str,
        now_ms: i64,
    ) -> String {
        let link: Link = serde_json::from_str(ctx).unwrap_or_default();
        let head: Head = serde_json::from_str(ctx).unwrap_or_default();
        let (Ok(wire), true) = (
            serde_json::from_str::<Wire>(event),
            self.calibrate_allowed(id, &link),
        ) else {
            return "{}".to_owned();
        };
        let now = Duration::from_millis(u64::try_from(now_ms).unwrap_or(0));
        self.calibrate_context(id, &link, &head, now);
        let mut out = Vec::new();
        let mill = self.shape_of(id).is_some_and(|(k, _)| k == Kind::Mill);
        match wire {
            Wire::Axis { axis } => {
                if let Some(axis) = axis_of(&axis).filter(|a| *a != Axis::Z || mill) {
                    let model = self.calibrate_model(id);
                    feed(model, CalEvent::Pick(axis), now, &mut out);
                    model.checked.clear();
                    model.words = None;
                    self.calibrate_context(id, &link, &head, now);
                }
            }
            Wire::Commanded { text } => {
                let model = self.calibrate_model(id);
                model.words = None;
                feed(model, CalEvent::Commanded(text), now, &mut out);
            }
            Wire::Power { text } => self.calibrate_model(id).power = Some(text),
            Wire::Speed { text } => self.calibrate_model(id).speed = Some(text),
            Wire::Confirm { line, on } => {
                let model = self.calibrate_model(id);
                if on {
                    model.checked.insert(line);
                } else {
                    model.checked.remove(&line);
                }
            }
            Wire::Mark => out.extend(self.press_mark(id, &link, &head, now)),
            Wire::PathEnded => {
                let model = self.calibrate_model(id);
                model.checked.clear();
                feed(model, CalEvent::MarkEnded, now, &mut out);
            }
            Wire::PathStopped { text } => {
                let model = self.calibrate_model(id);
                model.words = text;
                model.checked.clear();
                feed(model, CalEvent::MarkEnded, now, &mut out);
            }
            Wire::Measured { text } => {
                let model = self.calibrate_model(id);
                model.words = None;
                feed(model, CalEvent::Measured(text), now, &mut out);
                self.note_checked(id);
            }
            Wire::Again { text } => feed(
                self.calibrate_model(id),
                CalEvent::Again(text),
                now,
                &mut out,
            ),
            Wire::Write => out.extend(self.press_write(id, &link)),
            Wire::Written { answer } => self.take_written(id, &answer, now_ms),
            Wire::Stop => {
                let model = self.calibrate_model(id);
                model.words = Some("Stopped".to_owned());
                model.checked.clear();
                feed(model, CalEvent::Stop, now, &mut out);
            }
            Wire::Back => feed(self.calibrate_model(id), CalEvent::Back, now, &mut out),
        }
        json!({"actions": out}).to_string()
    }

    fn calibrate_model(&mut self, id: &str) -> &mut CalibrateModel {
        self.machine_pane
            .calibrations
            .entry(id.to_owned())
            .or_default()
    }

    /// A measurement within tolerance marks the axis "checked" in the done summary.
    fn note_checked(&mut self, id: &str) {
        let Some(model) = self.machine_pane.calibrations.get_mut(id) else {
            return;
        };
        if model.run.result() == &CalResult::Within {
            let at = model.index();
            model.done[at] = Some("checked".to_owned());
        }
    }

    /// Mark: refused with its cause, or the action to move (a mill's leg) or to send the job (a
    /// laser's ticks).
    fn press_mark(&mut self, id: &str, link: &Link, head: &Head, now: Duration) -> Option<Value> {
        let mill = self.shape_of(id).is_some_and(|(k, _)| k == Kind::Mill);
        let known = head.homed && self.points_rates(id).1.is_some();
        let planned = if mill {
            self.next_legs(id, head).map(|_| None)
        } else {
            self.calibration_job(id, head).map(Some)
        };
        let model = self.calibrate_model(id);
        let confirmed = Self::required_lines(mill, known)
            .iter()
            .all(|l| model.checked.contains(*l));
        let refusal = link
            .cause
            .clone()
            .or_else(|| model.run.mark_refusal())
            .or_else(|| (!confirmed).then(|| "Not everything confirmed".to_owned()))
            .or_else(|| planned.clone().err());
        if let Some(why) = refusal {
            model.words = Some(why);
            return None;
        }
        model.words = None;
        model.run.step(CalEvent::MarkPressed, now);
        match planned {
            Ok(Some((name, text))) => Some(
                json!({"do": "job", "name": name, "text": text, "dialect": "gcode", "mode": "laser"}),
            ),
            _ => Some(json!({"do": "move"})),
        }
    }

    /// Write of the proposal row: slice 1's `WriteSettings` for that key alone, with `base`.
    fn press_write(&mut self, id: &str, link: &Link) -> Option<Value> {
        let cause = write_cause(link);
        let axis = self.machine_pane.calibrations.get(id)?.run.axis();
        let key = key_of(axis);
        let locked = self
            .machine_pane
            .models
            .get(id)
            .is_some_and(|m| m.locks.contains_key(&key));
        let base = self
            .machine_pane
            .models
            .get(id)
            .and_then(|m| m.read.as_ref())
            .and_then(|r| r.table.get(&key))
            .cloned();
        let model = self.machine_pane.calibrations.get_mut(id)?;
        let CalResult::Proposal(p) = model.run.result().clone() else {
            return None;
        };
        if locked || cause.is_some() || p.needs_second_entry || model.writing {
            return None;
        }
        let (_, new) = p.steps()?;
        let value = WriteValue::new(&steps_text(new)).ok()?;
        model.writing = true;
        let row = SettingWrite { key, value, base };
        // The one log line names the kind and the measured length (S14-C4).
        let reason = WriteReason::calibration_of(p.measured.0);
        Some(json!({"do": "write", "rows": [row], "reason": reason}))
    }

    /// The answer of the write the app did: the table goes into the Settings model; a stale
    /// proposal, a lock or a refusal is the failure line, and only a confirmed write (or a stale one) spends the proposal.
    fn take_written(&mut self, id: &str, answer: &Value, now_ms: i64) {
        let axis = self
            .machine_pane
            .calibrations
            .get(id)
            .map_or(Axis::X, |m| m.run.axis());
        let key = key_of(axis);
        let mut words = None;
        let mut written = None;
        let mut stale = false;
        if answer["kind"].as_str() == Some("written") {
            let results: Vec<curvyo_connector_core::SettingResult> =
                serde_json::from_value(answer["results"].clone()).unwrap_or_default();
            let table_before = self.read_number(id, &key);
            self.machine_settings_take_written(
                id,
                &json!({"results": answer["results"], "table": answer["table"]}).to_string(),
                now_ms,
            );
            for r in &results {
                use curvyo_connector_core::WriteOutcome as O;
                match &r.outcome {
                    O::Written => written = self.read_number(id, &key).map(steps_text),
                    O::Changed => {
                        stale = true;
                        let now = self
                            .read_number(id, &key)
                            .map_or_else(String::new, steps_text);
                        let was = table_before.map_or_else(String::new, steps_text);
                        words = Some(format!(
                            "Not written: {key} is now {now} on the controller; this proposal was computed from {was}. Measure again."
                        ));
                    }
                    O::Locked => words = Some(format!("{key} locked, not changed.")),
                    O::Refused { text } => words = Some(format!("{key}: {text}.")),
                    _ => {}
                }
            }
        } else {
            words = answer["message"]
                .as_str()
                .map(str::to_owned)
                .or_else(|| Some("Not written".to_owned()));
        }
        let Some(model) = self.machine_pane.calibrations.get_mut(id) else {
            return;
        };
        model.writing = false;
        model.words = words;
        let written_ok = written.is_some();
        if let Some(text) = written {
            let at = model.index();
            model.done[at] = Some(text);
        }
        // Only a write the connector confirmed spends the proposal (the Was of the next one is
        // the read), and a `Changed` one, which is stale by definition (measure again). A refusal,
        // a lock or a lost answer keeps the row with its cause in the failure line; it can be
        // pressed again.
        if written_ok || stale {
            model.run.step(CalEvent::Done, Duration::ZERO);
        }
    }
}
