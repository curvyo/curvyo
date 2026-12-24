//! What `linuxcncrsh` replies to the status `get`s, as facts (S10a-C8). A fact is set only from a
//! reply that names it, never guessed. The reply shape (`<NAME> <value>`) and the state words
//! are the ones the simulator showed (`rsh.rs`); `get spindle` is not polled, it ends `LinuxCNC`.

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
    /// `SPINDLE`: the spindle runs (never polled, see `poll_lines`).
    pub spindle: Option<bool>,
    /// `REL_ACT_POS`: the position in the active work coordinates, per axis.
    pub relative: Option<Vec<f64>>,
    /// `JOINT_HOMED n`: whether joint 0, 1 and 2 are homed.
    pub homed: [Option<bool>; 3],
    /// When a reply last named the machine state (`MACHINE` or `PROGRAM_STATUS`).
    pub state_at: Option<std::time::Duration>,
}

fn yes_no(value: &str) -> Option<bool> {
    match value.to_ascii_uppercase().as_str() {
        "YES" => Some(true),
        "NO" => Some(false),
        _ => None,
    }
}

fn axes(words: &[&str]) -> Option<Vec<f64>> {
    let axes: Vec<f64> = words.iter().filter_map(|w| w.parse().ok()).collect();
    (!axes.is_empty() && axes.len() == words.len()).then_some(axes)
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
            "ABS_ACT_POS" => self.position = axes(&rest).or(self.position.take()),
            "REL_ACT_POS" => self.relative = axes(&rest).or(self.relative.take()),
            "JOINT_HOMED" => {
                let joint = first.parse::<usize>().ok().filter(|j| *j < 3);
                let state = rest.get(1).copied().and_then(yes_no);
                if let (Some(joint), Some(state)) = (joint, state) {
                    self.homed[joint] = Some(state);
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

impl Facts {
    /// The head's machine position and the work offset in force, in millimetres (`abs - rel`),
    /// when both replies came: what a continue checks the workpiece against.
    #[must_use]
    pub fn machine_position(&self) -> Option<([f64; 3], [f64; 3])> {
        let (abs, rel) = (self.position.as_ref()?, self.relative.as_ref()?);
        let at = |v: &[f64], i: usize| v.get(i).copied();
        let mut machine = [0.0; 3];
        let mut offset = [0.0; 3];
        for i in 0..3 {
            machine[i] = at(abs, i)?;
            offset[i] = machine[i] - at(rel, i)?;
        }
        Some((machine, offset))
    }

    /// Every one of X, Y and Z is homed (`Some(false)` as soon as one says it is not), once the
    /// replies came.
    #[must_use]
    pub fn all_homed(&self) -> Option<bool> {
        if self.homed.contains(&Some(false)) {
            return Some(false);
        }
        self.homed
            .iter()
            .copied()
            .try_fold(true, |all, joint| joint.map(|j| all && j))
    }
}

/// The `get` lines of a status turn: one per field the table says `LinuxCNC` reports, the machine state, the work position and the homed
/// joints.
#[must_use]
pub fn poll_lines() -> Vec<&'static str> {
    let mut lines: Vec<&'static str> = FACTS
        .iter()
        .filter_map(|(_, _, linuxcnc)| match linuxcnc {
            Report::Reported(field) => Some(*field),
            Report::NotReported => None,
        })
        .collect();
    lines.extend([
        "get machine",
        "get rel_act_pos",
        "get joint_homed 0",
        "get joint_homed 1",
        "get joint_homed 2",
    ]);
    lines
}
