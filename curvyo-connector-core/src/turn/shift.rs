//! Writes a job's X and Y words moved by a plain shift, byte for byte elsewhere (`specs/x0k2-continue-job`
//! adrs X11).

use super::line::Start;
use super::{CannotMove, INCH, code, written};
use crate::gcode_words::{number, strip, words};

/// `line` with every X and Y word moved by `by` (millimetres), unless it is a `G53` line, a `G91`
/// line or has no such word; the frame after it. A line with nothing to move comes back
/// unchanged, byte for byte.
pub(super) fn shift_line(line: &str, frame: &mut Start, by: [f64; 2]) -> Result<String, String> {
    let stripped = strip(line);
    if stripped.is_empty() || stripped.starts_with('$') {
        return super::jog_refused(&stripped, line);
    }
    let Some(parsed) = words(&stripped) else {
        // A word that starts with something else than a letter (an expression, a parameter).
        let moves = stripped.contains(['X', 'Y']);
        return if moves {
            Err(stripped.chars().take(12).collect())
        } else {
            Ok(line.to_owned())
        };
    };
    let codes: Vec<u16> = parsed
        .iter()
        .filter(|(letter, _)| *letter == 'G')
        .filter_map(|(_, value)| code(value))
        .collect();
    frame.apply(&codes);
    let axes = parsed
        .iter()
        .filter(|(l, _)| matches!(l, 'X' | 'Y'))
        .count();
    if let Some(word) = super::refused_word(&codes, axes > 0) {
        return Err(word);
    }
    if axes == 0 || codes.contains(&530) || frame.incremental {
        return Ok(line.to_owned());
    }
    rewrite_axes(line, axes, frame.inches, by)
}

/// `line` with its `axes` X and Y words written `by` further, the rest byte for byte.
fn rewrite_axes(line: &str, axes: usize, inches: bool, by: [f64; 2]) -> Result<String, String> {
    let scale = if inches { INCH } else { 1.0 };
    let mut out = String::with_capacity(line.len() + 8);
    let mut replaced = 0;
    let chars: Vec<char> = line.chars().collect();
    let (mut i, mut comment) = (0, false);
    while i < chars.len() {
        let c = chars[i];
        if comment {
            out.push(c);
            comment = c != ')';
            i += 1;
        } else if c == '(' {
            comment = true;
            out.push(c);
            i += 1;
        } else if c == ';' {
            out.extend(&chars[i..]);
            break;
        } else if matches!(c.to_ascii_uppercase(), 'X' | 'Y') {
            let which = usize::from(c.eq_ignore_ascii_case(&'Y'));
            let end = (i + 1..chars.len())
                .find(|&k| !matches!(chars[k], ' ' | '\t' | '+' | '-' | '.' | '0'..='9'))
                .unwrap_or(chars.len());
            let span: String = chars[i + 1..end].iter().collect();
            let digits: String = span.chars().filter(|c| !c.is_whitespace()).collect();
            let value = number(&digits).ok_or_else(|| {
                chars[i..]
                    .iter()
                    .take_while(|c| !c.is_whitespace())
                    .take(12)
                    .collect::<String>()
            })?;
            out.push(c);
            out.push_str(&written(value + by[which] / scale, inches));
            // The spaces that followed the number stay where they were.
            out.extend(
                span.chars()
                    .rev()
                    .take_while(|c| c.is_whitespace())
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev(),
            );
            replaced += 1;
            i = end;
        } else {
            out.push(c);
            i += 1;
        }
    }
    if replaced == axes {
        Ok(out)
    } else {
        Err("X Y".to_owned())
    }
}

/// `text` with the lines from `from_line` on moved by `by` (millimetres, the text's frame): same
/// count, same order, every line before `from_line` untouched. `start` is the frame before
/// `from_line`. Z, `I`, `J`, `K`, `R`, `G53` lines, `G91` passages and every other word are
/// copied as they are.
///
/// # Errors
/// The first line that cannot be moved: a `G10`, `G28`, `G30` or `G92` with X or Y, or an X or Y
/// that is not a plain number.
pub(super) fn shift_text(
    text: &str,
    from_line: u32,
    start: Start,
    by: [f64; 2],
) -> Result<String, CannotMove> {
    let skip = usize::try_from(from_line.saturating_sub(1)).unwrap_or(usize::MAX);
    let mut frame = start;
    let mut out = String::with_capacity(text.len() + text.len() / 16);
    for (i, line) in text.lines().enumerate() {
        if i < skip {
            out.push_str(line);
        } else {
            let moved = shift_line(line, &mut frame, by).map_err(|word| CannotMove {
                turned: false,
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
