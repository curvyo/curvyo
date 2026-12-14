//! The pattern of a test run as legs from the head's place (`specs/3q0n` S4b-C3, ADR k08s
//! decision 3).
//!
//! The rules are `curvyo-connector-core`'s (`test_pattern`, `check_path`); this file brings the
//! level's rates, the typed size and the travel of the last read to them.

use curvyo_connector_core::{
    Feed, Leg, Millimetres, PatternAxes, SettingKey, SettingText, TravelBox, check_path,
    test_pattern,
};
use curvyo_library_core::{Axis, Kind, Target};
use serde_json::json;

use super::test_run::Head;
use crate::session::Session;

/// The default side of the square, and the length of the Z pattern (mm), a **(Proposal)**.
pub(super) const SIZE_XY: &str = "50";
pub(super) const SIZE_Z: &str = "20";
/// The lift feed when the controller's `$112` is not known (mm/min).
const LIFT_FEED: f64 = 250.0;

impl Session {
    /// The side of the pattern as typed, the travel's clamp on it, and the error in words.
    pub(super) fn run_size(&self, id: &str) -> (f64, Option<String>, Option<&'static str>) {
        let model = self.machine_pane.runs.get(id);
        let z = model.is_some_and(|m| m.z);
        let default = if z { SIZE_Z } else { SIZE_XY };
        let typed = model
            .and_then(|m| m.sizes[usize::from(z)].as_deref())
            .unwrap_or(default);
        let Ok(size) = typed.replace(',', "").parse::<f64>() else {
            return (0.0, None, Some("Not a valid number"));
        };
        if !size.is_finite() || size <= 0.0 {
            return (0.0, None, Some("Not a valid number"));
        }
        let (_, travel) = self.points_rates(id);
        let span = travel.map(|t| {
            if z {
                t.z.map_or(f64::MAX, |[low, high]| high - low)
            } else {
                (t.max[0] - t.min[0]).min(t.max[1] - t.min[1])
            }
        });
        match span {
            Some(span) if size > span => (
                span,
                Some(format!("Size clamped to the travel: {} mm", span.round())),
                None,
            ),
            _ => (size, None, None),
        }
    }

    /// The legs of the pattern of the level the run stands at, from the head's place (`ctx`'s
    /// `at`); `{"legs":[..]}` or `{"error":"..."}`. Nothing is sent for an error (S4b-C3, C4).
    #[must_use]
    pub fn machine_test_run_legs_json(&self, id: &str, ctx: &str) -> String {
        let head: Head = serde_json::from_str(ctx).unwrap_or_default();
        let error = |text: &str| json!({"error": text}).to_string();
        let Some(at) = head.at else {
            return error("The head's position is not known yet");
        };
        let Some(model) = self.machine_pane.runs.get(id) else {
            return error("No run");
        };
        let Some(run) = model.run.as_ref() else {
            return error("No run");
        };
        let Some(level) = run.levels().get(run.index()) else {
            return error("No level");
        };
        let rate = |axis: Axis| {
            level
                .values
                .iter()
                .find(|v| v.0 == Target::MaxRate(axis))
                .map(|v| v.1)
        };
        let (rates, travel) = self.points_rates(id);
        let feed = [Axis::X, Axis::Y, Axis::Z].map(|a| {
            let i = a as usize;
            Feed(
                rate(a)
                    .or(rates[i].map(|f| f.0))
                    .unwrap_or(if a == Axis::Z { LIFT_FEED } else { 500.0 }),
            )
        });
        let (size, _, bad) = self.run_size(id);
        if let Some(text) = bad {
            return error(text);
        }
        let within: Option<TravelBox> = travel.filter(|_| head.homed);
        let mill = self.shape_of(id).is_some_and(|(k, _)| k == Kind::Mill);
        let z_top = within
            .as_ref()
            .and_then(|w| w.z)
            .filter(|_| mill)
            .map(|[_, high]| Millimetres(high - 1.0));
        let axes = if model.z {
            PatternAxes::Z
        } else {
            PatternAxes::Xy
        };
        let legs: Vec<Leg> = test_pattern(
            at,
            [Millimetres(size); 2],
            axes,
            within.as_ref(),
            feed,
            z_top,
        );
        if legs.is_empty() {
            return error("There is no room for the pattern from here");
        }
        let homing_on = self
            .machine_pane
            .models
            .get(id)
            .and_then(|m| m.read.as_ref())
            .and_then(|r| r.table.get(&SettingKey::of(22)))
            .and_then(SettingText::number)
            .map(|v| v != 0.0);
        if let Err(e) = check_path(&legs, at, within.as_ref(), head.homed, homing_on) {
            return error(&e.to_string());
        }
        json!({"legs": legs}).to_string()
    }
}
