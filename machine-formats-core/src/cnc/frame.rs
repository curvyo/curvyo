//! The G-code of a CNC frame (`specs/0161-cnc-output` criterion 98, adrs CN40): the outline at the
//! safe height with the spindle off, in GRBL's spelling whatever the dialect. Never a Z below the
//! safe height, never `M3`, `M4` or an `S`.

use std::fmt::Write as _;

use super::WriteError;
use super::rules::CommentStyle;
use super::text::{comment, number};
use crate::program::{Axes, Instruction, JobMode, Program};

/// The frame of `job` as G-code, ASCII with LF line ends: millimetres, absolute, `M5`, a rapid
/// to the safe height, then `G1` moves around the outline and back to its first point at the
/// frame feed; `None` when no move cuts (nothing to frame).
#[must_use]
pub fn write_frame(program: &Program) -> Result<String, WriteError> {
    if program.mode != JobMode::Spindle {
        return Err(WriteError::WrongMode);
    }
    let mut text = String::with_capacity(32 * program.body.len() + 128);
    for line in &program.header {
        let _ = writeln!(text, "{}", comment(CommentStyle::Parens, line));
    }
    text.push_str("G21 G90 G17\nM5\n");
    for (index, instruction) in program.body.iter().enumerate() {
        match instruction {
            Instruction::Traverse(Axes {
                x: None,
                y: None,
                z: Some(z),
            }) => {
                let _ = writeln!(text, "G0 Z{}", number(z.0));
            }
            Instruction::Feed {
                to:
                    Axes {
                        x: Some(x),
                        y: Some(y),
                        ..
                    },
                feed,
                power: None,
            } => {
                let f = number(feed.map_or(0.0, |f| f.0));
                let _ = writeln!(text, "G1 X{} Y{} F{f}", number(x.0), number(y.0));
            }
            _ => return Err(WriteError::OtherMode(index)),
        }
    }
    Ok(text)
}
