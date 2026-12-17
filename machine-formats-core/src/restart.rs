//! SPIKE (spec bkdk "Resume"): the restart candidates of a canonical program and the machine
//! state before each block, read from the typed program alone.

use crate::laser::s_value;
use crate::program::{
    ChangeStrategy, Instruction, JobMode, JobTool, MachineConfig, PerMille, Positioning, Program,
};

/// The machine state before a block in the dialect's terms: what a restart must rebuild.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    /// X, Y and Z in mm (`None`: not given yet).
    pub position: [Option<f64>; 3],
    /// The modal feed.
    pub feed: Option<f64>,
    /// The `S` in the controller's units (rpm or the laser's S range).
    pub power: f64,
    /// The spindle word in force: 0 (`M5`), 3 or 4.
    pub spindle: u8,
    /// Air assist or coolant on.
    pub coolant: bool,
}

/// Per block: a restart candidate? A motion, a whole drill hole (one canned cycle as a whole) or a
/// whole raster line, whose start position the program gives; never a tool change, never under
/// relative positioning (the start is the head position).
#[must_use]
pub fn candidates(program: &Program) -> Vec<bool> {
    let relative = program.positioning == Positioning::Relative;
    let mut known = [false; 2];
    program
        .body
        .iter()
        .map(|i| {
            let motion = matches!(
                i,
                Instruction::Traverse(_)
                    | Instruction::Feed { .. }
                    | Instruction::Arc { .. }
                    | Instruction::Drill(_)
                    | Instruction::RasterLine { .. }
            );
            let candidate = motion && !relative && known[0] && known[1];
            match i {
                Instruction::Traverse(a)
                | Instruction::Feed { to: a, .. }
                | Instruction::Arc { to: a, .. } => {
                    known[0] |= a.x.is_some();
                    known[1] |= a.y.is_some();
                }
                Instruction::Drill(_) | Instruction::RasterLine { .. } => known = [true, true],
                _ => {}
            }
            candidate
        })
        .collect()
}

/// The state before each block, from the program, the tool table and the config (the strategy's
/// change leaves the spindle on at the tool's speed at the safe height).
#[must_use]
#[allow(clippy::too_many_lines)] // one arm per instruction
pub fn states(program: &Program, tools: &[JobTool], config: &MachineConfig) -> Vec<State> {
    let laser = program.mode == JobMode::Laser;
    let s_max = config.laser_s_max;
    let mut st = State {
        position: [None; 3],
        feed: None,
        power: 0.0,
        spindle: 0,
        coolant: false,
    };
    // Laser: constant power (`M3`) toggles `M5`/`M3` around travels in the GRBL spelling.
    let mut constant = false;
    let mut wanted_air = false;
    let mut first_change = true;
    let mut out = Vec::with_capacity(program.body.len());
    let power = |p: PerMille| f64::from(s_value(p.0, s_max));
    let set = |st: &mut State, a: &crate::program::Axes| {
        for (k, v) in [a.x, a.y, a.z].into_iter().enumerate() {
            if let Some(v) = v {
                st.position[k] = Some(v.0);
            }
        }
    };
    for i in &program.body {
        out.push(st.clone());
        match i {
            Instruction::Traverse(a) => {
                if laser && constant && st.spindle == 3 {
                    st.spindle = 0;
                }
                set(&mut st, a);
            }
            Instruction::Feed { to, feed, power: p } => {
                if let Some(f) = feed {
                    st.feed = Some(f.0);
                }
                if laser {
                    match p {
                        Some(p) => {
                            if wanted_air {
                                st.coolant = true;
                            }
                            if constant {
                                st.spindle = 3;
                            }
                            st.power = power(*p);
                        }
                        None => st.power = 0.0,
                    }
                }
                set(&mut st, to);
            }
            Instruction::Arc { to, feed, .. } => {
                if let Some(f) = feed {
                    st.feed = Some(f.0);
                }
                set(&mut st, to);
            }
            Instruction::RasterLine { feed, runs } => {
                st.feed = Some(feed.0);
                for run in runs {
                    let s = power(run.power);
                    if s > 0.0 {
                        if wanted_air {
                            st.coolant = true;
                        }
                        if constant {
                            st.spindle = 3;
                        }
                        st.power = s;
                    } else if constant {
                        st.spindle = 0;
                    } else {
                        st.power = 0.0;
                    }
                    st.position[0] = Some(run.x.0);
                    st.position[1] = Some(run.y.0);
                }
            }
            Instruction::Drill(h) => {
                st.position = [Some(h.x.0), Some(h.y.0), Some(config.clear_z)];
                if let Some(f) = h.feed {
                    st.feed = Some(f.0);
                }
            }
            Instruction::ToolChange { tool } => {
                if !std::mem::take(&mut first_change) {
                    let speed = tools
                        .iter()
                        .find(|t| t.number == *tool)
                        .map_or(0, |t| t.speed);
                    st.spindle = 3;
                    st.power = f64::from(speed);
                    st.position[2] = Some(config.clear_z);
                    if let Some(ChangeStrategy::ManualPause { probe: Some(p), .. }) = &config.change
                    {
                        st.feed = Some(p.feed.0);
                    }
                }
            }
            Instruction::SpindleOn(rpm) => {
                st.spindle = 3;
                st.power = f64::from(*rpm);
            }
            Instruction::SpindleOff => st.spindle = 0,
            Instruction::LaserArm { dynamic } => {
                constant = !dynamic;
                st.spindle = if *dynamic { 4 } else { 3 };
                st.power = 0.0;
            }
            Instruction::AirAssist(on) => {
                wanted_air = *on;
                if !on {
                    st.coolant = false;
                }
            }
            Instruction::Comment(_)
            | Instruction::Dwell(_)
            | Instruction::Output { .. }
            | Instruction::Pause(_)
            | Instruction::End => {}
        }
    }
    out
}
