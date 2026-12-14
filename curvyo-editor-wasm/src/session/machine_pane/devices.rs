//! The Jog tab's arm machine for keyboard and gamepads, one per window (`specs/3q0n` slice 5,
//! ADR w7dv decision 3): the page passes each key, snapshot and fact in as JSON with its own
//! monotonic time and gets the pad presses, releases and disarm causes back with the devices'
//! state. Never saved.

use std::time::Duration;

use curvyo_connector_core::{DeviceView, Input, JogOut};
use serde::Serialize;

use super::Session;

/// What one input answers with.
#[derive(Debug, Serialize)]
struct Answer {
    outs: Vec<JogOut>,
    view: Vec<DeviceView>,
}

/// The monotonic time of the page as a `Duration`; a negative or odd value reads as zero.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // milliseconds since load
fn at(now_ms: f64) -> Duration {
    if now_ms.is_finite() && now_ms > 0.0 {
        Duration::from_millis(now_ms as u64)
    } else {
        Duration::ZERO
    }
}

impl Session {
    /// Takes `input` (an `Input` as JSON) at `now_ms`; `{"outs","view"}`. An input that is not
    /// one changes nothing and answers `{"outs":[],"view":[..]}`.
    pub fn machine_devices_json(&mut self, input: &str, now_ms: f64) -> String {
        let now = at(now_ms);
        let devices = &mut self.machine_pane.devices;
        let outs = match serde_json::from_str::<Input>(input) {
            Ok(input) => devices.input(input, now),
            Err(_) => Vec::new(),
        };
        let view = devices.view(now);
        serde_json::to_string(&Answer { outs, view }).unwrap_or_else(|_| "null".to_owned())
    }
}
