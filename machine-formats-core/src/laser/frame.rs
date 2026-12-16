//! The GRBL bytes of a frame (`specs/0118` criteria 24, 25; adrs F1): the laser is switched off,
//! then `G1 ... S0` moves trace the outline and return to its first point. Never `G0` (it
//! ignores the feed), never `$H`, never an `S` above 0.

use std::fmt::Write as _;

use super::grbl::coordinate;
use crate::program::{Axes, Instruction, JobMode, Mm, Positioning, Program};

/// Why a frame is not written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameError {
    /// The program is not a laser job.
    WrongMode,
    /// The instruction at this index is no laser-off feed move.
    NotAFrameMove(usize),
}

/// The GRBL G-code of a frame program, ASCII with LF line ends: laser-off feed moves only.
///
/// # Errors
/// [`FrameError`] for a spindle program or another instruction.
pub fn write_frame(program: &Program) -> Result<Vec<u8>, FrameError> {
    if program.mode != JobMode::Laser {
        return Err(FrameError::WrongMode);
    }
    let (relative, home) = match program.positioning {
        Positioning::Absolute => (false, (0, 0)),
        Positioning::RelativeFrom { x, y } => (true, (um(x), um(y))),
    };
    let mut text = String::with_capacity(64 * program.body.len() + 256);
    // The old rule cleans and cuts the value after the label, not the whole line.
    for line in &program.header {
        match line.split_once(": ") {
            Some((label, value)) => {
                let _ = writeln!(text, "; {label}: {}", ascii(value));
            }
            None => {
                let _ = writeln!(text, "; {}", ascii(line));
            }
        }
    }
    for line in [
        "G21",
        if relative { "G91" } else { "G90" },
        "G17",
        "M5",
        "M9",
    ] {
        text.push_str(line);
        text.push('\n');
    }
    let mut at = home;
    for (index, instruction) in program.body.iter().enumerate() {
        let Instruction::Feed {
            to:
                Axes {
                    x: Some(x),
                    y: Some(y),
                    ..
                },
            feed: Some(feed),
            power: None,
        } = instruction
        else {
            return Err(FrameError::NotAFrameMove(index));
        };
        let to = (um(*x), um(*y));
        let shown = if relative {
            (to.0 - at.0, to.1 - at.1)
        } else {
            to
        };
        at = to;
        // invariant: a whole feed well below 2^32
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let f = feed.0.round() as u32;
        let _ = writeln!(
            text,
            "G1 X{} Y{} F{f} S0",
            coordinate(shown.0),
            coordinate(shown.1)
        );
    }
    Ok(text.into_bytes())
}

fn um(v: Mm) -> i64 {
    // invariant: machine coordinates in µm are far below 2^53
    #[allow(clippy::cast_possible_truncation)]
    let n = (v.0 * 1000.0).round() as i64;
    n
}

/// `text` as a comment: printable ASCII only, at most 60 characters.
fn ascii(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_ascii_graphic() || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .take(60)
        .collect()
}
