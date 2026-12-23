//! Writes the lines of a job from an entry on in the frame of a moved and turned workpiece: same
//! count, same order, every line before the entry untouched (`specs/x0k2-continue-job` adrs X12).

pub(crate) use super::line::Start;
use super::line::turn_line;
use super::shift::shift_text;
use super::{CannotMove, TextMap};

/// `text` with the lines from `from_line` on written through `map`. A plain shift takes the path of
/// slice 2, byte for byte; a turn also fills in an axis a line leaves out and turns incremental
/// moves and arc centres as vectors. `start` is the state before `from_line`.
///
/// # Errors
/// The first line that cannot be moved: `G92`, `G10`, `G28` or `G30` with X or Y, an arc in `G18`
/// or `G19` under a turn, an axis a turned line needs and the text never gave, or an X or Y that
/// is not a plain number.
pub(crate) fn move_text(
    text: &str,
    from_line: u32,
    start: Start,
    map: &TextMap,
) -> Result<String, CannotMove> {
    let turned = !map.turn().is_identity();
    if !turned {
        return shift_text(text, from_line, start, map.shift());
    }
    let skip = usize::try_from(from_line.saturating_sub(1)).unwrap_or(usize::MAX);
    let mut walk = start;
    let mut out = String::with_capacity(text.len() + text.len() / 8);
    for (i, line) in text.lines().enumerate() {
        if i < skip {
            out.push_str(line);
        } else {
            let moved = turn_line(line, &mut walk, map).map_err(|word| CannotMove {
                turned,
                line: u32::try_from(i + 1).unwrap_or(u32::MAX),
                word,
            })?;
            out.push_str(&moved);
        }
        out.push('\n');
    }
    if !text.ends_with('\n') && !text.is_empty() {
        out.pop();
    }
    Ok(out)
}
