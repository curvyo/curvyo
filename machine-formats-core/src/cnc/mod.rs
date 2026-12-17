//! The spindle-mode G-code writer: a canonical program in one of the 12 CNC dialects, with the
//! line map from motion to output line and the holds of a described change. The move loop of
//! `curvyo-cnc-core/src/gcode/mod.rs`, moved.

mod canned;
pub mod change;
mod change_steps;
mod chords;
mod dialects;
mod frame;
mod m6_change;
mod manual_change;
mod rules;
mod text;
mod writer;

pub use change::WrittenHold;
pub use dialects::{Dialect, OutputFormat};
pub use frame::write_frame;
pub use rules::LengthOffset;
use rules::{ArcWords, DrillStyle, DwellUnit, Rules};
pub use text::{MAX_LINE, number, written};
use writer::Writer;

use crate::program::{
    Axes, ChangeStrategy, Instruction, JobMode, JobTool, MachineConfig, Program, fill,
};
use change::{Occasion, Scenario};
use change_steps::ChangeNumbers;

/// The flattening tolerance of the Generic dialect's chords, mm: the CNC generator's own
/// (`profile_toolpath::FLATTEN_TOLERANCE_MM`). SPIKE FINDING: a generator constant at the writer.
pub const FLATTEN_TOLERANCE_MM: f64 = 0.004;

/// The prefix of the CNC writer's dialect keys: `mill-grbl` names this writer in GRBL's spelling,
/// `laser-grbl` the laser writer (spec bkdk: one key, one writer).
pub const KEY_PREFIX: &str = "mill-";

/// Why a program is not written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteError {
    /// The config names no CNC dialect.
    UnknownDialect(String),
    /// The program is not a spindle job.
    WrongMode,
    /// The instruction at this index of the body belongs to the other job mode.
    OtherMode(usize),
    /// The config has no tool-change strategy.
    NoStrategy,
}

/// What the writer returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// The text.
    pub text: String,
    /// Per motion of the program (a `Traverse`, `Feed`, `Arc`, `Retract`, or each move of a
    /// drill's expansion), the number of lines written up to and including it.
    pub motion_lines: Vec<usize>,
    /// The `M0` holds of a described or changer strategy, for the guide.
    pub holds: Vec<WrittenHold>,
    /// Per instruction (source block), its first and last output line, from 1 (first greater
    /// than last: it wrote nothing). The holes of one canned cycle share the cycle's lines.
    pub blocks: Vec<(usize, usize)>,
}

/// The program in the config's dialect and change strategy.
///
/// # Errors
/// [`WriteError`] for an unknown key, a laser program or instruction, or no strategy.
pub fn write(
    program: &Program,
    tools: &[JobTool],
    config: &MachineConfig,
) -> Result<Written, WriteError> {
    let format = config
        .dialect
        .strip_prefix(KEY_PREFIX)
        .and_then(OutputFormat::parse)
        .ok_or_else(|| WriteError::UnknownDialect(config.dialect.clone()))?;
    if program.mode != JobMode::Spindle {
        return Err(WriteError::WrongMode);
    }
    if let Some(index) = program.body.iter().position(is_laser) {
        return Err(WriteError::OtherMode(index));
    }
    let strategy = config.change.as_ref().ok_or(WriteError::NoStrategy)?;
    let rules = rules::rules(format);
    let mut w = Writer {
        out: String::new(),
        at: [Some(0); 3],
        feed: None,
        rules,
    };
    let mut state = State::new(strategy, config);
    for line in &program.header {
        w.out.push_str(&text::comment(rules.comment, line));
        w.out.push('\n');
    }
    if let Some(note) = rules.note {
        w.out.push_str(&text::comment(rules.comment, note));
        w.out.push('\n');
    }
    if state.planned(program) {
        w.out
            .push_str(&text::comment(rules.comment, change::HOMED_NOTE));
        w.out.push('\n');
    }
    for line in rules.preamble {
        w.line(line);
    }
    // `{tool}` and `{rpm}` are the program's first tool and first spindle speed.
    for i in &program.body {
        match i {
            Instruction::ToolChange { tool } if state.values[0].1.is_empty() => {
                state.values[0].1 = tool.to_string();
            }
            Instruction::SpindleOn(rpm) if state.values[1].1.is_empty() => {
                state.values[1].1 = rpm.to_string();
            }
            _ => {}
        }
    }
    for line in &config.program_header {
        w.line(&fill(line, &state.values));
    }
    let body = &program.body;
    let mut index = 0;
    let mut blocks = Vec::with_capacity(body.len());
    let mut lines = LineCount::default();
    while index < body.len() {
        let start = lines.now(&w.out) + 1;
        if let (Instruction::Drill(first), DrillStyle::Canned) = (&body[index], rules.drill) {
            // One canned cycle per run of holes of the same depth, peck, plane and feed.
            let mut holes = vec![*first];
            while let Some(Instruction::Drill(next)) = body.get(index + holes.len()) {
                if !first.same_cycle(next) {
                    break;
                }
                holes.push(*next);
            }
            index += holes.len();
            state.canned(&mut w, &holes);
            // The cycle is one restart candidate: each hole's block is the whole cycle.
            let last = lines.now(&w.out);
            blocks.extend(std::iter::repeat_n((start, last), holes.len()));
            continue;
        }
        state.write_one(&mut w, program, index, &body[index], tools);
        blocks.push((start, lines.now(&w.out)));
        index += 1;
    }
    let holds = state.ctx.map(|c| c.holds).unwrap_or_default();
    Ok(Written {
        text: w.out,
        motion_lines: state.lines,
        holds,
        blocks,
    })
}

/// Counts the lines of a growing text without counting it twice.
#[derive(Default)]
pub(crate) struct LineCount {
    counted: usize,
    lines: usize,
}

impl LineCount {
    /// The lines of `out` so far.
    pub(crate) fn now(&mut self, out: &str) -> usize {
        self.lines += out[self.counted..].matches('\n').count();
        self.counted = out.len();
        self.lines
    }
}

fn is_laser(i: &Instruction) -> bool {
    matches!(
        i,
        Instruction::LaserArm { .. }
            | Instruction::AirAssist(_)
            | Instruction::RasterLine { .. }
            | Instruction::Feed { power: Some(_), .. }
    )
}

/// What the writer tracks across instructions besides the controller's modal state.
struct State<'a> {
    strategy: &'a ChangeStrategy,
    config: &'a MachineConfig,
    /// The placeholders of the maker's lines.
    values: [(&'static str, String); 2],
    /// Changes of the changer written so far.
    changes_done: usize,
    /// The last instruction was `M5`: a Z-only rapid after it is always written.
    spindle_stopped: bool,
    /// The described or changer strategy's context.
    ctx: Option<change::Ctx<'a>>,
    /// The tool in the spindle: `None` before the program's first change.
    loaded: Option<u32>,
    lines: Vec<usize>,
    counted: usize,
    line_count: usize,
    /// Motions not written (the reference run's return took their place): their line is the
    /// next written motion's.
    skipped: usize,
    skip_next: bool,
}

impl<'a> State<'a> {
    fn new(strategy: &'a ChangeStrategy, config: &'a MachineConfig) -> Self {
        let ctx = match strategy {
            ChangeStrategy::Described { setup, spin_up } => Some(change::Ctx {
                setup: setup.clone(),
                changer: None,
                raised: None,
                z_top: 0.0,
                stock: None,
                spin_up: *spin_up,
                holds: Vec::new(),
            }),
            ChangeStrategy::Changer {
                changer,
                z_top,
                spin_up,
                ..
            } => Some(change::Ctx {
                setup: changer.as_sensor_setup(),
                changer: Some(changer),
                raised: None,
                z_top: *z_top,
                stock: None,
                spin_up: *spin_up,
                holds: Vec::new(),
            }),
            ChangeStrategy::ManualPause { .. } | ChangeStrategy::NativeM6 { .. } => None,
        };
        Self {
            strategy,
            config,
            values: [("tool", String::new()), ("rpm", String::new())],
            changes_done: 0,
            spindle_stopped: false,
            ctx,
            loaded: None,
            lines: Vec::new(),
            counted: 0,
            line_count: 0,
            skipped: 0,
            skip_next: false,
        }
    }

    /// Whether the first tool is probed on the sensor before the first cut (scenario C).
    fn reference(&self) -> bool {
        self.ctx
            .as_ref()
            .is_some_and(|c| c.setup.scenario() == Scenario::Sensor)
    }

    /// Whether the header names the homed machine a change plan needs (S7-C23).
    fn planned(&self, program: &Program) -> bool {
        let changes = program
            .body
            .iter()
            .filter(|i| matches!(i, Instruction::ToolChange { .. }))
            .count();
        self.ctx.is_some() && (changes > 1 || self.reference())
    }

    fn motion_done(&mut self, out: &str) {
        self.line_count += out[self.counted..].matches('\n').count();
        self.counted = out.len();
        if self.skip_next {
            self.skip_next = false;
            self.skipped += 1;
            return;
        }
        for _ in 0..=self.skipped {
            self.lines.push(self.line_count);
        }
        self.skipped = 0;
    }

    #[allow(clippy::too_many_lines)] // one arm per instruction
    fn write_one(
        &mut self,
        w: &mut Writer,
        program: &Program,
        index: usize,
        instruction: &Instruction,
        tools: &[JobTool],
    ) {
        if self.skip_next && is_motion(instruction) {
            self.motion_done(&w.out);
            return;
        }
        let stopped = std::mem::take(&mut self.spindle_stopped);
        match instruction {
            Instruction::Comment(text) => {
                let line = text::comment(w.rules.comment, text);
                w.line(&line);
            }
            Instruction::Pause(text) => {
                let line = text::comment(w.rules.comment, text);
                w.line(&line);
                w.line(w.rules.pause);
            }
            Instruction::Traverse(Axes {
                x: None,
                y: None,
                z: Some(z),
            }) if stopped => {
                // The retract after the spindle stops is always written.
                w.line(&format!("G0 Z{}", number(z.0)));
                self.motion_done(&w.out);
            }
            Instruction::Traverse(to) => {
                w.motion(true, axes(to), None);
                self.motion_done(&w.out);
            }
            Instruction::Feed { to, feed, .. } => {
                w.motion(false, axes(to), feed.map(|f| f.0));
                self.motion_done(&w.out);
            }
            Instruction::Arc {
                to,
                cx,
                cy,
                clockwise,
                feed,
            } => {
                let feed = feed.map(|f| f.0);
                // An axis the target leaves out stays where the head is (a foreign text may leave
                // out Z; Curvyo's moves always name all three).
                #[allow(clippy::cast_precision_loss)] // exact: µm far below 2^53
                let held = |k: usize| w.at[k].map_or(0.0, |um| um as f64 / 1000.0);
                let t = axes(to);
                let [x, y, z] = [0, 1, 2].map(|k| t[k].unwrap_or_else(|| held(k)));
                let climbs = w.at[2] != Some(text::micrometres(z));
                match w.rules.arcs {
                    ArcWords::Helical => w.arc([x, y, z], [cx.0, cy.0], *clockwise, feed),
                    ArcWords::FlatArcs if !climbs => {
                        w.arc([x, y, z], [cx.0, cy.0], *clockwise, feed);
                    }
                    ArcWords::FlatArcs | ArcWords::Chords => {
                        w.chords([x, y, z], [cx.0, cy.0], *clockwise, feed);
                    }
                }
                self.motion_done(&w.out);
            }
            Instruction::Dwell(seconds) => w.dwell(*seconds),
            Instruction::Drill(hole) => {
                // A dialect without canned cycles (canned ones are grouped by `write`).
                for m in hole.expand(self.config.clear_z, self.config.peck_reentry) {
                    self.write_one(w, program, index, &m, tools);
                }
            }
            Instruction::ToolChange { tool } => {
                self.tool_change(w, program, index, *tool, tools);
            }
            Instruction::SpindleOn(rpm) => w.line(&format!("M3 S{rpm}")),
            Instruction::SpindleOff => {
                w.line("M5");
                self.spindle_stopped = true;
            }
            Instruction::End => {
                for line in &self.config.program_footer {
                    w.line(&fill(line, &self.values));
                }
                for line in w.rules.end {
                    w.line(line);
                }
            }
            // Refused before writing (`is_laser`); outputs have no spindle spelling yet.
            Instruction::LaserArm { .. }
            | Instruction::AirAssist(_)
            | Instruction::Output { .. }
            | Instruction::RasterLine { .. } => {}
        }
    }

    /// One canned cycle over `holes`; every motion of their expansion reads the line after it.
    fn canned(&mut self, w: &mut Writer, holes: &[crate::program::DrillHole]) {
        // A skipped first motion (the reference run's) is one of the cycle's.
        self.skip_next = false;
        self.spindle_stopped = false;
        canned::write(w, holes, self.config.clear_z);
        self.line_count += w.out[self.counted..].matches('\n').count();
        self.counted = w.out.len();
        let n: usize = holes
            .iter()
            .map(|h| {
                h.expand(self.config.clear_z, self.config.peck_reentry)
                    .len()
            })
            .sum::<usize>()
            + self.skipped;
        self.skipped = 0;
        self.lines.extend(std::iter::repeat_n(self.line_count, n));
    }

    #[allow(clippy::too_many_arguments)]
    fn tool_change(
        &mut self,
        w: &mut Writer,
        program: &Program,
        index: usize,
        tool: u32,
        tools: &[JobTool],
    ) {
        let clear = self.config.clear_z;
        let entry = tools.iter().find(|t| t.number == tool);
        let previous = self.loaded.replace(tool);
        let (c, r) = (self.config.clear_z, self.config.peck_reentry);
        let first = targets(&program.body[index + 1..], c, r).next();
        let Some(old) = previous else {
            // The program's first tool.
            match self.strategy {
                ChangeStrategy::NativeM6 { .. } => {
                    m6_change::load(w, tool, w.rules.length_offset);
                }
                ChangeStrategy::ManualPause { .. } => {}
                ChangeStrategy::Described { .. } | ChangeStrategy::Changer { .. } => {
                    if self.reference()
                        && let (Some(ctx), Some(entry)) = (self.ctx.as_mut(), entry)
                    {
                        // Scenario C: a stale offset is cleared, the first tool probed before the
                        // spindle starts; the head returns over the second motion, which takes
                        // the first's place.
                        w.line("G49");
                        let second = targets(&program.body[index + 1..], c, r).nth(1);
                        write_change_at(w, ctx, Occasion::Reference, entry, second, clear);
                        if second.is_some() {
                            self.skip_next = true;
                        }
                    }
                }
            }
            return;
        };
        let Some(entry) = entry else { return };
        match self.strategy {
            ChangeStrategy::ManualPause {
                change_height,
                spin_up,
                probe,
            } => {
                let numbers = ChangeNumbers {
                    change_height: *change_height,
                    spin_up: *spin_up,
                    probe: *probe,
                };
                manual_change::write(w, &numbers, entry, clear);
            }
            ChangeStrategy::NativeM6 { spin_up } => {
                m6_change::write(w, *spin_up, entry, clear, w.rules.length_offset);
            }
            ChangeStrategy::Described { .. } => {
                if let Some(ctx) = self.ctx.as_mut() {
                    write_change_at(w, ctx, Occasion::Change, entry, first, clear);
                }
            }
            ChangeStrategy::Changer { raised, .. } => {
                let raise = raised.get(self.changes_done).copied().flatten();
                self.changes_done += 1;
                if let (Some(ctx), Some(old)) =
                    (self.ctx.as_mut(), tools.iter().find(|t| t.number == old))
                {
                    ctx.raised = raise;
                    change::write_changer_change(w, ctx, old, entry, first, clear);
                }
            }
        }
    }
}

fn write_change_at(
    w: &mut Writer,
    ctx: &mut change::Ctx<'_>,
    occasion: Occasion,
    tool: &JobTool,
    first: Option<(f64, f64)>,
    clear: f64,
) {
    change::write_change(w, ctx, occasion, tool, first, clear);
}

fn is_motion(i: &Instruction) -> bool {
    matches!(
        i,
        Instruction::Traverse(_) | Instruction::Feed { .. } | Instruction::Arc { .. }
    )
}

/// The X and Y of the motions of `body` in order, a drill's expansion included.
fn targets(
    body: &[Instruction],
    clear: f64,
    reentry: f64,
) -> impl Iterator<Item = (f64, f64)> + '_ {
    body.iter()
        .flat_map(move |i| match i {
            Instruction::Drill(hole) => hole.expand(clear, reentry),
            other => vec![other.clone()],
        })
        .filter_map(|i| match i {
            Instruction::Traverse(to)
            | Instruction::Feed { to, .. }
            | Instruction::Arc { to, .. } => Some((to.x?.0, to.y?.0)),
            _ => None,
        })
}

fn axes(a: &Axes) -> [Option<f64>; 3] {
    [a.x.map(|v| v.0), a.y.map(|v| v.0), a.z.map(|v| v.0)]
}
