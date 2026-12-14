//! What the Calibrate step's Mark sends: the legs of a mill's air move and the laser's ticks job,
//! planned from the head's place and checked against the travel and the path rules (`specs/3q0n`
//! S11-C4 to C6). Nothing here sends; the session's events decide.

use curvyo_connector_core::{Feed, Leg, MarkAxis, Millimetres, SettingKey, check_path, mill_legs};
use curvyo_laser_core::calibration::{TICK_MM, TickAxis, calibration_ticks};
use curvyo_library_core::Axis;
use serde_json::json;

use super::calibrate::{CalibrateModel, MARK_FEED, axis_letter, mark_axis};
use super::test_run::Head;
use crate::session::Session;

impl Session {
    /// The legs of the next press of Mark from the head's place: `{"legs":[..]}` (the first leg
    /// only: one press per leg) or `{"error"}`. Nothing is sent for an error (S11-C4, C6).
    #[must_use]
    pub fn machine_calibrate_legs_json(&self, id: &str, ctx: &str) -> String {
        let head: Head = serde_json::from_str(ctx).unwrap_or_default();
        match self.next_legs(id, &head) {
            Ok(legs) => json!({"legs": legs.into_iter().take(1).collect::<Vec<_>>()}).to_string(),
            Err(text) => json!({"error": text}).to_string(),
        }
    }

    /// The legs of the air move from the head's place, checked against the path rules.
    pub(super) fn next_legs(&self, id: &str, head: &Head) -> Result<Vec<Leg>, String> {
        let Some(at) = head.at else {
            return Err("The head's position is not known yet".to_owned());
        };
        let fresh = CalibrateModel::default();
        let model = self.machine_pane.calibrations.get(id).unwrap_or(&fresh);
        let axis = model.run.axis();
        let length = model.run.commanded()?;
        let (_, travel) = self.points_rates(id);
        let within = travel.filter(|_| head.homed);
        let z_top = within
            .as_ref()
            .and_then(|w| w.z)
            .map(|[_, high]| Millimetres(high - 1.0));
        let legs = mill_legs(
            at,
            mark_axis(axis),
            Millimetres(length),
            within.as_ref(),
            z_top,
            Feed(MARK_FEED),
        )
        .map_err(|e| e.to_string())?;
        let homing_on = self.read_number(id, &SettingKey::of(22)).map(|v| v != 0.0);
        check_path(&legs, at, within.as_ref(), head.homed, homing_on).map_err(|e| e.to_string())?;
        Ok(legs)
    }

    /// The checklist lines a Mark needs (UX 15.4): the laser's four, and the size line while the
    /// position is not known.
    pub(super) fn required_lines(mill: bool, known: bool) -> Vec<&'static str> {
        let mut lines = Vec::new();
        if !mill {
            lines.extend(["lid", "eyes", "scrap", "hand"]);
        }
        if !known {
            lines.push("fits");
        }
        lines
    }

    /// The laser's two ticks as a job from the head's place, or why there is none (S11-C5, C6).
    pub(super) fn calibration_job(
        &self,
        id: &str,
        head: &Head,
    ) -> Result<(String, String), String> {
        let fresh = CalibrateModel::default();
        let model = self.machine_pane.calibrations.get(id).unwrap_or(&fresh);
        let axis = model.run.axis();
        let length = model.run.commanded()?;
        let number = |text: &Option<String>, default: f64| {
            text.as_deref().map_or(Some(default), |t| {
                t.replace(',', "").trim().parse::<f64>().ok()
            })
        };
        let power = number(&model.power, 10.0).ok_or("A power from above 0 to 100 %")?;
        let speed = number(&model.speed, 1500.0)
            .filter(|v| v.is_finite() && *v > 0.0)
            .ok_or("A positive speed")?;
        // Never faster than the head's own maximum rate on the axis ($110 / $111), when read.
        let rate_key = if axis == Axis::Y { 111 } else { 110 };
        let speed = match self.read_number(id, &SettingKey::of(rate_key)) {
            Some(max) if max > 0.0 => speed.min(max),
            _ => speed,
        };
        let s_max = self
            .read_number(id, &SettingKey::of(30))
            .filter(|v| *v >= 1.0)
            .ok_or("Read the settings first")?;
        if self.read_number(id, &SettingKey::of(32)) != Some(1.0) {
            return Err("Laser mode is off ($32 is not 1)".to_owned());
        }
        let tick_axis = if axis == Axis::Y {
            TickAxis::Y
        } else {
            TickAxis::X
        };
        // The room inside a known travel, along the axis and across it (S11-C6).
        if let (Some(at), true) = (head.at, head.homed) {
            let (_, travel) = self.points_rates(id);
            let across = if axis == Axis::Y {
                MarkAxis::X
            } else {
                MarkAxis::Y
            };
            for (mark, mm) in [(mark_axis(axis), length), (across, TICK_MM)] {
                mill_legs(
                    at,
                    mark,
                    Millimetres(mm),
                    travel.as_ref(),
                    None,
                    Feed(MARK_FEED),
                )
                .map_err(|e| e.to_string())?;
            }
        }
        // invariant: `s_max` is at least 1 and a GRBL setting, far below `u32::MAX`.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let text = calibration_ticks(tick_axis, length, power, s_max as u32, speed)
            .map_err(|e| e.to_string())?;
        Ok((
            format!("Calibrate {} {} mm", axis_letter(axis), length),
            text,
        ))
    }
}
