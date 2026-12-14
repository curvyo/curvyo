//! The stored form of a tool-change description (`specs/3q0n` slice 7, ADR 5r7c decision 9): one
//! JSON object, the same in the machine record (format 18) and in the page's profile copy. A
//! value that does not read makes the whole description unread (`None`), never a guessed one.

use curvyo_document_core::Length;
use serde::{Deserialize, Serialize};

use crate::change_setup::{ChangeSetup, MachineXy, MachineZ, Measure, Scenario, WorkXy};
use crate::units::{PlateMm, ProbeFeedMmMin, SpinDownS};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SetupJson {
    scenario: String,
    safe_z_mm: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    change_at_mm: Option<[f64; 2]>,
    spin_down_s: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    at_mm: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sensor_top_z_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    plate_thickness_mm: Option<f64>,
    probe_feed_mm_min: f64,
    max_probe_travel_mm: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    route_mm: Vec<[f64; 2]>,
}

/// The stored spelling of a scenario.
#[must_use]
pub const fn scenario_key(s: Scenario) -> &'static str {
    match s {
        Scenario::Manual => "manual",
        Scenario::Plate => "plate",
        Scenario::Sensor => "sensor",
        Scenario::PlateOnStock => "plate_on_stock",
    }
}

/// The description as its stored JSON value.
#[must_use]
pub fn write_setup(setup: &ChangeSetup) -> serde_json::Value {
    let xy = |p: MachineXy| [p.x(), p.y()];
    let (at, top, plate) = match setup.measure {
        Measure::None => (None, None, None),
        Measure::Plate { at, thickness } => (Some(xy(at)), None, Some(thickness.get())),
        Measure::Sensor { at, top } => (Some(xy(at)), Some(top.get()), None),
        Measure::OnStock { at, thickness } => {
            (at.map(|p| [p.x(), p.y()]), None, Some(thickness.get()))
        }
    };
    let json = SetupJson {
        scenario: scenario_key(setup.scenario()).to_owned(),
        safe_z_mm: setup.safe_z.get(),
        change_at_mm: setup.change_at.map(xy),
        spin_down_s: setup.spin_down.get(),
        at_mm: at,
        sensor_top_z_mm: top,
        plate_thickness_mm: plate,
        probe_feed_mm_min: setup.probe_feed.get(),
        max_probe_travel_mm: setup.max_probe_travel.as_mm(),
        route_mm: setup.route.iter().copied().map(xy).collect(),
    };
    serde_json::to_value(json).unwrap_or(serde_json::Value::Null)
}

/// The description a stored value holds; `None` when it is damaged: an unknown key or scenario,
/// a missing or extra value for its scenario, or a value out of its range.
#[must_use]
pub fn read_setup(value: &serde_json::Value) -> Option<ChangeSetup> {
    let json: SetupJson = serde_json::from_value(value.clone()).ok()?;
    let xy = |p: [f64; 2]| MachineXy::new(p[0], p[1]);
    let plate = |t: Option<f64>| t.and_then(PlateMm::new);
    let measure = match (
        json.scenario.as_str(),
        json.at_mm,
        json.sensor_top_z_mm,
        json.plate_thickness_mm,
    ) {
        ("manual", None, None, None) => Measure::None,
        ("plate", Some(at), None, t @ Some(_)) => Measure::Plate {
            at: xy(at)?,
            thickness: plate(t)?,
        },
        ("sensor", Some(at), Some(top), None) => Measure::Sensor {
            at: xy(at)?,
            top: MachineZ::new(top)?,
        },
        ("plate_on_stock", at, None, t @ Some(_)) => Measure::OnStock {
            at: at
                .map(|p| WorkXy::new(p[0], p[1]))
                .map_or(Some(None), |p| p.map(Some))?,
            thickness: plate(t)?,
        },
        _ => return None,
    };
    let route: Option<Vec<MachineXy>> = json.route_mm.into_iter().map(xy).collect();
    Some(ChangeSetup {
        safe_z: MachineZ::new(json.safe_z_mm)?,
        change_at: json
            .change_at_mm
            .map(xy)
            .map_or(Some(None), |p| p.map(Some))?,
        spin_down: SpinDownS::new(json.spin_down_s)?,
        measure,
        probe_feed: ProbeFeedMmMin::new(json.probe_feed_mm_min)?,
        max_probe_travel: json
            .max_probe_travel_mm
            .is_finite()
            .then(|| Length::from_mm(json.max_probe_travel_mm))?,
        route: route?,
    })
}
