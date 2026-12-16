//! The spindle-mode G-code writer: a canonical program in one of the 12 CNC dialects, with the
//! line map from motion to output line. The move loop of `curvyo-cnc-core/src/gcode/mod.rs`,
//! moved.

mod canned;
mod change_steps;
mod chords;
mod dialects;
mod m6_change;
mod manual_change;
mod rules;
mod text;
mod writer;

pub use dialects::{Dialect, OutputFormat};
use rules::{ArcWords, ChangeStyle, DrillStyle, DwellUnit, Rules};
pub use text::{MAX_LINE, number, written};
use writer::Writer;

use crate::program::{Axes, ChangeNumbers, Instruction, JobTool, MachineConfig, Program};

/// The flattening tolerance of the Generic dialect's chords, mm: the CNC generator's own
/// (`profile_toolpath::FLATTEN_TOLERANCE_MM`). SPIKE FINDING: a generator constant at the writer.
pub const FLATTEN_TOLERANCE_MM: f64 = 0.004;

/// Why a program is not written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteError {
    /// The config names no CNC dialect.
    UnknownDialect(String),
}

/// What the writer returns: the text and, per motion of the program (a `Traverse`, `Feed`,
/// `Arc`, `Retract`, or each move of a drill's expansion), the number of lines written up to
/// and including it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// The text.
    pub text: String,
    /// The line map.
    pub motion_lines: Vec<usize>,
}

/// The program in the config's dialect.
///
/// # Errors
/// [`WriteError::UnknownDialect`] for a key no CNC table has.
pub fn write(
    program: &Program,
    tools: &[JobTool],
    config: &MachineConfig,
) -> Result<Written, WriteError> {
    let format = OutputFormat::parse(&config.dialect)
        .ok_or_else(|| WriteError::UnknownDialect(config.dialect.clone()))?;
    let rules = rules::rules(format);
    let mut w = Writer {
        out: String::new(),
        at: [Some(0); 3],
        feed: None,
        rules,
    };
    for line in &program.header {
        w.out.push_str(&text::comment(rules.comment, line));
        w.out.push('\n');
    }
    if let Some(note) = rules.note {
        w.out.push_str(&text::comment(rules.comment, note));
        w.out.push('\n');
    }
    for line in rules.preamble {
        w.line(line);
    }
    let mut lines = Vec::new();
    let mut counter = LineCounter::default();
    let mut loaded = false;
    for instruction in &program.body {
        write_one(
            &mut w,
            instruction,
            tools,
            &config.change,
            &mut loaded,
            &mut lines,
            &mut counter,
        );
    }
    Ok(Written {
        text: w.out,
        motion_lines: lines,
    })
}

/// Counts the lines written so far without counting the text twice.
#[derive(Default)]
struct LineCounter {
    counted: usize,
    lines: usize,
}

impl LineCounter {
    fn now(&mut self, out: &str) -> usize {
        self.lines += out[self.counted..].matches('\n').count();
        self.counted = out.len();
        self.lines
    }
}

fn write_one(
    w: &mut Writer,
    instruction: &Instruction,
    tools: &[JobTool],
    change: &ChangeNumbers,
    loaded: &mut bool,
    lines: &mut Vec<usize>,
    counter: &mut LineCounter,
) {
    match instruction {
        Instruction::Comment(text) => {
            let line = text::comment(w.rules.comment, text);
            w.line(&line);
        }
        Instruction::Verbatim(text) => w.line(text),
        Instruction::Traverse(to) => {
            w.motion(true, axes(to), None);
            lines.push(counter.now(&w.out));
        }
        Instruction::Retract(z) => {
            w.line(&format!("G0 Z{}", number(z.0)));
            lines.push(counter.now(&w.out));
        }
        Instruction::Feed { to, feed, .. } => {
            w.motion(false, axes(to), feed.map(|f| f.0));
            lines.push(counter.now(&w.out));
        }
        Instruction::Arc {
            to,
            cx,
            cy,
            clockwise,
            feed,
        } => {
            let feed = feed.map(|f| f.0);
            let [x, y, z] = axes(to).map(|v| v.unwrap_or(0.0));
            let climbs = w.at[2] != Some(text::micrometres(z));
            match w.rules.arcs {
                ArcWords::Helical => w.arc([x, y, z], [cx.0, cy.0], *clockwise, feed),
                ArcWords::FlatArcs if !climbs => w.arc([x, y, z], [cx.0, cy.0], *clockwise, feed),
                ArcWords::FlatArcs | ArcWords::Chords => {
                    w.chords([x, y, z], [cx.0, cy.0], *clockwise, feed);
                }
            }
            lines.push(counter.now(&w.out));
        }
        Instruction::Dwell(seconds) => w.dwell(*seconds),
        Instruction::Drill(cycle) => {
            if w.rules.drill == DrillStyle::Canned {
                canned::write(w, cycle);
                let n = counter.now(&w.out);
                lines.extend(std::iter::repeat_n(n, cycle.expanded.len()));
            } else {
                for m in &cycle.expanded {
                    write_one(w, m, tools, change, loaded, lines, counter);
                }
            }
        }
        Instruction::ToolChange { tool, clear } => {
            let first = !*loaded;
            *loaded = true;
            let entry = tools.iter().find(|t| t.number == *tool);
            match w.rules.change {
                ChangeStyle::M6(offset) if first => m6_change::load(w, *tool, offset),
                ChangeStyle::ManualPause { .. } if first => {}
                ChangeStyle::ManualPause { .. } => {
                    if let Some(entry) = entry {
                        manual_change::write(w, change, entry, clear.0);
                    }
                }
                ChangeStyle::M6(offset) => {
                    if let Some(entry) = entry {
                        m6_change::write(w, change, entry, clear.0, offset);
                    }
                }
            }
        }
        Instruction::SpindleOn(rpm) => w.line(&format!("M3 S{rpm}")),
        Instruction::SpindleOff => w.line("M5"),
        Instruction::End => {
            for line in w.rules.end {
                w.line(line);
            }
        }
        // Laser instructions: a spindle job has none (the mode is the program's).
        Instruction::LaserArm { .. }
        | Instruction::AirAssist(_)
        | Instruction::Output { .. }
        | Instruction::OutputsOff
        | Instruction::RasterLine { .. }
        | Instruction::Pause(_) => {}
    }
}

fn axes(a: &Axes) -> [Option<f64>; 3] {
    [a.x.map(|v| v.0), a.y.map(|v| v.0), a.z.map(|v| v.0)]
}
