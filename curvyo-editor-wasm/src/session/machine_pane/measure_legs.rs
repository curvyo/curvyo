//! The legs of a Measure press outside a tool change, computed from the stored description.

use curvyo_cnc_core::Measure;
use curvyo_connector_core::{FALLBACK_FEED, Feed, Leg, Millimetres, check_path};
use serde::{Deserialize, Serialize};

use super::Session;
use super::points::Head3;

#[derive(Deserialize)]
struct Request {
    /// "sensor" (scenario C) or "plate" (scenarios B and D): what the job needs measured with.
    scenario: String,
}

#[derive(Serialize)]
struct Answer {
    #[serde(skip_serializing_if = "Option::is_none")]
    legs: Option<Vec<Leg>>,
    max_travel: f64,
    probe_feed: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    thickness: Option<f64>,
    /// The work system the plate's Z is written to: the active one as read, else G54.
    system: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

fn refuse(text: &str) -> Answer {
    Answer {
        legs: None,
        max_travel: 0.0,
        probe_feed: 0.0,
        thickness: None,
        system: String::new(),
        error: Some(text.to_owned()),
    }
}

impl Session {
    /// The legs of Measure for profile `id` from the head `head` (`{"at":[x,y,z],"homed"}`):
    /// the way the written change moves (rise to the safe Z, the route, the position), then the
    /// probe's bound, feed and the plate's thickness; `{"error"}` and nothing sent otherwise.
    #[must_use]
    pub fn machine_measure_legs_json(&self, id: &str, request: &str, head: &str) -> String {
        let answer = self.measure_answer(id, request, head);
        serde_json::to_string(&answer).unwrap_or_else(|_| "null".to_owned())
    }

    fn measure_answer(&self, id: &str, request: &str, head: &str) -> Answer {
        let (Ok(request), Ok(head)) = (
            serde_json::from_str::<Request>(request),
            serde_json::from_str::<Head3>(head),
        ) else {
            return refuse("Not a Measure");
        };
        let Some(setup) = self.cnc_profile(id).and_then(|p| p.values.change_setup) else {
            return refuse("No tool-change description is stored");
        };
        let Some(at) = head.at else {
            return refuse("The head's position is not known yet");
        };
        let (position, thickness) = match (request.scenario.as_str(), setup.measure) {
            ("sensor", Measure::Sensor { at, .. }) => (Some(at), None),
            ("sensor", _) => return refuse("No sensor position is stored"),
            ("plate", Measure::Plate { at, thickness }) => (Some(at), Some(thickness.get())),
            // The touch point is in work coordinates: the head stays where the owner jogged it.
            ("plate", Measure::OnStock { thickness, .. }) => (None, Some(thickness.get())),
            _ => return refuse("No tool-change position is stored"),
        };
        let (rates, travel) = self.points_rates(id);
        let table = self.points_table_of(id);
        let feed = |moving: [bool; 3]| {
            rates
                .iter()
                .zip(moving)
                .filter_map(|(rate, moves)| rate.filter(|_| moves).map(|f| f.0))
                .filter(|f| *f > 0.0)
                .reduce(f64::min)
                .map_or(FALLBACK_FEED, Feed)
        };
        let mut legs = Vec::new();
        if let Some(position) = position {
            legs.push(Leg {
                x: None,
                y: None,
                z: Some(Millimetres(setup.safe_z.get())),
                feed: feed([false, false, true]),
            });
            for p in setup.route.iter().chain(std::iter::once(&position)) {
                legs.push(Leg {
                    x: Some(Millimetres(p.x())),
                    y: Some(Millimetres(p.y())),
                    z: None,
                    feed: feed([true, true, false]),
                });
            }
            if let Err(e) = check_path(&legs, at, travel.as_ref(), head.homed, table.homing) {
                return refuse(e.to_string().trim_end_matches('.'));
            }
        }
        Answer {
            legs: Some(legs),
            max_travel: setup.max_probe_travel.as_mm(),
            probe_feed: setup.probe_feed.get(),
            thickness,
            system: table
                .active
                .map_or_else(|| "G54".to_owned(), |k| k.to_string()),
            error: None,
        }
    }
}
