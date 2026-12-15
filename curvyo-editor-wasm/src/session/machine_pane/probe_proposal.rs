//! The Probe section's correction: the offer of a finished cycle through `correct`, the one
//! `SetPoint` that writes it on the maker's press, and what makes it end (`specs/3q0n` slices 14
//! and 16, ADR je51). The numbers and the words are `curvyo-library-core`'s; nothing here reads a
//! probe or sends a message.

use curvyo_cnc_core::probe_cycle::ProbeAxis;
use curvyo_connector_core::{Message, Millimetres, PointKey, PointSet};
use curvyo_library_core::{
    Correction, LengthMm, Measurement, Outcome, clock, clock_is_sane, correct, state_is_idle,
};
use serde::Deserialize;
use serde_json::json;

use super::correction_view::{Outcome as Shown, Row, spoken};
use super::view::Control;
use crate::session::Session;

#[derive(Deserialize)]
struct Ask {
    axis: String,
    key: String,
    old: f64,
    head: [f64; 3],
    #[serde(default)]
    apply: bool,
    /// The host's clock in milliseconds; a request without one is refused (a proposal that cannot
    /// age would live forever), one that is not a time counts as ten minutes passed.
    #[serde(default)]
    now_ms: Option<f64>,
    /// The controller's state name; a proposal exists only for an idle machine, and a missing or
    /// null state is not Idle (S14-C5).
    #[serde(default)]
    state: Option<String>,
    /// The words of a lost link, when there is one.
    #[serde(default)]
    cause: Option<String>,
}

fn mm(v: f64) -> String {
    format!("{v:.3} mm")
}

/// "+7.412 mm" or "\u{2212}7.412 mm" (a true minus sign).
fn difference_text(d: f64) -> String {
    let rounded = (d * 1000.0).round() / 1000.0;
    if rounded < 0.0 {
        format!("\u{2212}{:.3} mm", -rounded)
    } else {
        format!("+{rounded:.3} mm")
    }
}

fn proposal_row(axis: char, key: &str, p: &Correction, confirmed: bool, pending: bool) -> Shown {
    let (old, new) = p.offset().unwrap_or_default();
    let change = difference_text(p.difference().unwrap_or_default());
    let accuracy = format!("\u{b1}{:.3} mm", p.accuracy.0.0);
    let cause = (p.needs_second_entry && !confirmed).then(|| "Probe a second time".to_owned());
    let name = format!("Work zero {axis}");
    Shown {
        kind: "proposal",
        measured_line: Some(format!(
            "Contact at {axis} {} \u{b7} probe \u{b7} repeatability {accuracy}",
            mm(new)
        )),
        differ_line: None,
        announce: Some(format!("Proposal: {name} {}, {change}", mm(new))),
        row: Some(Row {
            name: name.clone(),
            key: format!("{key} {axis}"),
            was: mm(old),
            new: mm(new),
            source: format!("{}, repeatability {accuracy}", p.source.words()),
            aria: format!(
                "{name}, was {}, new {}, {}, {}, repeatability {:.3} millimetres",
                mm(old),
                mm(new),
                spoken(&change).replace(" mm", " millimetres"),
                p.source.words().to_lowercase(),
                p.accuracy.0.0
            ),
            change,
            far: None,
            locked: None,
            press: Control {
                enabled: cause.is_none() && !pending,
                cause,
                busy: pending,
            },
            press_name: format!("Apply {axis} {} to Work zero {key}", mm(new)),
        }),
    }
}

/// The one `SetPoint` of an Apply: the head stands retracted, not at the contact, so the work
/// value of its place is its machine coordinate minus the probed one.
fn set_point(key: PointKey, axis: ProbeAxis, head: [f64; 3], probed: f64) -> serde_json::Value {
    let value = Millimetres(head[axis.index()] - probed);
    let how = match axis {
        ProbeAxis::X => PointSet::ActiveValues {
            x: Some(value),
            y: None,
            z: None,
        },
        ProbeAxis::Y => PointSet::ActiveValues {
            x: None,
            y: Some(value),
            z: None,
        },
        ProbeAxis::Z => PointSet::ActiveValues {
            x: None,
            y: None,
            z: Some(value),
        },
    };
    serde_json::to_value(Message::SetPoint { key, how }).unwrap_or_default()
}

/// The words of a write the connector did not confirm, `None` when it did.
fn write_failure(key: &str, answer: &serde_json::Value) -> Option<String> {
    if answer["kind"].as_str() == Some("written") {
        let outcome = &answer["outcome"];
        return match outcome["result"].as_str() {
            Some("written" | "unchanged") => None,
            Some("locked") => Some(format!("{key} locked, not written.")),
            Some("refused") => Some(format!(
                "{key}: {}.",
                outcome["text"].as_str().unwrap_or("refused")
            )),
            Some("changed") => Some(format!(
                "{key} changed on the controller, not written. Read again."
            )),
            _ => Some(format!("{key} was not written.")),
        };
    }
    Some(
        answer["message"]
            .as_str()
            .filter(|m| !m.is_empty())
            .map_or_else(|| format!("{key} was not written."), str::to_owned),
    )
}

impl Session {
    /// The proposal for one axis of the finished cycle through the correction step as `result`
    /// (UX 14), and, with `apply`, the one `SetPoint` that writes it: the head's fresh position
    /// turns the probed machine coordinate into the work coordinate the controller is told
    /// (`G10 L20`). `request` is `{axis, key, old, head, state, apply}` with `key` the active
    /// system and `old` its offset. Nothing is proposed or applied unless the machine is idle,
    /// the link stands, the offset is the one the proposal was computed from, and ten minutes
    /// have not passed (S14-C4, S14-C5); a large offset needs the second run to agree (S14-C3).
    pub fn machine_probe_proposal_json(&mut self, id: &str, request: &str) -> String {
        let Ok(ask) = serde_json::from_str::<Ask>(request) else {
            return "{}".to_owned();
        };
        let letter = ask
            .axis
            .chars()
            .next()
            .map_or(' ', |c| c.to_ascii_uppercase());
        let Some(now_ms) = ask.now_ms else {
            return json!({
                "result": Shown::empty(),
                "refused": "The request names no clock",
            })
            .to_string();
        };
        // A clock that is not a time ages the proposal out: it is never "no time has passed".
        let clock_ok = clock_is_sane(now_ms);
        let now = clock(now_ms);
        let idle = state_is_idle(ask.state.as_deref());
        let model = self.probe_model(id);
        if let Some(lost) = model.lost {
            return json!({"result": Shown::lost(), "lost": lost}).to_string();
        }
        if model.offer.is_none() {
            return "{}".to_owned();
        }
        if !clock_ok {
            model.offer = None;
            model.life.discard();
            return json!({"expired": true, "result": Shown::empty()}).to_string();
        }
        if !model.life.is_armed() {
            model.life.arm(0.0, now);
        }
        // A changed offset of this axis since the row was first shown makes it stale.
        let was = *model.seen.entry(letter).or_insert(ask.old);
        let stale = (was - ask.old).abs() > 1e-9;
        if !model.life.alive(idle, ask.cause.is_none(), 0.0, Some(now)) || stale {
            let expired = idle && ask.cause.is_none() && !stale;
            model.offer = None;
            model.life.discard();
            return json!({"expired": expired, "result": Shown::empty()}).to_string();
        }
        let Some(offer) = model.offer.clone() else {
            return "{}".to_owned();
        };
        let Some(zero) = offer.zeros.iter().find(|z| z.axis.letter() == letter) else {
            return "{}".to_owned();
        };
        let Ok(key) = ask.key.parse::<PointKey>() else {
            return "{}".to_owned();
        };
        if model.applied.contains(&letter) {
            return json!({"result": Shown::empty()}).to_string();
        }
        let new = zero.at.get();
        let measurement = Measurement::probed_offset(
            LengthMm(ask.old),
            LengthMm(new),
            LengthMm(offer.repeatability.get()),
        );
        let outcome = correct(&measurement);
        let accuracy = offer.repeatability.get();
        let (result, enabled, same) = match &outcome {
            Ok(Outcome::Propose(p)) => {
                let shown = proposal_row(
                    letter,
                    &ask.key,
                    p,
                    model.confirmed,
                    model.pending == Some(letter),
                );
                let ok = shown.row.as_ref().is_some_and(|r| r.press.enabled);
                (shown, ok, false)
            }
            Ok(Outcome::WithinTolerance { .. }) => (
                Shown::within(Some(format!(
                    "Contact at {letter} {} \u{b7} probe \u{b7} repeatability \u{b1}{accuracy:.3} mm",
                    mm(new)
                ))),
                false,
                true,
            ),
            Err(_) => (Shown::empty(), false, true),
        };
        let proposal = match &outcome {
            Ok(Outcome::Propose(p)) => json!({
                "old": ask.old, "new": p.offset().map(|o| o.1), "difference": p.difference(),
                "accuracy": accuracy, "words": p.source.words(),
            }),
            _ => json!({
                "old": ask.old, "new": new, "difference": 0.0, "accuracy": accuracy, "same": same,
            }),
        };
        let mut out = json!({"proposal": proposal, "result": result});
        if ask.apply && enabled && model.pending.is_none() {
            out["set_point"] = set_point(key, zero.axis, ask.head, new);
            // One write in flight: the row waits, shown busy, until the host tells the answer
            // ([`Session::machine_probe_written`]); only a confirmed write spends the axis.
            model.pending = Some(letter);
            out["result"]["row"]["press"] = json!({"enabled": false, "cause": null, "busy": true});
        }
        out.to_string()
    }

    /// The host's answer of the `SetPoint` that `machine_probe_proposal_json` handed out, as
    /// `{"axis":"x","answer":<what the connector answered>}`: only a write the connector confirms
    /// (`written`, or `unchanged` when the controller already held the value) spends the axis'
    /// row. A refusal, a lock, a stale base or a lost answer keeps the row, which can be pressed
    /// again, and says the cause: `{"applied":false,"failure":"..."}`.
    pub fn machine_probe_written(&mut self, id: &str, request: &str) -> String {
        #[derive(Deserialize)]
        struct Written {
            axis: String,
            answer: serde_json::Value,
        }
        let Ok(w) = serde_json::from_str::<Written>(request) else {
            return json!({"applied": false, "failure": "Not written"}).to_string();
        };
        let letter = w
            .axis
            .chars()
            .next()
            .map_or(' ', |c| c.to_ascii_uppercase());
        let key = format!("Work zero {letter}");
        let failure = write_failure(&key, &w.answer);
        let model = self.probe_model(id);
        if model.pending != Some(letter) {
            return json!({"applied": false, "failure": "Nothing was being written"}).to_string();
        }
        model.pending = None;
        if failure.is_none() {
            // One correction per press: this axis's row is spent, the other axes keep theirs.
            model.applied.insert(letter);
            model.seen.remove(&letter);
        }
        json!({"applied": failure.is_none(), "failure": failure}).to_string()
    }
}
