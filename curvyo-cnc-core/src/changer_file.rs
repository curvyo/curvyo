//! The stored form of a tool changer (`specs/3q0n` slice 9, ADR qyhc decision 1): one JSON
//! object, the same in the machine record (format 19) and in the page's profile copy. A value
//! that does not read makes the whole changer unread (`None`), never a guessed one.

use curvyo_document_core::Length;
use serde::{Deserialize, Serialize};

use crate::change_setup::{MachineXy, MachineZ};
use crate::changer_setup::{ChangerPath, ChangerSetup, Drawbar, DrawbarWord, Pocket, Sensor};
use crate::units::{DrawbarDwellS, ProbeFeedMmMin, SpinDownS};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PocketJson {
    tool: u32,
    at_mm: [f64; 2],
    pick_z_mm: f64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ChangerJson {
    path: String,
    pockets: Vec<PocketJson>,
    drawbar_word: String,
    drawbar_dwell_s: f64,
    sensor_at_mm: [f64; 2],
    sensor_top_z_mm: f64,
    safe_z_mm: f64,
    spin_down_s: f64,
    probe_feed_mm_min: f64,
    max_probe_travel_mm: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    route_mm: Vec<[f64; 2]>,
}

/// The stored spelling of a path.
#[must_use]
pub const fn path_key(path: ChangerPath) -> &'static str {
    match path {
        ChangerPath::Written => "written",
        ChangerPath::ControllerMacro => "controller_macro",
    }
}

/// The changer as its stored JSON value.
#[must_use]
pub fn write_changer(changer: &ChangerSetup) -> serde_json::Value {
    let xy = |p: MachineXy| [p.x(), p.y()];
    let json = ChangerJson {
        path: path_key(changer.path).to_owned(),
        pockets: changer
            .pockets
            .iter()
            .map(|p| PocketJson {
                tool: p.tool,
                at_mm: xy(p.at),
                pick_z_mm: p.pick_z.get(),
            })
            .collect(),
        drawbar_word: match changer.drawbar.word {
            DrawbarWord::Mist => "M7",
            DrawbarWord::Flood => "M8",
        }
        .to_owned(),
        drawbar_dwell_s: changer.drawbar.dwell.get(),
        sensor_at_mm: xy(changer.sensor.at),
        sensor_top_z_mm: changer.sensor.top.get(),
        safe_z_mm: changer.safe_z.get(),
        spin_down_s: changer.spin_down.get(),
        probe_feed_mm_min: changer.probe_feed.get(),
        max_probe_travel_mm: changer.max_probe_travel.as_mm(),
        route_mm: changer.route.iter().copied().map(xy).collect(),
    };
    serde_json::to_value(json).unwrap_or(serde_json::Value::Null)
}

/// The changer a stored value holds; `None` when it is damaged: an unknown key, path or word, or
/// a value out of its range.
#[must_use]
pub fn read_changer(value: &serde_json::Value) -> Option<ChangerSetup> {
    let json: ChangerJson = serde_json::from_value(value.clone()).ok()?;
    let xy = |p: [f64; 2]| MachineXy::new(p[0], p[1]);
    let path = match json.path.as_str() {
        "written" => ChangerPath::Written,
        "controller_macro" => ChangerPath::ControllerMacro,
        _ => return None,
    };
    let word = match json.drawbar_word.as_str() {
        "M7" => DrawbarWord::Mist,
        "M8" => DrawbarWord::Flood,
        _ => return None,
    };
    let pockets: Option<Vec<Pocket>> = json
        .pockets
        .iter()
        .map(|p| {
            Some(Pocket {
                tool: p.tool,
                at: xy(p.at_mm)?,
                pick_z: MachineZ::new(p.pick_z_mm)?,
            })
        })
        .collect();
    let route: Option<Vec<MachineXy>> = json.route_mm.into_iter().map(xy).collect();
    Some(ChangerSetup {
        path,
        pockets: pockets?,
        drawbar: Drawbar {
            word,
            dwell: DrawbarDwellS::new(json.drawbar_dwell_s)?,
        },
        sensor: Sensor {
            at: xy(json.sensor_at_mm)?,
            top: MachineZ::new(json.sensor_top_z_mm)?,
        },
        safe_z: MachineZ::new(json.safe_z_mm)?,
        spin_down: SpinDownS::new(json.spin_down_s)?,
        probe_feed: ProbeFeedMmMin::new(json.probe_feed_mm_min)?,
        max_probe_travel: json
            .max_probe_travel_mm
            .is_finite()
            .then(|| Length::from_mm(json.max_probe_travel_mm))?,
        route: route?,
    })
}
