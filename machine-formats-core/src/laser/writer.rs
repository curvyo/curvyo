//! The laser G-code bytes of a job, spelled by the dialect's row (ADR 0064 §7, §12, ADR 0069 §3; criteria 24 to 26, 38; air
//! assist per operation, ADR 0098 decision 6): a pure function of the job, so the same job always
//! gives the same bytes.

use std::fmt::Write as _;

use super::Dialect;
use super::addon::{AirDrive, FlowState};
use super::dialects::{LaserRules, PowerWords, Scale};
use super::numbers::{coordinate, push_coordinate, push_s, s_value};
use super::program::{BlockChange, LaserMove, LaserProgram, MoveKind, SweepRun, Um, mm_of_um};
use crate::gcode::fill;
use crate::units::{Mm, PerMille};

/// The longest comment line, in characters (Proposal).
const MAX_COMMENT: usize = 80;

/// Where the two reference crosses lie in the written text (`specs/x0k2-continue-job` adrs X14).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkSpan {
    /// The first and the last line of the crosses, counted from 1 as `str::lines` does.
    pub lines: [u32; 2],
    /// The centres of the crosses in the file's own coordinates, in mm.
    pub centres: [[Mm; 2]; 2],
}

/// What [`write`](super::write) gives: the bytes and where the marks are in them.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    /// The file.
    pub bytes: Vec<u8>,
    /// The marks' span; `None` when the job makes none.
    pub marks: Option<MarkSpan>,
    /// Per move, the lines it wrote: from the first line index (0-based) to the one after the
    /// last.
    pub spans: Vec<[u32; 2]>,
}

/// The text of `program` in `dialect`, ASCII with LF line ends, the Air pump's flow lines written as
/// `air` says, with the span of the reference crosses in the bytes.
pub(super) fn write_marked(
    program: &LaserProgram,
    dialect: Dialect,
    air: Option<&AirDrive>,
) -> Written {
    let job = program;
    let mut out = Writer::new(job, dialect.row(), air);
    out.header();
    let (last, body) = match job.moves.split_last() {
        Some((last, body)) if last.kind == MoveKind::Travel => (Some(last), body),
        _ => (None, job.moves.as_slice()),
    };
    let mark_end = job.marks.and_then(|_| {
        body.iter()
            .rposition(|m| matches!(m.kind, MoveKind::Mark { .. }))
    });
    let (mut first, mut final_line) = (0, 0);
    let mut spans = Vec::with_capacity(job.moves.len());
    for (index, m) in body.iter().enumerate() {
        if index == 0 && mark_end.is_some() {
            first = out.lines_written() + 1;
        }
        let from = out.line_count();
        out.step(m);
        spans.push([from, out.line_count()]);
        if Some(index) == mark_end {
            final_line = out.lines_written();
        }
    }
    let marks = job
        .marks
        .filter(|_| mark_end.is_some())
        .map(|centres| MarkSpan {
            lines: [first, final_line],
            centres: centres.map(|c| [Mm(mm_of_um(c.x)), Mm(mm_of_um(c.y))]),
        });
    if let Some(end) = out.row.power.end() {
        out.line(end);
    }
    out.laser_on = false;
    // the changes before the closing travel stand before the end, never dropped with it
    if let Some(block) = last.and_then(|m| job.blocks.get(m.block).map(|b| (m.block, b)))
        && out.block != Some(block.0)
    {
        out.block = Some(block.0);
        out.flow_lines(block.1.flow);
        out.switch_lines(&block.1.switches);
    }
    if let Some(air) = air
        && out.flow.wrote()
    {
        let closing = air.end_lines();
        for line in &closing {
            out.line(line);
        }
        if !closing.is_empty() {
            out.flow.closed(air, 0);
        }
    }
    out.switch_lines(&job.end_switches);
    out.air_off();
    if let Some(last) = last {
        let from = out.line_count();
        out.travel(last.to);
        spans.push([from, out.line_count()]);
    }
    out.program(false);
    Written {
        bytes: out.text.into_bytes(),
        marks,
        spans,
    }
}

#[allow(clippy::struct_excessive_bools)]
// five independent modal states of the controller
struct Writer<'a> {
    job: &'a LaserProgram,
    /// The dialect's row.
    row: &'static LaserRules,
    /// How the Air pump's flow is written.
    air: Option<&'a AirDrive>,
    text: String,
    relative: bool,
    /// The last written machine point (the job's home at the start).
    at: Um,
    z: i64,
    feed: Option<u32>,
    /// The last written `S` in the row's integer (per mille for a fraction); `None` while the controller's is unknown.
    s: Option<u32>,
    m3: bool,
    laser_on: bool,
    air_on: bool,
    /// Whether the block of the current move has air assist.
    air_wanted: bool,
    /// The block of the last move, for the add-on lines at an operation boundary.
    block: Option<usize>,
    /// The Air pump's last written flow.
    flow: FlowState,
    /// How far `text` was scanned for line ends and how many it held.
    scanned: (usize, u32),
}

impl<'a> Writer<'a> {
    fn new(job: &'a LaserProgram, row: &'static LaserRules, air: Option<&'a AirDrive>) -> Self {
        Self {
            job,
            row,
            air,
            text: String::with_capacity(64 * job.moves.len() + 4096),
            relative: job.relative,
            at: job.home,
            z: 0,
            feed: None,
            s: None,
            // invariant: a row without a constant mode (`Motion`) is never given a constant job: `laser::write` refuses it first (`lacks`)
            m3: job.constant_power && !matches!(row.power, PowerWords::Motion),
            laser_on: false,
            air_on: false,
            air_wanted: false,
            block: None,
            flow: FlowState::default(),
            scanned: (0, 0),
        }
    }

    /// How many lines the text holds, counted from where the last call stopped.
    fn line_count(&mut self) -> u32 {
        let (from, count) = self.scanned;
        let added = self.text[from..].matches('\n').count();
        let count = count + u32::try_from(added).unwrap_or(u32::MAX);
        self.scanned = (self.text.len(), count);
        count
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
        let lines = if header {
            &self.job.header_lines
        } else {
            &self.job.footer_lines
        };
        let values = [(
            "s_max",
            self.row.scale.s_max(self.job.max_power).to_string(),
        )];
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
        if let Some(notes) = &job.notes {
            for note in notes {
                self.comment(note);
            }
        } else {
            self.comment(&job.title.clone());
            self.comment(&format!("Machine: {}", job.machine_name));
            for (index, block) in job.blocks.iter().enumerate() {
                self.comment(&format!("{} {}", index + 1, block.name));
            }
        }
        // invariant: a job that homes is never given a row without a home word: `laser::write` refuses it first (`lacks`)
        if let (true, Some(home)) = (job.homes, self.row.home) {
            self.line(home);
        }
        if let Some(units) = self.row.units {
            self.line(units);
        }
        self.line(if self.relative { "G91" } else { "G90" });
        if let Some(plane) = self.row.plane {
            self.line(plane);
        }
        self.program(true);
        let power = self.row.power;
        if let Some(off) = power.start() {
            self.line(off);
        }
        if let Some(mode) = power.mode(self.m3) {
            let mut line = format!("{mode} S");
            push_s(&mut line, self.row.scale, 0);
            self.line(&line);
            self.s = Some(0);
            self.laser_on = self.m3;
        }
    }

    /// The air-off word before a block without air and at the end, while the air is on.
    fn air_off(&mut self) {
        if self.air_on {
            // invariant: the air is only on where the row has air words: `laser::write` refuses air otherwise first (`lacks`)
            if let Some(air) = self.row.air {
                self.line(air.off);
            }
            self.air_on = false;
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
        if self.s == Some(s) {
            String::new()
        } else {
            self.s = Some(s);
            let mut word = String::from(" S");
            push_s(&mut word, self.row.scale, s);
            word
        }
    }

    fn travel(&mut self, to: Um) {
        self.beam_off();
        self.motion("G0", to, None, None);
    }

    /// The beam-off word before a travel or an output change under constant power, where the row has to switch the beam.
    fn beam_off(&mut self) {
        if self.m3
            && self.laser_on
            && let Some(off) = self.row.power.travel_off()
        {
            self.line(off);
            self.laser_on = false;
        }
    }

    /// One `G0` or `G1` line to page point `to`, with `F` and `S` where they change; written
    /// straight into the text (no line is built twice: a raster file has millions of them).
    fn motion(&mut self, code: &str, to: Um, feed: Option<u32>, s: Option<u32>) {
        let machine = to;
        let shown = if self.relative {
            Um::new(machine.x - self.at.x, machine.y - self.at.y)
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
            && self.s != Some(s)
        {
            self.s = Some(s);
            self.text.push_str(" S");
            push_s(&mut self.text, self.row.scale, s);
        }
        self.text.push('\n');
    }

    /// A laser-on `G1` to `to` at `feed` and `s` (M3 turns the laser on first; M8 the air while
    /// the block has it and it is off).
    fn burn(&mut self, to: Um, feed: u32, s: u32) {
        if self.air_wanted && !self.air_on {
            // invariant: air is only wanted where the row has air words: `laser::write` refuses air otherwise first (`lacks`)
            if let Some(air) = self.row.air {
                self.line(air.on);
                self.air_on = true;
            }
        }
        if self.m3 && !self.laser_on {
            if self.row.power.switches_on_burn()
                && let Some(mode) = self.row.power.mode(true)
            {
                let mut line = format!("{mode} S");
                push_s(&mut line, self.row.scale, s);
                self.line(&line);
                self.s = Some(s);
            }
            self.laser_on = true;
        }
        self.motion("G1", to, Some(feed), Some(s));
    }

    /// The Air pump's flow lines before a block's first move, laser off (`M5` first under M3).
    fn flow_lines(&mut self, flow: Option<u8>) {
        let (Some(air), Some(flow)) = (self.air, flow) else {
            return;
        };
        let lines = self.flow.before(air, flow);
        self.dark_lines(&lines);
    }

    /// The output changes of `switches`, laser off.
    fn switch_lines(&mut self, switches: &[BlockChange]) {
        let mut lines: Vec<String> = Vec::new();
        for change in switches {
            match (change, self.air) {
                (BlockChange::Flow(flow), Some(air)) => lines.extend(self.flow.before(air, *flow)),
                // invariant: the translation makes a flow only for a machine with an air drive
                (BlockChange::Flow(_), None) => {}
                (BlockChange::Output(switch), _) => lines.extend(switch.lines()),
            }
        }
        self.dark_lines(&lines);
    }

    /// `lines` with the laser off (`M5` first under M3); nothing for no lines.
    fn dark_lines(&mut self, lines: &[String]) {
        if lines.is_empty() {
            return;
        }
        self.beam_off();
        for line in lines {
            self.line(line);
        }
    }

    /// One sweep (criterion 19): per stretch of one `S` a `G1`; M4 writes the unburned
    /// stretches as `G1 … S0`, M3 as `G0` (with `M5` before).
    fn sweep(&mut self, sweep: &[SweepRun], feed: u32) {
        let mut pending: Option<(Um, u32)> = None;
        for run in sweep {
            let s = self.s_of(run.power);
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

    fn sweep_run(&mut self, to: Um, feed: u32, s: u32) {
        if s > 0 {
            self.burn(to, feed, s);
        } else if self.m3 {
            self.travel(to);
        } else {
            self.motion("G1", to, Some(feed), Some(0));
        }
    }

    /// The row's integer `S` of a power.
    fn s_of(&self, power: PerMille) -> u32 {
        match self.row.scale {
            Scale::Controller => s_value(power, self.job.max_power),
            Scale::Fixed(max) => s_value(power, max),
            Scale::Fraction => u32::from(power.0),
        }
    }

    fn step(&mut self, m: &LaserMove) {
        let Some(block) = self.job.blocks.get(m.block) else {
            if m.kind == MoveKind::Travel {
                self.travel(m.to);
            }
            return;
        };
        if self.block != Some(m.block) {
            self.block = Some(m.block);
            self.flow_lines(block.flow);
            self.switch_lines(&block.switches);
        }
        // M9 before the first move of a block without air while the air is on.
        self.air_wanted = block.air;
        if !block.air {
            self.air_off();
        }
        match m.kind {
            MoveKind::Travel => self.travel(m.to),
            MoveKind::Burn { feed, power } | MoveKind::Mark { feed, power } => {
                let s = self.s_of(power);
                self.burn(m.to, feed.0, s);
            }
            MoveKind::Sweep { sweep, feed } => {
                if let Some(runs) = self.job.sweeps.get(sweep) {
                    self.sweep(runs, feed.0);
                }
            }
            MoveKind::RunOut { feed } => {
                self.motion("G1", m.to, Some(feed.0), Some(0));
            }
            MoveKind::Z { z, feed } => {
                let z = z.0;
                let shown = if self.relative { z - self.z } else { z };
                self.z = z;
                let f = self.feed_word(feed.0, true);
                let sw = self.s_word(0);
                self.line(&format!("G1 Z{}{f}{sw}", coordinate(shown)));
            }
        }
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
        assert_eq!(s_value(PerMille(1000), 1000), 1000);
        assert_eq!(s_value(PerMille(355), 1000), 355);
        assert_eq!(
            s_value(PerMille(355), 255),
            91,
            "35.5 % of 255 = 90.5, rounds up"
        );
        assert_eq!(s_value(PerMille(10), 1), 0);
    }
}
