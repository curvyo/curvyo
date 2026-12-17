//! The GRBL laser G-code of a canonical program (ADR 0064 §7, §12, ADR 0069 §3; criteria 24 to 26,
//! 38; air assist per operation, ADR 0098 decision 6), moved from `curvyo-laser-core`.

use std::fmt::Write as _;

use super::addon::{FlowState, end_lines};
use crate::program::{
    AirDrive, Axes, Instruction, JobMode, LogicalOutput, MachineConfig, Mm, MmMin, Positioning,
    Program, RasterRun, fill,
};

/// The longest comment line, in characters (Proposal).
const MAX_COMMENT: usize = 80;

/// A machine point in µm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PointUm {
    x: i64,
    y: i64,
}

fn um(v: Mm) -> i64 {
    // invariant: machine coordinates in µm are far below 2^53
    #[allow(clippy::cast_possible_truncation)]
    let n = (v.0 * 1000.0).round() as i64;
    n
}

fn point(x: Mm, y: Mm) -> PointUm {
    PointUm { x: um(x), y: um(y) }
}

fn whole_feed(f: MmMin) -> u32 {
    // invariant: feeds are whole non-negative mm/min well below 2^32
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = f.0.round() as u32;
    n
}

/// The keys of the laser writer: `laser-grbl` and `laser-grblhal` differ only in the air
/// pump's output map, which is the config's.
pub const KEYS: [&str; 2] = ["laser-grbl", "laser-grblhal"];

/// Why a laser program is not written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteError {
    /// The config names no laser format.
    UnknownDialect(String),
    /// The program is not a laser job.
    WrongMode,
    /// The instruction at this index belongs to the spindle mode or has no laser spelling.
    OtherMode(usize),
}

/// The GRBL laser G-code of `program`, ASCII with LF line ends.
///
/// # Errors
/// [`WriteError`] for an unknown key, a spindle program or a spindle instruction.
pub fn write(program: &Program, config: &MachineConfig) -> Result<Vec<u8>, WriteError> {
    write_mapped(program, config).map(|(bytes, _)| bytes)
}

/// [`write`] and, per instruction, its first and last output line (from 1; first greater than
/// last: it wrote nothing).
///
/// # Errors
/// As [`write`].
pub fn write_mapped(
    program: &Program,
    config: &MachineConfig,
) -> Result<(Vec<u8>, Vec<(usize, usize)>), WriteError> {
    if !KEYS.contains(&config.dialect.as_str()) {
        return Err(WriteError::UnknownDialect(config.dialect.clone()));
    }
    if program.mode != JobMode::Laser {
        return Err(WriteError::WrongMode);
    }
    if let Some(index) = program.body.iter().position(|i| !spelled(i)) {
        return Err(WriteError::OtherMode(index));
    }
    let mut out = Writer::new(program, config);
    out.header(program, config);
    // The outputs go back to off after the program's last laser-off (the drive's end lines).
    let last_off = program
        .body
        .iter()
        .rposition(|i| matches!(i, Instruction::SpindleOff));
    let mut blocks = Vec::with_capacity(program.body.len());
    let mut lines = crate::cnc::LineCount::default();
    for (index, instruction) in program.body.iter().enumerate() {
        let first = lines.now(&out.text) + 1;
        out.step(instruction);
        if Some(index) == last_off {
            out.outputs_off();
        }
        blocks.push((first, lines.now(&out.text)));
    }
    Ok((out.text.into_bytes(), blocks))
}

/// Whether the laser spelling has the instruction.
fn spelled(i: &Instruction) -> bool {
    match i {
        Instruction::Comment(_)
        | Instruction::SpindleOff
        | Instruction::LaserArm { .. }
        | Instruction::Output { .. }
        | Instruction::AirAssist(_)
        | Instruction::RasterLine { .. }
        | Instruction::End => true,
        Instruction::Traverse(a) => a.x.is_some() && a.y.is_some(),
        Instruction::Feed { to, .. } => {
            (to.x.is_some() && to.y.is_some())
                || (to.x.is_none() && to.y.is_none() && to.z.is_some())
        }
        Instruction::Arc { .. }
        | Instruction::Dwell(_)
        | Instruction::Drill(_)
        | Instruction::ToolChange { .. }
        | Instruction::SpindleOn(_)
        | Instruction::Pause(_) => false,
    }
}

#[allow(clippy::struct_excessive_bools)]
// five independent modal states of the controller
struct Writer<'a> {
    /// How the Air pump's flow is written.
    air: Option<&'a AirDrive>,
    /// The maker's footer lines.
    footer: &'a [String],
    s_max: u16,
    text: String,
    relative: bool,
    /// The last written machine point (the job's home at the start).
    at: PointUm,
    z: i64,
    feed: Option<u32>,
    s: u32,
    m3: bool,
    laser_on: bool,
    air_on: bool,
    /// Whether the block of the current move has air assist.
    air_wanted: bool,
    /// The Air pump's last written flow.
    flow: FlowState,
}

impl<'a> Writer<'a> {
    fn new(program: &Program, config: &'a MachineConfig) -> Self {
        let (relative, at) = match program.positioning {
            Positioning::Absolute => (false, PointUm { x: 0, y: 0 }),
            Positioning::Relative => (true, PointUm { x: 0, y: 0 }),
        };
        Self {
            air: config.air.as_ref(),
            footer: &config.program_footer,
            s_max: config.laser_s_max,
            text: String::with_capacity(64 * program.body.len() + 4096),
            relative,
            at,
            z: 0,
            feed: None,
            s: 0,
            m3: false,
            laser_on: false,
            air_on: false,
            air_wanted: false,
            flow: FlowState::default(),
        }
    }

    fn line(&mut self, line: &str) {
        self.text.push_str(line);
        self.text.push('\n');
    }

    fn comment(&mut self, text: &str) {
        let ascii: String = text
            .chars()
            .map(|c| {
                if c.is_ascii_graphic() || c == ' ' {
                    c
                } else {
                    '_'
                }
            })
            .take(MAX_COMMENT - 2)
            .collect();
        let line = format!("; {ascii}");
        self.line(line.trim_end());
    }

    fn header(&mut self, program: &Program, config: &MachineConfig) {
        for line in &program.header {
            self.comment(line);
        }
        if config.home_first {
            self.line("$H");
        }
        self.line("G21");
        self.line(if self.relative { "G91" } else { "G90" });
        self.line("G17");
        let values = [("s_max", self.s_max.to_string())];
        for line in &config.program_header {
            self.text.push_str(&fill(line, &values));
            self.text.push('\n');
        }
    }

    fn outputs_off(&mut self) {
        if let Some(air) = self.air
            && self.flow.wrote()
        {
            for line in end_lines(air) {
                self.line(&line);
            }
        }
    }

    fn feed_word(&mut self, feed: u32, always: bool) -> String {
        if always || self.feed != Some(feed) {
            self.feed = Some(feed);
            format!(" F{feed}")
        } else {
            String::new()
        }
    }

    fn s_word(&mut self, s: u32) -> String {
        if self.s == s {
            String::new()
        } else {
            self.s = s;
            format!(" S{s}")
        }
    }

    fn travel(&mut self, to: PointUm) {
        if self.m3 && self.laser_on {
            self.line("M5");
            self.laser_on = false;
        }
        self.motion("G0", to, None, None);
    }

    /// One `G0` or `G1` line to machine point `machine`, with `F` and `S` where they change;
    /// written straight into the text (no line is built twice: a raster file has millions).
    fn motion(&mut self, code: &str, machine: PointUm, feed: Option<u32>, s: Option<u32>) {
        let shown = if self.relative {
            PointUm {
                x: machine.x - self.at.x,
                y: machine.y - self.at.y,
            }
        } else {
            machine
        };
        self.at = machine;
        self.text.push_str(code);
        self.text.push_str(" X");
        push_coordinate(&mut self.text, shown.x);
        self.text.push_str(" Y");
        push_coordinate(&mut self.text, shown.y);
        if let Some(feed) = feed
            && self.feed != Some(feed)
        {
            self.feed = Some(feed);
            let _ = write!(self.text, " F{feed}");
        }
        if let Some(s) = s
            && self.s != s
        {
            self.s = s;
            let _ = write!(self.text, " S{s}");
        }
        self.text.push('\n');
    }

    /// A laser-on `G1` to `to` at `feed` and `s` (M3 turns the laser on first; M8 the air while
    /// the block has it and it is off).
    fn burn(&mut self, to: PointUm, feed: u32, s: u32) {
        if self.air_wanted && !self.air_on {
            self.line("M8");
            self.air_on = true;
        }
        if self.m3 && !self.laser_on {
            self.line(&format!("M3 S{s}"));
            self.s = s;
            self.laser_on = true;
        }
        self.motion("G1", to, Some(feed), Some(s));
    }

    /// The Air pump's flow lines before a block's first move, laser off (`M5` first under M3).
    fn flow_lines(&mut self, flow: u8) {
        let Some(air) = self.air else {
            return;
        };
        let lines = self.flow.before(air, flow);
        if lines.is_empty() {
            return;
        }
        if self.m3 && self.laser_on {
            self.line("M5");
            self.laser_on = false;
        }
        for line in lines {
            self.line(&line);
        }
    }

    /// One sweep (criterion 19): per stretch of one `S` a `G1`; M4 writes the unburned
    /// stretches as `G1 … S0`, M3 as `G0` (with `M5` before).
    fn sweep(&mut self, feed: u32, runs: &[RasterRun]) {
        let mut pending: Option<(PointUm, u32)> = None;
        for run in runs {
            let s = s_value(run.power.0, self.s_max);
            let to = point(run.x, run.y);
            match pending {
                Some((_, held)) if held == s => pending = Some((to, s)),
                Some((at, held)) => {
                    self.sweep_run(at, feed, held);
                    pending = Some((to, s));
                }
                None => pending = Some((to, s)),
            }
        }
        if let Some((to, s)) = pending {
            self.sweep_run(to, feed, s);
        }
    }

    fn sweep_run(&mut self, to: PointUm, feed: u32, s: u32) {
        if s > 0 {
            self.burn(to, feed, s);
        } else if self.m3 {
            self.travel(to);
        } else {
            self.motion("G1", to, Some(feed), Some(0));
        }
    }

    fn step(&mut self, instruction: &Instruction) {
        match instruction {
            Instruction::Comment(text) => self.comment(text),
            Instruction::SpindleOff => {
                self.line("M5");
                self.laser_on = false;
            }
            Instruction::LaserArm { dynamic } => {
                self.m3 = !dynamic;
                if self.m3 {
                    self.line("M3 S0");
                    self.laser_on = true;
                } else {
                    self.line("M4 S0");
                }
            }
            Instruction::Output {
                output: LogicalOutput::AirPump,
                percent,
            } => self.flow_lines(*percent),
            Instruction::End => {
                let values = [("s_max", self.s_max.to_string())];
                for line in self.footer {
                    self.text.push_str(&fill(line, &values));
                    self.text.push('\n');
                }
            }
            Instruction::AirAssist(wanted) => {
                // M9 before the first move of a block without air while the air is on.
                self.air_wanted = *wanted;
                if !wanted && self.air_on {
                    self.line("M9");
                    self.air_on = false;
                }
            }
            Instruction::Traverse(Axes {
                x: Some(x),
                y: Some(y),
                ..
            }) => self.travel(point(*x, *y)),
            Instruction::Feed {
                to:
                    Axes {
                        x: None,
                        y: None,
                        z: Some(z),
                    },
                feed,
                ..
            } => {
                let z = um(*z);
                let shown = if self.relative { z - self.z } else { z };
                self.z = z;
                let f = self.feed_word(feed.map_or(0, whole_feed), true);
                let sw = self.s_word(0);
                self.line(&format!("G1 Z{}{f}{sw}", coordinate(shown)));
            }
            Instruction::Feed {
                to:
                    Axes {
                        x: Some(x),
                        y: Some(y),
                        ..
                    },
                feed,
                power,
            } => {
                let to = point(*x, *y);
                let feed = feed.map_or(0, whole_feed);
                match power {
                    Some(p) => {
                        let s = s_value(p.0, self.s_max);
                        self.burn(to, feed, s);
                    }
                    None => self.motion("G1", to, Some(feed), Some(0)),
                }
            }
            Instruction::RasterLine { feed, runs } => self.sweep(whole_feed(*feed), runs),
            // Refused before writing (`spelled`).
            _ => {}
        }
    }
}

/// GRBL's S of a power in tenths of a percent: `round(power × S-max / 100)` in integers.
#[must_use]
pub fn s_value(power_tenths: u16, max_power: u16) -> u32 {
    (u32::from(power_tenths) * u32::from(max_power) + 500) / 1000
}

/// `um` as millimetres with three decimals, never `-0.000`.
#[must_use]
pub fn coordinate(um: i64) -> String {
    let mut out = String::with_capacity(12);
    push_coordinate(&mut out, um);
    out
}

/// Appends [`coordinate`] of `um` to `out`.
fn push_coordinate(out: &mut String, um: i64) {
    if um < 0 {
        out.push('-');
    }
    let abs = um.unsigned_abs();
    let _ = write!(out, "{}.", abs / 1000);
    let frac = abs % 1000;
    for digit in [frac / 100, frac / 10 % 10, frac % 10] {
        out.push(char::from(b'0' + u8::try_from(digit).unwrap_or(0)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinates_have_three_decimals_and_no_negative_zero() {
        assert_eq!(coordinate(0), "0.000");
        assert_eq!(coordinate(1_250), "1.250");
        assert_eq!(coordinate(-5), "-0.005");
        assert_eq!(coordinate(-12_000), "-12.000");
    }

    #[test]
    fn s_is_the_rounded_share_of_s_max() {
        assert_eq!(s_value(1000, 1000), 1000);
        assert_eq!(s_value(355, 1000), 355);
        assert_eq!(s_value(355, 255), 91, "35.5 % of 255 = 90.5, rounds up");
        assert_eq!(s_value(10, 1), 0);
    }
}
