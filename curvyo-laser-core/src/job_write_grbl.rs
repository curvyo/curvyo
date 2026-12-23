//! The GRBL G-code bytes of a job (ADR 0064 §7, §12, ADR 0069 §3; criteria 24 to 26, 38; air
//! assist per operation, ADR 0098 decision 6): a pure function of the job, so the same job always
//! gives the same bytes.

use std::fmt::Write as _;

use curvyo_library_core::fill;

use crate::job_input::{PointUm, mm_of_um};
use crate::job_moves::{Block, Job, Move, MoveKind};
use crate::job_raster_rows::run_power;
use crate::job_write_addon::{AirOut, FlowState};
use crate::operation_settings::Role;

/// The longest comment line, in characters (Proposal).
const MAX_COMMENT: usize = 80;

/// The GRBL G-code of `job`, ASCII with LF line ends.
#[must_use]
pub fn write_grbl(job: &Job) -> Vec<u8> {
    write_grbl_air(job, job.air.as_ref())
}

/// [`write_grbl`] with the flow lines of `air` instead of the job's own (Send writes markers
/// only for a hook the connector announced, `specs/qg91-machine-heads` adrs H15).
#[must_use]
pub fn write_grbl_air(job: &Job, air: Option<&AirOut>) -> Vec<u8> {
    write_grbl_marked(job, air).bytes
}

/// Where the two reference crosses lie in the written text (`specs/x0k2-continue-job` adrs X14).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkSpan {
    /// The first and the last line of the crosses, counted from 1 as `str::lines` does.
    pub lines: [u32; 2],
    /// The centres of the crosses in the file's own coordinates, in mm.
    pub centres: [[f64; 2]; 2],
}

/// What `write_grbl_marked` gives: the bytes and where the marks are in them.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    /// The file.
    pub bytes: Vec<u8>,
    /// The marks' span; `None` when the job makes none.
    pub marks: Option<MarkSpan>,
}

/// [`write_grbl_air`] with the span of the reference crosses in the bytes it writes.
#[must_use]
pub fn write_grbl_marked(job: &Job, air: Option<&AirOut>) -> Written {
    let mut out = Writer::new(job, air);
    out.header();
    let (last, body) = match job.moves.split_last() {
        Some((last, body)) if last.kind == MoveKind::Travel => (Some(last), body),
        _ => (None, job.moves.as_slice()),
    };
    let mark_end = job
        .marks
        .and_then(|_| body.iter().rposition(|m| m.kind == MoveKind::Mark));
    let (mut first, mut final_line) = (0, 0);
    for (index, m) in body.iter().enumerate() {
        if index == 0 && mark_end.is_some() {
            first = out.lines_written() + 1;
        }
        out.step(m);
        if Some(index) == mark_end {
            final_line = out.lines_written();
        }
    }
    let marks = job
        .marks
        .filter(|_| mark_end.is_some())
        .map(|centres| MarkSpan {
            lines: [first, final_line],
            centres: centres.map(|c| {
                let m = job.machine_point(c);
                [mm_of_um(m.x), mm_of_um(m.y)]
            }),
        });
    out.line("M5");
    out.laser_on = false;
    if let Some(air) = air
        && out.flow.wrote()
    {
        for line in air.end_lines() {
            out.line(&line);
        }
    }
    if out.air_on {
        out.line("M9");
    }
    if let Some(last) = last {
        out.travel(last.to);
    }
    out.program(false);
    Written {
        bytes: out.text.into_bytes(),
        marks,
    }
}

#[allow(clippy::struct_excessive_bools)]
// five independent modal states of the controller
struct Writer<'a> {
    job: &'a Job,
    /// How the Air pump's flow is written.
    air: Option<&'a AirOut>,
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
    /// The block of the last move, for the add-on lines at an operation boundary.
    block: Option<usize>,
    /// The Air pump's last written flow.
    flow: FlowState,
}

impl<'a> Writer<'a> {
    fn new(job: &'a Job, air: Option<&'a AirOut>) -> Self {
        Self {
            job,
            air,
            text: String::with_capacity(64 * job.moves.len() + 4096),
            relative: job.start.relative(),
            at: job.machine_point(job.home),
            z: 0,
            feed: None,
            s: 0,
            m3: !job.machine.laser_mode,
            laser_on: false,
            air_on: false,
            air_wanted: false,
            block: None,
            flow: FlowState::default(),
        }
    }

    /// How many lines the text holds so far.
    fn lines_written(&self) -> u32 {
        u32::try_from(self.text.bytes().filter(|&b| b == b'\n').count()).unwrap_or(u32::MAX)
    }

    fn line(&mut self, line: &str) {
        self.text.push_str(line);
        self.text.push('\n');
    }

    /// The profile's header lines (after the modal lines, before the first laser word) or footer
    /// lines (after the last move), as typed, `{s_max}` filled (ADR hg07, S3-C1, S3-C6).
    fn program(&mut self, header: bool) {
        let program = &self.job.machine.program;
        let lines = if header {
            &program.header
        } else {
            &program.footer
        };
        let values = [("s_max", self.job.machine.max_power.get().to_string())];
        for line in lines {
            self.text.push_str(&fill(line, &values));
            self.text.push('\n');
        }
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

    fn header(&mut self) {
        let job = self.job;
        self.comment(&format!("Curvyo job: {}", job.name));
        self.comment(&format!("Machine: {}", job.machine.name));
        for (index, block) in job.blocks.iter().enumerate() {
            self.comment(&format!("{} {}", index + 1, block.name));
        }
        if job.start.homes() {
            self.line("$H");
        }
        self.line("G21");
        self.line(if self.relative { "G91" } else { "G90" });
        self.line("G17");
        self.program(true);
        self.line("M5");
        if self.m3 {
            self.line("M3 S0");
            self.laser_on = true;
        } else {
            self.line("M4 S0");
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

    /// One `G0` or `G1` line to page point `to`, with `F` and `S` where they change; written
    /// straight into the text (no line is built twice: a raster file has millions of them).
    fn motion(&mut self, code: &str, to: PointUm, feed: Option<u32>, s: Option<u32>) {
        let machine = self.job.machine_point(to);
        let shown = if self.relative {
            PointUm::new(machine.x - self.at.x, machine.y - self.at.y)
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
    fn flow_lines(&mut self, flow: Option<crate::machine_profile_addons::FlowPercent>) {
        let (Some(air), Some(flow)) = (self.air, flow) else {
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
    fn sweep(&mut self, block: &Block, role: Role, index: u32) {
        let Some(sweep) = self.job.sweep(index) else {
            return;
        };
        let numbers = block.of(role);
        let (set, lowest) = (
            numbers.power.tenths(),
            block.numbers.options.image.lowest_power_tenths,
        );
        let max_power = self.job.machine.max_power.get();
        let feed = numbers.feed.get();
        let mut pending: Option<(PointUm, u32)> = None;
        for run in sweep.runs() {
            let s = s_value(run_power(run.level, set, lowest), max_power);
            match pending {
                Some((_, held)) if held == s => pending = Some((run.to, s)),
                Some((to, held)) => {
                    self.sweep_run(to, feed, held);
                    pending = Some((run.to, s));
                }
                None => pending = Some((run.to, s)),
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

    fn step(&mut self, m: &Move) {
        let Some(block) = self.job.blocks.get(m.block) else {
            if m.kind == MoveKind::Travel {
                self.travel(m.to);
            }
            return;
        };
        if self.block != Some(m.block) {
            self.block = Some(m.block);
            self.flow_lines(block.flow);
        }
        // M9 before the first move of a block without air while the air is on.
        self.air_wanted = block.air;
        if !block.air && self.air_on {
            self.line("M9");
            self.air_on = false;
        }
        match m.kind {
            MoveKind::Travel => self.travel(m.to),
            MoveKind::Burn { role, .. } => {
                let numbers = block.of(role);
                let s = s_value(numbers.power.tenths(), self.job.machine.max_power.get());
                self.burn(m.to, numbers.feed.get(), s);
            }
            MoveKind::Mark => {
                let numbers = block.of(Role::Main);
                let s = s_value(numbers.power.tenths(), self.job.machine.max_power.get());
                self.burn(m.to, numbers.feed.get(), s);
            }
            MoveKind::Sweep { role, sweep, .. } => self.sweep(block, role, sweep),
            MoveKind::RunOut(role) => {
                self.motion("G1", m.to, Some(block.of(role).feed.get()), Some(0));
            }
            MoveKind::Z(z) => {
                let shown = if self.relative { z - self.z } else { z };
                self.z = z;
                let f = self.feed_word(block.of(Role::Main).feed.get(), true);
                let sw = self.s_word(0);
                self.line(&format!("G1 Z{}{f}{sw}", coordinate(shown)));
            }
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
