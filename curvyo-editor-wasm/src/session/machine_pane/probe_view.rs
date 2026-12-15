//! The Probe section's view of the cycle as the panel reads it: the legs with their state, the
//! contacts, the offer and the words of a failure (`specs/3q0n` slice 16, UX 18).

use curvyo_cnc_core::probe_cycle::{EndCause, Failure, FailureKind, Mm, plan};
use serde_json::{Value, json};

use crate::session::Session;

/// The words of a failure, UX 18.7: line 1, the controller's words, where it stopped.
pub(super) fn failure_json(f: &Failure) -> Value {
    let (line1, line2) = match &f.kind {
        FailureKind::Ended(EndCause::NoContact(text)) => {
            ("Probe did not touch.".to_owned(), text.clone())
        }
        FailureKind::Ended(EndCause::Closed) => {
            ("Probe is already closed.".to_owned(), String::new())
        }
        FailureKind::Ended(EndCause::Stopped) => ("Stopped".to_owned(), String::new()),
        FailureKind::Ended(EndCause::Alarm(text)) => (format!("Alarm: {text}"), String::new()),
        FailureKind::Ended(EndCause::Lost) => ("Connection lost".to_owned(), String::new()),
        FailureKind::Ended(EndCause::Door) => ("Door open".to_owned(), String::new()),
        FailureKind::Disagree { first, second } => (
            format!(
                "The two contacts differ by {:.3} mm ({:.3} and {:.3}), more than the tolerance. Nothing offered.",
                (second.get() - first.get()).abs(),
                first.get(),
                second.get()
            ),
            String::new(),
        ),
        FailureKind::NoRoom => (
            "Less than 1 mm to the travel limit".to_owned(),
            String::new(),
        ),
    };
    let [x, y, z] = f.at;
    json!({
        "line1": line1,
        "line2": line2,
        "line3": format!(
            "Stopped at leg {}, X {:.3} Y {:.3} Z {:.3}.",
            f.leg, x.get(), y.get(), z.get()
        ),
        "leg": f.leg,
    })
}

impl Session {
    /// The Probe section's state: legs with their state, the contacts, the proposal's numbers
    /// and the failure block.
    pub fn machine_probe_view_json(&mut self, id: &str) -> String {
        let model = self.probe_model(id);
        let (Some(kind), Some(params)) = (model.kind, model.params) else {
            return json!({"started": false, "refusal": model.refusal}).to_string();
        };
        let current = model
            .cycle
            .as_ref()
            .map_or(usize::MAX, |c| c.leg().saturating_sub(1));
        let over = model.offer.is_some() || model.failure.is_some();
        let failed_leg = model.failure.as_ref().map(|f| f.leg.saturating_sub(1));
        let legs: Vec<Value> = plan(kind, &params)
            .into_iter()
            .enumerate()
            .map(|(i, l)| {
                let state = if failed_leg == Some(i) {
                    "failed"
                } else if model.offer.is_some() || (!over && i < current) {
                    "done"
                } else if !over && i == current {
                    "current"
                } else {
                    "waiting"
                };
                json!({"label": l.label, "detail": l.detail, "state": state})
            })
            .collect();
        let contacts: Vec<Value> = model
            .cycle
            .as_ref()
            .map(|c| {
                c.contacts()
                    .iter()
                    .map(|c| {
                        json!({
                            "axis": c.axis.letter().to_string(),
                            "first": c.first.map(Mm::get),
                            "second": c.second.get(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let offer = model.offer.as_ref().map(|o| {
            json!({
                "zeros": o.zeros.iter().map(|z| json!({"axis": z.axis.letter().to_string(), "at": z.at.get()})).collect::<Vec<_>>(),
                "diameter": o.diameter.map(Mm::get),
                "repeatability": o.repeatability.get(),
            })
        });
        json!({
            "started": true,
            "legs": legs,
            "contacts": contacts,
            "offer": offer,
            "failure": model.failure.as_ref().map(failure_json),
            "refusal": model.refusal,
            "running": model.running,
            "lost": model.lost,
            "check_again": model.offer.is_some() && !model.applied.is_empty(),
        })
        .to_string()
    }
}
