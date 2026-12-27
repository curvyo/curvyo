//! The Jog tab's facts and its typed values, per machine profile (`specs/3q0n` S4-C3, S4-C5,
//! S4-C9; ADR 3yy1): who has the tab, which columns the pad draws, what the typed step and speed
//! come to after the controller's rates and travel, and the refusal of a Z jog on a laser with no
//! motorised Z, so nothing is sent for it.

use curvyo_connector_core::{
    ControllerSettings, EntryError, JogAxis, JogClamp, SettingsTable, parse_speed, parse_step,
    rapid_jog, typed_jog,
};
use serde::Serialize;

use super::super::machines::{Family, family_key};
use super::Session;
use super::enabling::Link;

/// What the pad is built from.
#[derive(Debug, Serialize)]
struct JogView {
    /// The tab exists: an owner on a laser or a CNC machine of this app.
    available: bool,
    /// The machine family's key (`laser` or `cnc`), as the safety notices name it.
    family: &'static str,
    /// A CNC machine's pad: Zero X Y in the centre, the Z column with Zero Z, no Focus point.
    cnc: bool,
    /// The origin corner, which arrow drives which machine axis.
    origin: &'static str,
    /// The Z column is drawn: always on a CNC machine, on a laser only with a motorised Z.
    z_column: bool,
}

/// The two typed fields as the panel shows them.
#[derive(Debug, Serialize)]
struct Typed {
    /// The step's refusal in its field, `None` when it is a positive number.
    step_error: Option<&'static str>,
    /// The speed's refusal in its field.
    speed_error: Option<&'static str>,
    /// One line per clamp that applies, in words; empty before a read.
    lines: Vec<String>,
}

/// A press: the clamped values to send, or the cause in words (nothing is sent).
#[derive(Debug, Serialize)]
struct Request {
    ok: Option<Sent>,
    error: Option<String>,
}

#[derive(Debug, Serialize)]
struct Sent {
    distance: f64,
    feed: f64,
    clamps: Vec<String>,
}

fn axis_of(text: &str) -> Option<JogAxis> {
    match text {
        "X" => Some(JogAxis::X),
        "Y" => Some(JogAxis::Y),
        "Z" => Some(JogAxis::Z),
        _ => None,
    }
}

impl Session {
    /// The pad's profile facts: family, origin corner and whether Z is drawn.
    fn jog_facts(&self, id: &str) -> Option<(Family, &'static str, bool)> {
        match self.family_of_record(id)? {
            Family::Laser => {
                let p = self.manufacturing.machine.profiles.find(id)?;
                Some((Family::Laser, p.values.origin.name(), p.values.motorised_z))
            }
            Family::Cnc => {
                self.cnc_profile(id)?;
                Some((Family::Cnc, "bottom_left", true))
            }
            Family::Plotter | Family::Embroidery => None,
        }
    }

    /// The controller's settings as last read for `id`; unknown rates and travel clamp nothing.
    fn jog_settings(&self, id: &str) -> ControllerSettings {
        self.machine_pane
            .models
            .get(id)
            .and_then(|m| m.read.as_ref())
            .map_or_else(
                || ControllerSettings::from_table(&SettingsTable::default()),
                |r| ControllerSettings::from_table(&r.table),
            )
    }

    /// The Jog tab of profile `id` as JSON; `link` is as the Settings tab's. A member and a
    /// plotter or embroidery machine get `{"available":false,...}`: the tab is not in the strip.
    #[must_use]
    pub fn machine_jog_view_json(&self, id: &str, link: &str) -> String {
        let link: Link = serde_json::from_str(link).unwrap_or_default();
        let facts = self.jog_facts(id);
        let view = match facts {
            Some((family, origin, z)) if link.owner && !link.settings_only => JogView {
                available: true,
                family: family_key(family),
                cnc: family == Family::Cnc,
                origin,
                z_column: z,
            },
            _ => JogView {
                available: false,
                family: "",
                cnc: false,
                origin: "bottom_left",
                z_column: false,
            },
        };
        serde_json::to_string(&view).unwrap_or_else(|_| "null".to_owned())
    }

    /// The typed `step` and `speed` of profile `id`: refusals per field and the clamp lines.
    /// X and Y share one speed line (the lower rate) and one step line (the smaller travel); Z
    /// has its own when the column is drawn (UX 6.4).
    #[must_use]
    pub fn machine_jog_typed_json(&self, id: &str, step: &str, speed: &str) -> String {
        let settings = self.jog_settings(id);
        let z = self.jog_facts(id).is_some_and(|(_, _, z)| z);
        let mut typed = Typed {
            step_error: parse_step(step).err().map(EntryError::words),
            speed_error: parse_speed(speed).err().map(EntryError::words),
            lines: Vec::new(),
        };
        if typed.step_error.is_none() && typed.speed_error.is_none() {
            let clamps = |axis| {
                typed_jog(step, speed, axis, &settings)
                    .map(|t| t.clamps)
                    .unwrap_or_default()
            };
            let (x, y) = (clamps(JogAxis::X), clamps(JogAxis::Y));
            let lowest = |pick: fn(&JogClamp) -> Option<f64>| {
                x.iter()
                    .chain(&y)
                    .filter_map(|c| pick(c).map(|v| (v, c)))
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(_, c)| c.words())
            };
            let speed_of = |c: &JogClamp| match c {
                JogClamp::Speed { max, .. } => Some(max.0),
                JogClamp::Distance { .. } => None,
            };
            let step_of = |c: &JogClamp| match c {
                JogClamp::Distance { max, .. } => Some(max.0),
                JogClamp::Speed { .. } => None,
            };
            typed.lines.extend(lowest(speed_of));
            typed.lines.extend(lowest(step_of));
            if z {
                typed
                    .lines
                    .extend(clamps(JogAxis::Z).iter().map(JogClamp::words));
            }
        }
        serde_json::to_string(&typed).unwrap_or_else(|_| "null".to_owned())
    }

    /// A press on `axis` with the typed `step` and `speed`: the values to send, clamped to the
    /// controller's rate and travel, or the cause. A Z jog on a laser with no motorised Z is
    /// refused here, so nothing is sent (S4-C9).
    #[must_use]
    pub fn machine_jog_request_json(
        &self,
        id: &str,
        axis: &str,
        step: &str,
        speed: &str,
    ) -> String {
        self.jog_request(id, axis, step, speed, false)
    }

    /// A Ctrl press (S5-C15, Frage w9ng A): [`Self::machine_jog_request_json`] with ten times the
    /// step at the axis' rapid rate; every refusal and clamp is the same.
    #[must_use]
    pub fn machine_jog_rapid_request_json(
        &self,
        id: &str,
        axis: &str,
        step: &str,
        speed: &str,
    ) -> String {
        self.jog_request(id, axis, step, speed, true)
    }

    fn jog_request(&self, id: &str, axis: &str, step: &str, speed: &str, rapid: bool) -> String {
        let refuse = |text: &str| Request {
            ok: None,
            error: Some(text.to_owned()),
        };
        let decide = if rapid { rapid_jog } else { typed_jog };
        let request = match (axis_of(axis), self.jog_facts(id)) {
            (None, _) | (_, None) => refuse("Not a jog axis"),
            (Some(JogAxis::Z), Some((_, _, false))) => refuse("This machine has no motorised Z"),
            (Some(axis), Some(_)) => match decide(step, speed, axis, &self.jog_settings(id)) {
                Ok(typed) => Request {
                    ok: Some(Sent {
                        distance: typed.distance.0,
                        feed: typed.feed.0,
                        clamps: typed.clamps.iter().map(JogClamp::words).collect(),
                    }),
                    error: None,
                },
                Err(error) => refuse(error.words()),
            },
        };
        serde_json::to_string(&request).unwrap_or_else(|_| "null".to_owned())
    }
}
