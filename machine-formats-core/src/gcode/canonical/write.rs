//! The canonical text of a program (ADR bw87 decisions 3, 5): the E1 line, the header
//! comments, the preamble `G21 G90 G17 G94`, then one block per instruction. Numbers are
//! millimetres on the micrometre grid; `F` and `S` are written only when they change (the stretch
//! blocks of a raster line always carry `S`); every motion block carries its motion word.

use std::fmt::Write as _;

use super::program::{
    Axes, Coolant, DrillHole, Head, Instruction, JobMode, Program, RasterRun, head_after,
};
use super::units::{Feed, PerMille, push_grid, spell, whole_word, word};
use super::{
    ADDON_MARKER, CANONICAL_MARKER, CHANGE_SAFE_Z_MARKER, HOME_MARKER, RASTER_MARKER,
    STOCK_CENTRE_MARKER,
};

/// A written program: its text and the line each instruction starts on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// The text, LF line ends.
    pub text: String,
    /// For each instruction of the body, the 1-based line it starts on (a raster line: its
    /// marker's line). This is the block's name on the wire (ADR bw87 decision 3).
    pub lines: Vec<u32>,
    /// The line of each header comment.
    pub header_lines: Vec<u32>,
}

/// `text` as a comment line: `(` and `)` and anything but printable ASCII become `_`, and it is
/// cut to fit a 255 byte line.
#[must_use]
pub fn clean_comment(text: &str) -> String {
    text.chars()
        .map(|c| {
            if (' '..='~').contains(&c) && c != '(' && c != ')' {
                c
            } else {
                '_'
            }
        })
        .take(250)
        .collect()
}

struct Writer {
    out: String,
    lines: u32,
    relative: bool,
    laser: bool,
    head: Head,
    feed: Option<Feed>,
    power: PerMille,
    /// The line the block being written stands on (after an extension line that precedes it).
    block_line: u32,
}

impl Writer {
    fn end_line(&mut self) {
        self.out.push('\n');
        self.lines += 1;
    }

    fn comment(&mut self, text: &str) {
        self.out.push('(');
        self.out.push_str(&clean_comment(text));
        self.out.push(')');
        self.end_line();
    }

    /// ` X.. Y.. Z..` of `to`: the values as written, or the differences under `G91`.
    fn axes(&mut self, to: Axes) {
        for (k, (letter, v)) in ['X', 'Y', 'Z'].into_iter().zip(to.array()).enumerate() {
            if let Some(v) = v {
                word(
                    &mut self.out,
                    letter,
                    if self.relative {
                        v.0 - self.head[k]
                    } else {
                        v.0
                    },
                );
            }
        }
    }

    fn feed_word(&mut self, feed: Option<Feed>) {
        if let Some(f) = feed
            && self.feed != Some(f)
        {
            word(&mut self.out, 'F', f.0);
            self.feed = Some(f);
        }
    }

    fn power_word(&mut self, power: PerMille, always: bool) {
        if always || power != self.power {
            whole_word(&mut self.out, 'S', i64::from(power.0));
            self.power = power;
        }
    }

    fn instruction(&mut self, instruction: &Instruction, previous: Option<&Instruction>) {
        let mut start = self.out.len();
        match instruction {
            Instruction::Comment(text) => {
                self.comment(text);
                return;
            }
            Instruction::Traverse(to) => {
                self.out.push_str("G0");
                self.axes(*to);
            }
            Instruction::Feed { to, feed, power } => {
                self.out.push_str("G1");
                self.axes(*to);
                self.feed_word(*feed);
                if let (true, Some(p)) = (self.laser, power) {
                    self.power_word(*p, false);
                }
            }
            Instruction::Arc {
                to,
                centre,
                clockwise,
                feed,
            } => {
                self.out.push_str(if *clockwise { "G2" } else { "G3" });
                self.axes(*to);
                word(&mut self.out, 'I', centre[0].0 - self.head[0]);
                word(&mut self.out, 'J', centre[1].0 - self.head[1]);
                self.feed_word(*feed);
            }
            Instruction::RasterLine { feed, runs } => {
                self.raster(*feed, runs);
                return;
            }
            Instruction::Dwell(d) => {
                self.out.push_str("G4 P");
                push_grid(&mut self.out, d.0);
            }
            Instruction::Drill(hole) => self.drill(hole, previous),
            Instruction::ToolChange { tool, safe_z } => {
                if let Some(z) = safe_z {
                    // E6 stands on its own line; the change keeps its `T<n> M6` line as the block
                    self.out.push_str(CHANGE_SAFE_Z_MARKER);
                    self.out.push(' ');
                    push_grid(&mut self.out, z.0);
                    self.out.push(')');
                    self.end_line();
                    self.block_line = self.lines + 1;
                    start = self.out.len();
                }
                whole_word(&mut self.out, 'T', i64::from(tool.0));
                self.out.push_str(" M6");
            }
            Instruction::SpindleOn { reverse, speed } => {
                self.out.push_str(if *reverse { "M4" } else { "M3" });
                whole_word(&mut self.out, 'S', i64::from(speed.0));
            }
            Instruction::LaserArm { dynamic } => {
                self.out.push_str(if *dynamic { "M4 S0" } else { "M3 S0" });
                self.power = PerMille(0);
            }
            Instruction::SpindleOff => self.out.push_str("M5"),
            Instruction::Coolant(c) => self.out.push_str(match c {
                Coolant::Mist => "M7",
                Coolant::Flood => "M8",
                Coolant::Off => "M9",
            }),
            Instruction::Output {
                word: w,
                index,
                level,
            } => {
                self.out.push('M');
                self.out.push_str(&w.code().to_string());
                whole_word(
                    &mut self.out,
                    if w.analog() { 'E' } else { 'P' },
                    i64::from(*index),
                );
                if let (true, Some(level)) = (w.analog(), level) {
                    word(&mut self.out, 'Q', level.0);
                }
            }
            Instruction::Addon { id, value } => {
                let _ = write!(self.out, "{ADDON_MARKER} {id} {value})");
            }
            Instruction::Pause => self.out.push_str("M0"),
            Instruction::End => self.out.push_str("M2"),
        }
        // a block that opens with a word (`T2 M6`, the bare `X Y` of a hole) has no space before it
        if self.out.as_bytes().get(start) == Some(&b' ') {
            self.out.remove(start);
        }
        self.end_line();
        self.head = head_after(self.head, instruction);
    }

    fn drill(&mut self, hole: &DrillHole, previous: Option<&Instruction>) {
        let again = matches!(previous, Some(Instruction::Drill(p)) if p.same_cycle(hole));
        if !again {
            self.out.push_str(if hole.peck.is_some() {
                "G98 G83"
            } else {
                "G98 G81"
            });
        }
        word(&mut self.out, 'X', hole.at[0].0);
        word(&mut self.out, 'Y', hole.at[1].0);
        if !again {
            word(&mut self.out, 'Z', hole.bottom.0);
            word(&mut self.out, 'R', hole.retract.0);
            if let Some(q) = hole.peck {
                word(&mut self.out, 'Q', q.0);
            }
            self.feed_word(hole.feed);
        }
    }

    fn raster(&mut self, feed: Option<Feed>, runs: &[RasterRun]) {
        let _ = write!(self.out, "{RASTER_MARKER} {})", runs.len());
        self.end_line();
        for (k, run) in runs.iter().enumerate() {
            self.out.push_str("G1");
            self.axes(Axes::xy(run.to[0], run.to[1]));
            if k == 0 {
                self.feed_word(feed);
            }
            self.power_word(run.power, true);
            self.end_line();
            self.head[0] = run.to[0].0;
            self.head[1] = run.to[1].0;
        }
    }
}

/// The text of `program`.
#[must_use]
pub fn write(program: &Program) -> Written {
    let mut w = Writer {
        out: String::with_capacity(64 * program.body.len() + 256),
        lines: 0,
        relative: program.relative,
        laser: program.mode == JobMode::Laser,
        head: [0; 3],
        feed: None,
        power: PerMille(0),
        block_line: 0,
    };
    let _ = write!(
        w.out,
        "{CANONICAL_MARKER} {} {})",
        program.version(),
        program.mode.word()
    );
    w.end_line();
    let mut header_lines = Vec::with_capacity(program.header.len());
    for text in &program.header {
        header_lines.push(w.lines + 1);
        w.comment(text);
    }
    // E7 and E8 end the header: they stand after its comments, before the preamble
    if let Some([x, y]) = program.stock_centre {
        let _ = write!(
            w.out,
            "{STOCK_CENTRE_MARKER} {} {})",
            spell(x.0),
            spell(y.0)
        );
        w.end_line();
    }
    if program.home_first {
        w.out.push_str(HOME_MARKER);
        w.end_line();
    }
    w.out.push_str(if program.relative {
        "G21 G91 G17 G94"
    } else {
        "G21 G90 G17 G94"
    });
    w.end_line();
    if program.work_offset {
        w.out.push_str("G54");
        w.end_line();
    }
    let mut lines = Vec::with_capacity(program.body.len());
    let mut previous = None;
    for instruction in &program.body {
        w.block_line = w.lines + 1;
        w.instruction(instruction, previous);
        lines.push(w.block_line);
        previous = Some(instruction);
    }
    Written {
        text: w.out,
        lines,
        header_lines,
    }
}
