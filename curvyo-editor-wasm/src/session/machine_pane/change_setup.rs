//! The Set up tab's tool-change steps at the session (`specs/3q0n` slice 7, S7-C24, ADR 5r7c): the
//! typed answers as a draft, the check of each field against the controller's travel, and the one
//! write of the whole description into the machine record.

use curvyo_cnc_core::{
    ChangeSetup, DEFAULT_SPIN_DOWN_S, MachineTravel, MachineXy, MachineZ, Measure, PlateMm,
    ProbeFeedMmMin, Scenario, SetupError, SpinDownS, WorkXy, default_travel, read_setup,
    scenario_key, write_setup,
};
use curvyo_document_core::Length;
use serde::{Deserialize, Serialize};

use crate::session::Session;

mod changer;
use changer::PocketDraft;
pub(in crate::session) use changer::read_changer_text;

/// The probe feed "I don't know" takes: slow is the safe side (UX 11.10, Proposal).
const GUESS_FEED: f64 = 50.0;

/// The answers of steps 6 to 8 as the panel keeps them; every number is machine mm except
/// `stock_at`, which is work mm. A missing value is not answered yet.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Draft {
    scenario: Option<String>,
    safe_z: Option<f64>,
    /// `None` is "where it stops".
    change_at: Option<[f64; 2]>,
    /// The plate's (B) or the sensor's (C) machine position.
    at: Option<[f64; 2]>,
    /// The sensor's top.
    top: Option<f64>,
    thickness: Option<f64>,
    /// Scenario D's touch point in work mm; `None` is the stock's centre.
    stock_at: Option<[f64; 2]>,
    feed: Option<f64>,
    max: Option<f64>,
    /// The changer's path: `written` or `controller_macro` (slice 9).
    path: Option<String>,
    /// The word that opens the drawbar: `M7` or `M8`.
    drawbar: Option<String>,
    dwell: Option<f64>,
    pockets: Option<Vec<PocketDraft>>,
    /// The route's waypoints: kept as stored, never edited by these steps (1n95 slice F).
    route: Option<Vec<[f64; 2]>>,
}

/// The field a refusal belongs to and its words.
#[derive(Debug, Serialize)]
struct Refusal {
    field: &'static str,
    message: String,
}

/// The answer of the field check: the draft with the guesses taken, and the first refusal.
#[derive(Debug, Serialize)]
struct Resolved {
    draft: Draft,
    error: Option<Refusal>,
}

fn scenario_of(word: &str) -> Option<Scenario> {
    [
        Scenario::Manual,
        Scenario::Plate,
        Scenario::Sensor,
        Scenario::PlateOnStock,
    ]
    .into_iter()
    .find(|s| scenario_key(*s) == word)
}

fn xy(p: [f64; 2]) -> Option<MachineXy> {
    MachineXy::new(p[0], p[1])
}

impl Draft {
    /// The draft a stored description reads as.
    fn of(setup: &ChangeSetup) -> Self {
        let pair = |p: MachineXy| [p.x(), p.y()];
        let mut d = Self {
            scenario: Some(scenario_key(setup.scenario()).to_owned()),
            safe_z: Some(setup.safe_z.get()),
            change_at: setup.change_at.map(pair),
            feed: Some(setup.probe_feed.get()),
            max: Some(setup.max_probe_travel.as_mm()),
            ..Self::default()
        };
        match setup.measure {
            Measure::None => {}
            Measure::Plate { at, thickness } => {
                d.at = Some(pair(at));
                d.thickness = Some(thickness.get());
            }
            Measure::Sensor { at, top } => {
                d.at = Some(pair(at));
                d.top = Some(top.get());
            }
            Measure::OnStock { at, thickness } => {
                d.stock_at = at.map(|p| [p.x(), p.y()]);
                d.thickness = Some(thickness.get());
            }
        }
        d
    }

    /// The guesses of "I don't know" taken where nothing is answered (UX 11.10): Manual, 50
    /// mm/min and the writer's own bound for the distance. A position, the safe Z and the
    /// plate thickness are never guessed.
    fn guessed(&self, travel: &MachineTravel) -> Self {
        let mut d = self.clone();
        d.scenario.get_or_insert_with(|| "manual".to_owned());
        d.feed.get_or_insert(GUESS_FEED);
        if d.max.is_none()
            && let Some(z) = d.safe_z.and_then(MachineZ::new)
        {
            d.max = Some(default_travel(z, travel.min[2], d.thickness.unwrap_or(0.0)).as_mm());
        }
        d
    }

    /// The description the draft is, `Err` with the field that is not answered or does not read.
    fn setup(&self) -> Result<ChangeSetup, &'static str> {
        let scenario = self
            .scenario
            .as_deref()
            .and_then(scenario_of)
            .ok_or("scenario")?;
        let thickness = || self.thickness.and_then(PlateMm::new).ok_or("thickness");
        let at = || self.at.and_then(xy).ok_or("at");
        let measure = match scenario {
            Scenario::Manual => Measure::None,
            Scenario::Plate => Measure::Plate {
                at: at()?,
                thickness: thickness()?,
            },
            Scenario::Sensor => Measure::Sensor {
                at: at()?,
                top: self.top.and_then(MachineZ::new).ok_or("top")?,
            },
            Scenario::PlateOnStock => Measure::OnStock {
                at: self.stock_at.and_then(|p| WorkXy::new(p[0], p[1])),
                thickness: thickness()?,
            },
        };
        Ok(ChangeSetup {
            safe_z: self.safe_z.and_then(MachineZ::new).ok_or("safe_z")?,
            change_at: self.change_at.and_then(xy),
            spin_down: SpinDownS::new(DEFAULT_SPIN_DOWN_S).ok_or("spin_down")?,
            measure,
            probe_feed: self.feed.and_then(ProbeFeedMmMin::new).ok_or("feed")?,
            max_probe_travel: self.max.map(Length::from_mm).ok_or("max")?,
            route: Vec::new(),
        })
    }

    /// The draft with a harmless value in each field that is not answered, so the check can run
    /// on the fields that are.
    fn filled(&self, travel: &MachineTravel) -> Self {
        let mut d = self.clone();
        d.safe_z.get_or_insert(travel.max[2]);
        d.at.get_or_insert([travel.max[0], travel.max[1]]);
        d.top.get_or_insert(travel.min[2]);
        d.thickness.get_or_insert(0.0);
        d.guessed(travel)
    }
}

/// The field of the draft a refusal belongs to.
fn field_of(error: &SetupError) -> Option<&'static str> {
    Some(match error {
        SetupError::SafeZ { .. } => "safe_z",
        SetupError::Position {
            what: "Change position",
            ..
        } => "change_at",
        SetupError::Position { .. } => "at",
        SetupError::SensorTop => "top",
        SetupError::Travel { .. } => "max",
        // The stock is the page's: it is checked where the job is written (D31).
        SetupError::NoStock | SetupError::OutsideStock => return None,
    })
}

impl Session {
    fn change_travel_of(&self, id: &str) -> MachineTravel {
        let values = self.cnc_profile(id).map(|p| p.values);
        let grbl = values.map_or_else(
            || MachineTravel::sized([0.0; 3]),
            |v| MachineTravel::grbl(v.work_area, v.z_travel),
        );
        self.read_travel(id, grbl)
    }

    /// The Set up steps of profile `id` as JSON: whether they exist, what the record holds as a
    /// draft, and the travel the fields are checked against (`read` when it is the controller's).
    #[must_use]
    pub fn machine_change_view_json(&self, id: &str) -> String {
        let Some(profile) = self.cnc_profile(id) else {
            return serde_json::json!({"available": false}).to_string();
        };
        let travel = self.change_travel_of(id);
        let read = self
            .machine_pane
            .models
            .get(id)
            .is_some_and(|m| m.read.is_some());
        let stored = profile
            .values
            .changer
            .as_deref()
            .map(Draft::of_changer)
            .or_else(|| profile.values.change_setup.as_ref().map(Draft::of));
        serde_json::json!({
            "available": true,
            "stored": stored,
            "min": travel.min,
            "max": travel.max,
            "read": read,
            "controller_macro": profile.values.output_format.has_controller_changer(),
            // A machine whose connector holds the description: its steps are the connector's
            // (S1b-C14), so a lock greys Next and a write's failure stands under the actions.
            "lock": self.config_lock(id),
            "write": self.config_write_of(id, &["tool_change", "changer"]),
        })
        .to_string()
    }

    /// The draft `draft_json` with its guesses taken and the first refusal of an answered field
    /// (`field` and the words of S7-C4), as JSON; `{}` when it does not read.
    #[must_use]
    pub fn machine_change_resolve_json(&self, id: &str, draft_json: &str) -> String {
        let Ok(draft) = serde_json::from_str::<Draft>(draft_json) else {
            return "{}".to_owned();
        };
        let travel = self.change_travel_of(id);
        let error = if draft.is_changer() {
            draft.changer_refusal(&travel)
        } else {
            draft
                .filled(&travel)
                .setup()
                .ok()
                .and_then(|s| s.check(&travel, Some(&stock_anywhere())).err())
                .and_then(|e| {
                    let field = field_of(&e)?;
                    draft.answered(field).then(|| Refusal {
                        field,
                        message: e.to_string(),
                    })
                })
        };
        let out = Resolved {
            draft: draft.guessed(&travel),
            error,
        };
        serde_json::to_string(&out).unwrap_or_else(|_| "{}".to_owned())
    }

    /// Writes the whole description of `draft_json` into the machine record, once, with the
    /// guesses taken, and brings the open pages that used the machine along; the words of the
    /// first thing that is missing or refused, empty when it was stored (S7-C24).
    pub fn machine_change_store(&mut self, id: &str, draft_json: &str, now_ms: i64) -> String {
        let Ok(draft) = serde_json::from_str::<Draft>(draft_json) else {
            return "The answers do not read.".to_owned();
        };
        let travel = self.change_travel_of(id);
        if draft.is_changer() {
            return self.store_changer(id, &draft, &travel, now_ms);
        }
        let Ok(setup) = draft.guessed(&travel).setup() else {
            return "Not everything answered.".to_owned();
        };
        if let Err(error) = setup.check(&travel, Some(&stock_anywhere())) {
            return error.to_string();
        }
        let text = write_setup(&setup).to_string();
        match self.edit_machine_record(id, "tool_change", &text, now_ms) {
            Ok(_) => {
                // A scenario of slice 7 replaces a changer stored before: the changer would win.
                self.clear_changer(id, now_ms);
                self.follow_machine();
                String::new()
            }
            Err(message) if message.is_empty() => "This machine cannot be changed.".to_owned(),
            Err(message) => message,
        }
    }
}

/// A stock that holds every point: the page's real stock decides where the job is written.
fn stock_anywhere() -> curvyo_cnc_core::StockTop {
    // invariant: the corners are finite literals.
    #[allow(clippy::expect_used)]
    let corner = |v: f64| WorkXy::new(v, v).expect("a finite literal");
    curvyo_cnc_core::StockTop {
        min: corner(-1e9),
        max: corner(1e9),
    }
}

/// The description a stored text holds, for the record's key `tool_change`.
pub(in crate::session) fn read_text(text: &str) -> Option<ChangeSetup> {
    serde_json::from_str(text).ok().and_then(|v| read_setup(&v))
}
