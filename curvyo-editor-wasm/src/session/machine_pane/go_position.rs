//! The Jog tab's Go to position row (`specs/kf5v`): the typed X, Y and Z judged against the last
//! status, the refusal in words and the legs the app sends. Every rule is `curvyo-connector-core`'s
//! (`position_legs`); the app sends the legs with the hold command that Go to point uses.

use curvyo_connector_core::{
    FALLBACK_FEED, Feed, Here, JogAxis, Leg, Message, Millimetres, PositionError, SettingsTable,
    parse_speed, position_legs, travel_and_homing,
};
use serde::Serialize;

use super::Session;
use super::enabling::Link;
use crate::session::machines::Family;

/// A typed field that is not a finite number.
const NOT_A_NUMBER: &str = "Not a number";

/// What the row draws and sends.
#[derive(Debug, Default, Serialize)]
struct View {
    /// The row exists: an owner on a laser or a CNC machine.
    available: bool,
    /// The Z field is drawn: a CNC, or a laser with a motorised Z.
    z: bool,
    /// The refusal of each typed field, `None` when it is empty or a number.
    errors: [Option<&'static str>; 3],
    /// The legs to send, in machine coordinates; `None` when there is nothing to send.
    legs: Option<Vec<Leg>>,
    /// What each leg is, for the footer: `up`, `down` or `across`.
    phases: Vec<&'static str>,
    /// Why Go to is greyed, `None` when a press sends the legs.
    cause: Option<String>,
    /// The axis (0 to 2) that lies outside the travel, and the line under the row.
    outside: Option<(usize, String)>,
}

/// The number a field says, `None` for an empty one, `Err` for text that is no finite number.
fn number(text: &str) -> Result<Option<Millimetres>, &'static str> {
    let text = text.trim().replace('\u{2212}', "-");
    if text.is_empty() {
        return Ok(None);
    }
    text.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .map(|v| Some(Millimetres(v)))
        .ok_or(NOT_A_NUMBER)
}

fn phases(legs: &[Leg], from_z: f64) -> Vec<&'static str> {
    let mut z = from_z;
    legs.iter()
        .map(|leg| match leg.z {
            Some(target) if leg.x.is_none() && leg.y.is_none() => {
                let up = target.0 > z;
                z = target.0;
                if up { "up" } else { "down" }
            }
            _ => "across",
        })
        .collect()
}

impl Session {
    /// Whether the Z field is drawn, `None` for a profile without a Jog tab.
    fn goto_family(&self, id: &str) -> Option<bool> {
        match self.family_of_record(id)? {
            Family::Laser => Some(
                self.manufacturing
                    .machine
                    .profiles
                    .find(id)?
                    .values
                    .motorised_z,
            ),
            Family::Cnc => self.cnc_profile(id).map(|_| true),
            Family::Plotter | Family::Embroidery => None,
        }
    }

    /// The last read settings of `id`, empty before a read.
    fn goto_settings(&self, id: &str) -> SettingsTable {
        self.machine_pane
            .models
            .get(id)
            .and_then(|m| m.read.as_ref())
            .map(|r| r.table.clone())
            .unwrap_or_default()
    }

    /// The Go to position row of profile `id` as JSON. `link` is as the Jog tab's, `typed` the
    /// three fields' texts `["50","","\u{2212}3"]`, `status` the last `Status` message (or `null`)
    /// and `speed` the Jog tab's Speed text.
    #[must_use]
    pub fn machine_goto_json(
        &self,
        id: &str,
        link: &str,
        typed: &str,
        status: &str,
        speed: &str,
    ) -> String {
        let link: Link = serde_json::from_str(link).unwrap_or_default();
        let view = match self.goto_family(id) {
            Some(z) if link.owner => self.goto_view(id, z, typed, status, speed),
            _ => View::default(),
        };
        serde_json::to_string(&view).unwrap_or_else(|_| "null".to_owned())
    }

    fn goto_view(&self, id: &str, z: bool, typed: &str, status: &str, speed: &str) -> View {
        let mut view = View {
            available: true,
            z,
            ..View::default()
        };
        let texts: Vec<String> = serde_json::from_str(typed).unwrap_or_default();
        let mut values = [None; 3];
        for (i, slot) in values.iter_mut().enumerate() {
            let text = texts.get(i).map_or("", String::as_str);
            match number(text) {
                Ok(value) => *slot = value.filter(|_| i < 2 || z),
                Err(words) => view.errors[i] = Some(words),
            }
        }
        if let Some(i) = view.errors.iter().position(Option::is_some) {
            view.cause = view.errors[i].map(str::to_owned);
            return view;
        }
        let message: Option<Message> = serde_json::from_str(status).ok();
        let (travel, homing_on) = travel_and_homing(&self.goto_settings(id));
        let Some(here) = message
            .as_ref()
            .and_then(|m| Here::of_status(m, homing_on, travel))
            .filter(|h| h.position.is_some() && h.machine_position.is_some())
        else {
            view.cause = Some("No position from the machine".to_owned());
            return view;
        };
        let feed = parse_speed(speed).map_or(FALLBACK_FEED, Feed);
        match position_legs(values, &here, feed) {
            Ok(legs) if legs.is_empty() => view.cause = Some("Already there".to_owned()),
            Ok(legs) => {
                view.phases = phases(&legs, here.machine_position.map_or(0.0, |p| p[2].0));
                view.legs = Some(legs);
            }
            Err(PositionError::Outside { axis, words }) => {
                let index = [JogAxis::X, JogAxis::Y, JogAxis::Z]
                    .iter()
                    .position(|a| *a == axis)
                    .unwrap_or(0);
                view.cause = Some(words.clone());
                view.outside = Some((index, words));
            }
            Err(PositionError::NotANumber(_)) => view.cause = Some(NOT_A_NUMBER.to_owned()),
            Err(other) => view.cause = Some(other.to_string().trim_end_matches('.').to_owned()),
        }
        view
    }
}
