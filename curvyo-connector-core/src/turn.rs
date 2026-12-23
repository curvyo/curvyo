//! Writes the X and Y words of a job's lines in the frame of a workpiece that moved and turned
//! (`specs/x0k2-continue-job` adrs X11, X12, X13).

use crate::count::count;
use crate::gcode_words::number;

mod line;
mod map;
mod reach;
mod shift;
mod text;

pub(crate) use map::TextMap;
pub use map::{MATCH, MIN_SPREAD, PointsError, Rigid, Turn};
pub(crate) use reach::{Reach, reach};
pub(crate) use text::{Start, move_text};

/// GRBL's millimetres per inch.
const INCH: f64 = 25.4;

/// A shift below this on both axes sends the text as it is (mm): the one tolerance of the
/// reference confirm, the same as the head's.
pub const SAME: f64 = 0.01;

/// Whether a text shift moves anything: more than [`SAME`] on one of the axes.
#[must_use]
pub fn moves(shift: [f64; 2]) -> bool {
    shift.iter().any(|v| v.abs() > SAME)
}

/// A line that cannot be moved, and the word that says why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CannotMove {
    /// The job line.
    pub line: u32,
    /// The word.
    pub word: String,
    /// The map turns (the words say "turn"), else it only shifts.
    pub turned: bool,
}

impl CannotMove {
    /// "Cannot turn line 1,234: G18", or "Cannot shift line 1,234: G92" for a plain shift.
    #[must_use]
    pub fn text(&self) -> String {
        let verb = if self.turned { "turn" } else { "shift" };
        format!("Cannot {verb} line {}: {}", count(self.line), self.word)
    }
}

/// The G word of a line that cannot be moved or turned, when it holds one: `G55` to `G59` write
/// another work offset than the one the map was measured in, `G90.1` sets absolute arc centres,
/// `G92` moves the coordinate system whatever its words, and `G10`, `G28` and `G30` with X or Y
/// cannot be moved in either distance mode (adrs X12). Nothing else is refused: `G10 L20 P0 Z`,
/// `G43` and canned cycles stay.
fn refused_word(codes: &[u16], axes: bool) -> Option<String> {
    let c = *codes.iter().find(|c| {
        matches!(c, 550..=590 | 901 | 920..=923) || (axes && matches!(c, 100 | 280 | 300))
    })?;
    Some(if c == 901 {
        "G90.1".to_owned()
    } else {
        format!("G{}", c / 10)
    })
}

/// A `$` line: copied, except a jog with X or Y, whose words the map would have to move too.
fn jog_refused(stripped: &str, line: &str) -> Result<String, String> {
    if stripped.starts_with("$J=") && stripped.contains(['X', 'Y']) {
        Err("$J".to_owned())
    } else {
        Ok(line.to_owned())
    }
}

/// The G number times ten of a word value, when it is a plain one.
fn code(value: &str) -> Option<u16> {
    let tenths = number(value)? * 10.0;
    let whole = tenths.round();
    ((tenths - whole).abs() < 1e-9 && (0.0..=9_999.0).contains(&whole))
        .then(|| format!("{whole:.0}").parse().ok())
        .flatten()
}

/// A coordinate in the line's units, three decimals in millimetres and four in inches, never
/// `-0.000`.
fn written(value: f64, inches: bool) -> String {
    let text = if inches {
        format!("{value:.4}")
    } else {
        format!("{value:.3}")
    };
    if text
        .trim_start_matches('-')
        .bytes()
        .all(|b| b == b'0' || b == b'.')
    {
        text.trim_start_matches('-').to_owned()
    } else {
        text
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod turned_tests;
