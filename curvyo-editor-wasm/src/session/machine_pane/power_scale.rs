//! The Power step's scale proposal through `correct`: armed by the maker's reading at full power,
//! asked for a second reading above 5 %, and discarded by the events of safety rule (b)
//! (`specs/3q0n` slices 12 and 14, ADR je51). It words nothing of its own: the rows come from
//! `curvyo-library-core`.

use std::time::Duration;

use curvyo_laser_core::power_ramp::full_power_reading;
use curvyo_library_core::{
    Correction, Measurement, Outcome, SecondError, Watts, correct, percent_text, second_entry,
    state_is_idle,
};
use serde_json::{Value, json};

use super::correction_view::{Outcome as Shown, Row, spoken};
use super::power_test::{Ctx, PowerModel};
use super::view::Control;
use crate::session::Session;

/// What the reading came to.
pub(super) enum Scale {
    /// Nothing armed, or not a reading.
    None,
    /// The head already has this power, within the meter's accuracy.
    Within,
    /// A proposal; `needs_second_entry` says whether a second reading is still asked.
    Propose(Correction),
    /// The two readings differ by this many watts: nothing is proposed.
    Differ(f64),
}

/// The scale of the reading at full power against the head's power `old` now, after the guards:
/// a proposal exists only for an idle, linked machine, from the power it was computed from, and
/// for ten minutes (S14-C4, S14-C5).
pub(super) fn scale_outcome(
    model: &mut PowerModel,
    ctx: &Ctx,
    old: f64,
    now: Option<Duration>,
) -> Scale {
    if let Some(d) = model.differ {
        return Scale::Differ(d);
    }
    let idle = state_is_idle(ctx.state.as_deref());
    if !model.life.alive(idle, ctx.cause.is_none(), old, now) {
        return Scale::None;
    }
    let Some(reading) = full_power_reading(&model.run.watts()) else {
        return Scale::None;
    };
    let meter = |watts: Watts| Measurement::meter_watts(Watts(old), watts);
    match correct(&meter(reading)) {
        Ok(Outcome::WithinTolerance { .. }) => Scale::Within,
        Ok(Outcome::Propose(p)) if p.needs_second_entry => {
            let again = model.again.trim().replace(',', ".").parse::<f64>().ok();
            match again.map(|a| second_entry(&p, &meter(Watts(a)))) {
                Some(Ok(agreed)) => Scale::Propose(agreed),
                Some(Err(SecondError::Disagree { difference })) => {
                    model.life.discard();
                    model.differ = Some(difference.0);
                    Scale::Differ(difference.0)
                }
                _ => Scale::Propose(p),
            }
        }
        Ok(Outcome::Propose(p)) => Scale::Propose(p),
        Err(_) => Scale::None,
    }
}

/// The result and the second-reading field of the view.
pub(super) struct Scaled {
    pub(super) result: Value,
    pub(super) again: Option<Value>,
}

impl Scaled {
    pub(super) fn empty() -> Self {
        Self {
            result: json!(Shown::empty()),
            again: None,
        }
    }
}

/// The correction step's result of the power scale (UX 14, 16.7).
pub(super) fn scale_json(
    model: &mut PowerModel,
    ctx: &Ctx,
    head: &str,
    old: f64,
    now: Option<Duration>,
) -> Scaled {
    let again = |text: &str| Some(json!({"text": text, "error": null}));
    match scale_outcome(model, ctx, old, now) {
        Scale::None => Scaled::empty(),
        Scale::Within => Scaled {
            result: json!(Shown::within(None)),
            again: None,
        },
        Scale::Differ(d) => Scaled {
            result: json!(Shown::differ(format!(
                "The two readings differ by {d:.1} W. No change proposed."
            ))),
            again: again(&model.again),
        },
        Scale::Propose(p) => {
            let asked = p.needs_second_entry.then(|| model.again.clone());
            Scaled {
                result: json!(proposal(head, &p)),
                again: asked.as_deref().and_then(again),
            }
        }
    }
}

fn proposal(head: &str, p: &Correction) -> Shown {
    let (old, new) = p.watts().unwrap_or_default();
    let (was, now) = (format!("{old:.1} W"), format!("{new:.1} W"));
    let change = percent_text(p.percent());
    let accuracy = format!("{:.1} W", p.accuracy.0.0);
    let cause = p
        .needs_second_entry
        .then(|| "Measure a second time".to_owned());
    Shown {
        kind: "proposal",
        measured_line: None,
        differ_line: None,
        announce: Some(format!("Proposed power of {head}: {now}")),
        row: Some(Row {
            name: format!("{head} power"),
            key: "optical power".to_owned(),
            was: was.clone(),
            new: now.clone(),
            source: format!("{}, accuracy \u{b1}{accuracy}", p.source.words()),
            aria: format!(
                "Power of {head}, was {was}, new {now}, {}, {}, accuracy {accuracy}",
                spoken(&change),
                p.source.words().to_lowercase()
            ),
            change,
            far: None,
            locked: None,
            press: Control {
                enabled: cause.is_none(),
                cause,
                busy: false,
            },
            press_name: format!("Use {now} as the power of {head}"),
        }),
    }
}

impl Session {
    /// The press of Use: the proposal as it stands now goes to the head's power and nowhere else
    /// (S12-C10), only for an idle machine, a live link, an unchanged power and, above 5 %, an
    /// agreeing second reading (S14-C3 to C5). Then the full-power step is offered once more.
    pub(super) fn use_scale(
        &mut self,
        id: &str,
        ctx: &Ctx,
        head: Option<&(usize, String, f64)>,
        at: Duration,
        now_ms: i64,
    ) {
        let Some((index, _, old)) = head else {
            return;
        };
        let model = self.power_model(id);
        let Scale::Propose(p) = scale_outcome(model, ctx, *old, Some(at)) else {
            return;
        };
        let Some((_, new)) = p.watts().filter(|_| !p.needs_second_entry) else {
            return;
        };
        let set = self.set_machine_value(
            id,
            &format!("head.{index}.power"),
            &format!("{new}"),
            now_ms,
        );
        if set.is_ok() {
            // The proposal is spent; the full-power step is offered once more (Check again).
            let model = self.power_model(id);
            model.life.discard();
            model.again.clear();
            model.checking = true;
            model.run.reopen_last();
        }
    }
}
