//! What `linuxcncrsh` replies to the status `get`s, as facts (S10a-C8). A fact is set only from a
//! reply that names it, never guessed. The reply shape (`<NAME> <value>`) and the state words
//! are **unverified** assumptions, see `rsh.rs`.

use curvyo_connector_core::facts::{FACTS, Fact, Report};

/// The facts the replies reported so far; every field is `None` until a reply names it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Facts {
    /// `ESTOP`: the emergency stop is on.
    pub estop: Option<bool>,
    /// `MACHINE`: the machine is switched on.
    pub machine_on: Option<bool>,
    /// `PROGRAM_STATUS`: a program runs or is paused.
    pub program_active: Option<bool>,
    /// `ABS_ACT_POS`: the machine position, per axis.
    pub position: Option<Vec<f64>>,
    /// `TOOL`: the tool number.
    pub tool: Option<i64>,
    /// `PROBE_TRIPPED`: the probe is closed.
    pub probe: Option<bool>,
    /// `SPINDLE`: the spindle runs.
    pub spindle: Option<bool>,
    /// When a reply last named the machine state (`MACHINE` or `PROGRAM_STATUS`).
    pub state_at: Option<std::time::Duration>,
}

fn on_off(value: &str) -> Option<bool> {
    match value.to_ascii_uppercase().as_str() {
        "ON" | "TRUE" | "1" | "YES" => Some(true),
        "OFF" | "FALSE" | "0" | "NO" => Some(false),
        _ => None,
    }
}

impl Facts {
    /// Takes one reply line read at `at`; a line that names no fact changes nothing.
    pub fn take_at(&mut self, line: &str, at: std::time::Duration) {
        let name = line.split_whitespace().next().map(str::to_ascii_uppercase);
        self.take(line);
        if matches!(name.as_deref(), Some("MACHINE" | "PROGRAM_STATUS")) {
            self.state_at = Some(at);
        }
    }

    /// Takes one reply line; a line that names no fact changes nothing.
    pub fn take(&mut self, line: &str) {
        let mut words = line.split_whitespace();
        let Some(name) = words.next() else { return };
        let rest: Vec<&str> = words.collect();
        let first = rest.first().copied().unwrap_or("");
        match name.to_ascii_uppercase().as_str() {
            "ESTOP" => self.estop = on_off(first).or(self.estop),
            "MACHINE" => self.machine_on = on_off(first).or(self.machine_on),
            "PROBE_TRIPPED" => self.probe = on_off(first).or(self.probe),
            "SPINDLE" => self.spindle = on_off(first).or(self.spindle),
            "PROGRAM_STATUS" => {
                self.program_active = match first.to_ascii_uppercase().as_str() {
                    "IDLE" => Some(false),
                    "RUNNING" | "PAUSED" => Some(true),
                    _ => self.program_active,
                };
            }
            "TOOL" => self.tool = first.parse().ok().or(self.tool),
            "ABS_ACT_POS" => {
                let axes: Vec<f64> = rest.iter().filter_map(|w| w.parse().ok()).collect();
                if !axes.is_empty() && axes.len() == rest.len() {
                    self.position = Some(axes);
                }
            }
            _ => {}
        }
    }

    /// Whether `fact` has been reported, from the reply that names it; `None` when it has not or
    /// when the controller kind does not report it at all.
    #[must_use]
    pub fn reported(&self, fact: Fact) -> bool {
        match fact {
            Fact::Stopped => self.program_active.is_some(),
            Fact::Position => self.position.is_some(),
            Fact::Spindle => self.spindle.is_some(),
            Fact::ToolInSpindle => self.tool.is_some(),
            Fact::ProbePin => self.probe.is_some(),
            Fact::DoorOrEstop => self.estop.is_some(),
            Fact::MotorsEnergised | Fact::Brake => false,
        }
    }
}

/// The `get` lines to send: one per field the table says `LinuxCNC` reports, and the machine state
/// the settings write needs.
#[must_use]
pub fn poll_lines() -> Vec<&'static str> {
    let mut lines: Vec<&'static str> = FACTS
        .iter()
        .filter_map(|(_, _, linuxcnc)| match linuxcnc {
            Report::Reported(field) => Some(*field),
            Report::NotReported => None,
        })
        .collect();
    lines.push("get machine");
    lines
}
