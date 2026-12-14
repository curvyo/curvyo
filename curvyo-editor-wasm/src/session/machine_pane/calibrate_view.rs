//! The Calibrate step as the panel draws it (`specs/3q0n` slice 11, UX 14 and 15): what is shown,
//! what is greyed and why, in the words of the notes. Nothing here changes the step; the
//! proposal's numbers and words come from `curvyo-library-core`, never from the panel.

use curvyo_connector_core::{Leg, SettingKey};
use curvyo_library_core::{Axis, CalPhase, CalResult, Kind, percent_text, steps_text};
use serde::Serialize;

use super::calibrate::CalibrateModel;
use super::enabling::{Link, write_cause};
use super::locks::glyph_words;
use super::test_run::Head;
use super::view::Control;
use crate::session::Session;

#[derive(Debug, Serialize)]
struct Field {
    text: String,
    error: Option<String>,
}

#[derive(Debug, Serialize)]
struct Line {
    id: &'static str,
    text: String,
    checked: bool,
}

#[derive(Debug, Serialize)]
struct LegRow {
    label: String,
    detail: String,
    press: String,
    name: String,
    glyph: &'static str,
    control: Control,
}

/// What Mark needs and why it waits.
struct Plan {
    lines: Vec<Line>,
    rows: Vec<LegRow>,
    cause: Option<String>,
}

#[derive(Debug, Serialize)]
struct Row {
    name: String,
    key: String,
    was: String,
    new: String,
    change: String,
    source: String,
    aria: String,
    far: Option<String>,
    /// The lock sentence: the press is replaced by the lock glyph (UX 14.8).
    locked: Option<String>,
    press: Control,
    press_name: String,
}

#[derive(Debug, Serialize)]
struct Outcome {
    kind: &'static str,
    measured_line: Option<String>,
    row: Option<Row>,
    differ_line: Option<String>,
    announce: Option<String>,
}

#[derive(Debug, Serialize)]
#[allow(clippy::struct_excessive_bools)] // the panel's independent flags, sent as they are
struct View {
    available: bool,
    mill: bool,
    axes: Vec<&'static str>,
    axis: &'static str,
    commanded: Field,
    travel_line: Option<String>,
    power: Field,
    speed: Field,
    lines: Vec<Line>,
    legs: Vec<LegRow>,
    mark: Control,
    mark_name: String,
    measured: Field,
    measured_cause: Option<&'static str>,
    again: Option<Field>,
    result: Outcome,
    phase: &'static str,
    failure: Option<String>,
    summary: String,
    stop: bool,
    check_again: bool,
    /// Why the whole step is greyed (no connection, the browser build).
    cause: Option<String>,
}

fn letter(axis: Axis) -> &'static str {
    match axis {
        Axis::X => "X",
        Axis::Y => "Y",
        Axis::Z => "Z",
    }
}

fn three(v: f64) -> String {
    format!("{v:.3}")
}

fn control(enabled: bool, cause: Option<String>, busy: bool) -> Control {
    Control {
        enabled,
        cause,
        busy,
    }
}

fn leg_rows(
    at: [f64; 3],
    legs: &[Leg],
    axis: Axis,
    length: f64,
    cause: Option<&str>,
) -> Vec<LegRow> {
    legs.iter()
        .enumerate()
        .map(|(i, leg)| {
            let current = i == 0;
            let target = leg.target(at);
            let up = leg.z.is_some() && axis != Axis::Z;
            let (label, press, glyph) = if up {
                (
                    "Spindle off, Z to the top".to_owned(),
                    "Raise Z".to_owned(),
                    "up",
                )
            } else {
                (
                    format!("{} +{} mm", letter(axis), three(length)),
                    format!("Move {} {} mm", letter(axis), trim(length)),
                    if axis == Axis::Z { "up" } else { "move" },
                )
            };
            let (from, to, name) = if up {
                (at[2], target[2], "Z")
            } else {
                let k = axis as usize;
                (at[k], target[k], letter(axis))
            };
            LegRow {
                detail: format!(
                    "From {name} {} to {name} {} machine",
                    three(from),
                    three(to)
                ),
                name: press.clone(),
                label,
                press,
                glyph,
                control: control(current && cause.is_none(), cause.map(str::to_owned), false),
            }
        })
        .collect()
}

/// The cause the machine's state gives for refusing a move (UX 15.4), `None` when it is Idle.
fn state_cause(link: &Link, head: &Head) -> Option<String> {
    if link.state.as_deref() == Some("Alarm") {
        return Some("The machine is in Alarm".to_owned());
    }
    if head.hold {
        return Some("The machine is on hold".to_owned());
    }
    match link.state.as_deref() {
        Some("Homing") => Some("Homing".to_owned()),
        Some("Jogging") => Some("Jogging".to_owned()),
        Some("Idle" | "Ready" | "Done") | None => None,
        Some(_) => Some("A job is running".to_owned()),
    }
}

fn line_text(id: &str, length: f64) -> String {
    match id {
        "lid" => "The lid is closed.".to_owned(),
        "eyes" => "I wear eye protection.".to_owned(),
        "scrap" => "Scrap material is under the head.".to_owned(),
        "hand" => "My hand is on the emergency stop.".to_owned(),
        _ => format!(
            "The {} mm move fits from where the head stands.",
            trim(length)
        ),
    }
}

fn trim(v: f64) -> String {
    three(v)
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}

impl Session {
    /// The Calibrate step of profile `id` as JSON; `ctx` is the link JSON plus the head's facts.
    /// A member and a profile without a machine shape get `{"available":false}`.
    #[must_use]
    pub fn machine_calibrate_view_json(&self, id: &str, ctx: &str) -> String {
        let link: Link = serde_json::from_str(ctx).unwrap_or_default();
        let head: Head = serde_json::from_str(ctx).unwrap_or_default();
        let (Some((kind, _)), true) = (self.shape_of(id), link.owner) else {
            return r#"{"available":false}"#.to_owned();
        };
        let empty = CalibrateModel::default();
        let model = self.machine_pane.calibrations.get(id).unwrap_or(&empty);
        serde_json::to_string(&self.calibrate_view(id, model, &link, &head, kind == Kind::Mill))
            .unwrap_or_else(|_| "null".to_owned())
    }

    fn calibrate_view(
        &self,
        id: &str,
        model: &CalibrateModel,
        link: &Link,
        head: &Head,
        mill: bool,
    ) -> View {
        let run = &model.run;
        let axis = run.axis();
        let key = super::calibrate::key_of(axis);
        let marking = run.phase() == CalPhase::Marking;
        let old = self
            .machine_pane
            .models
            .get(id)
            .and_then(|m| m.read.as_ref())
            .and_then(|r| {
                r.table
                    .get(&key)
                    .and_then(curvyo_connector_core::SettingText::number)
            });
        let commanded = run.commanded();
        let length = commanded.clone().unwrap_or(0.0);
        let cause = link.cause.clone();
        let plan = self.mark_plan(id, model, link, head, mill);
        let travel_line = self.axis_travel(id, axis).map(|t| {
            format!(
                "{} travel {} mm (`${}`)",
                letter(axis),
                trim(t),
                130 + axis as u16
            )
        });
        let unread = old.is_none();
        let measured_error = run.measured_error();
        let result = self.calibrate_result(id, model, link, &key);
        View {
            available: true,
            mill,
            axes: if mill {
                vec!["X", "Y", "Z"]
            } else {
                vec!["X", "Y"]
            },
            axis: letter(axis),
            commanded: Field {
                text: run.commanded_text(),
                error: commanded.err(),
            },
            travel_line,
            power: Field {
                text: model.power.clone().unwrap_or_else(|| "10".to_owned()),
                error: None,
            },
            speed: Field {
                text: model.speed.clone().unwrap_or_else(|| "1,500".to_owned()),
                error: None,
            },
            lines: plan.lines,
            legs: plan.rows,
            mark: control(plan.cause.is_none(), plan.cause, marking),
            mark_name: format!("Mark {} {} mm", letter(axis), three(length)),
            measured: Field {
                text: run.measured_text().to_owned(),
                error: measured_error,
            },
            measured_cause: unread.then_some("Read the settings first"),
            again: again_field(run),
            result,
            phase: if marking {
                "marking"
            } else if model.writing {
                "writing"
            } else {
                "setup"
            },
            failure: model.words.clone(),
            summary: summary_of(model),
            stop: marking,
            check_again: model.done[axis as usize]
                .as_deref()
                .is_some_and(|d| d != "checked"),
            cause,
        }
    }

    /// The checklist, the legs and why Mark is greyed, in the order of UX 15.4.
    fn mark_plan(
        &self,
        id: &str,
        model: &CalibrateModel,
        link: &Link,
        head: &Head,
        mill: bool,
    ) -> Plan {
        let run = &model.run;
        let axis = run.axis();
        let known = head.homed && self.points_rates(id).1.is_some();
        let length = run.commanded().unwrap_or(0.0);
        let lines: Vec<Line> = Session::required_lines(mill, known)
            .into_iter()
            .map(|id| Line {
                id,
                text: line_text(id, length),
                checked: model.checked.contains(id),
            })
            .collect();
        let job = if mill {
            Ok(())
        } else {
            self.calibration_job(id, head).map(|_| ())
        };
        let legs = if mill {
            self.next_legs(id, head)
        } else {
            Ok(Vec::new())
        };
        let cause = link
            .cause
            .clone()
            .or_else(|| state_cause(link, head))
            .or_else(|| (run.phase() == CalPhase::Marking).then(|| "Marking".to_owned()))
            .or_else(|| run.commanded().err())
            .or_else(|| {
                lines
                    .iter()
                    .any(|l| !l.checked)
                    .then(|| "Not everything confirmed".to_owned())
            })
            .or_else(|| legs.as_ref().err().cloned())
            .or_else(|| job.as_ref().err().cloned());
        let rows = match (&legs, head.at) {
            (Ok(legs), Some(at)) => leg_rows(at, legs, axis, length, cause.as_deref()),
            _ => Vec::new(),
        };
        Plan { lines, rows, cause }
    }

    fn calibrate_result(
        &self,
        id: &str,
        model: &CalibrateModel,
        link: &Link,
        key: &SettingKey,
    ) -> Outcome {
        let run = &model.run;
        let axis = letter(run.axis());
        let mut result = Outcome {
            kind: "empty",
            measured_line: None,
            row: None,
            differ_line: None,
            announce: None,
        };
        match run.result() {
            CalResult::Empty => {}
            CalResult::Within => result.kind = "within",
            CalResult::Differ(d) => {
                result.kind = "differ";
                result.differ_line = Some(format!(
                    "The two measurements differ by {} mm, more than \u{b1}0.050 mm. No change proposed.",
                    three(*d)
                ));
            }
            CalResult::Proposal(p) => {
                let (old, new) = p.steps().unwrap_or_default();
                let accuracy = three(p.accuracy.0.0);
                let change = percent_text(p.percent());
                let locked = self
                    .machine_pane
                    .models
                    .get(id)
                    .and_then(|m| m.locks.get(key))
                    .map(glyph_words);
                let cause = write_cause(link)
                    .or_else(|| model.writing.then(|| "Writing".to_owned()))
                    .or_else(|| {
                        p.needs_second_entry
                            .then(|| "Measure a second time".to_owned())
                    });
                let spoken = change
                    .replace('\u{2212}', "minus ")
                    .replace('+', "plus ")
                    .replace(" %", " percent");
                result.kind = "proposal";
                result.measured_line = Some(format!(
                    "Measured {} mm of {} mm \u{b7} typed \u{b7} accuracy \u{b1}{accuracy} mm",
                    three(p.measured.0),
                    three(p.commanded.0)
                ));
                result.announce = Some(format!(
                    "Proposal: {axis} steps per mm {}, {spoken}",
                    steps_text(new)
                ));
                result.row = Some(Row {
                    name: format!("{axis} steps per mm"),
                    key: key.to_string(),
                    was: steps_text(old),
                    new: format!("{} steps/mm", steps_text(new)),
                    source: format!("{}, accuracy \u{b1}{accuracy} mm", p.source.words()),
                    aria: format!(
                        "{axis} steps per mm, was {}, new {} steps per mm, {spoken}, {}, accuracy {} millimetres",
                        steps_text(old),
                        steps_text(new),
                        p.source.words().to_lowercase(),
                        trim(p.accuracy.0.0)
                    ),
                    far: p.far.then(|| {
                        format!(
                            "{} mm is far from what was commanded ({} mm).",
                            three(p.measured.0),
                            three(p.commanded.0)
                        )
                    }),
                    press: control(cause.is_none() && locked.is_none(), cause, model.writing),
                    press_name: format!("Write {axis} steps per mm {}", steps_text(new)),
                    locked,
                    change,
                });
            }
        }
        result
    }
}

/// The second measurement's field, while the core asks for it or says the two differ.
fn again_field(run: &curvyo_library_core::CalibrateRun) -> Option<Field> {
    let asked = match run.result() {
        CalResult::Proposal(p) => p.needs_second_entry,
        CalResult::Differ(_) => true,
        _ => false,
    };
    asked.then(|| Field {
        text: run.again_text().to_owned(),
        error: None,
    })
}

fn summary_of(model: &CalibrateModel) -> String {
    let parts: Vec<String> = ["X", "Y", "Z"]
        .iter()
        .zip(&model.done)
        .filter_map(|(axis, done)| {
            done.as_ref().map(|d| {
                if d == "checked" {
                    format!("{axis} checked")
                } else {
                    format!("{axis} {d}")
                }
            })
        })
        .collect();
    if parts.is_empty() {
        "Not calibrated".to_owned()
    } else {
        parts.join(" \u{b7} ")
    }
}
