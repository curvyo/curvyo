//! Writes one line's X, Y, I and J words in a turned frame: a missing axis is filled in from the
//! tracked position, incremental moves and arc centres are turned as vectors (`specs/x0k2-continue-job`
//! adrs X12).

use super::{INCH, TextMap, code, written};
use crate::gcode_words::{number, strip, words};

/// What the text has told so far, in the text's own frame: the modes in force and the work X and
/// Y in millimetres, `None` while the text has not given one (or a machine-coordinate move took it).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Start {
    /// `G20`.
    pub(crate) inches: bool,
    /// `G91`.
    pub(crate) incremental: bool,
    /// The plane: 17, 18 or 19.
    pub(crate) plane: u8,
    /// The motion word: 0 to 3, or 80.
    pub(crate) motion: u8,
    /// X and Y in work millimetres.
    pub(crate) position: [Option<f64>; 2],
    /// What the turned `G91` vectors written so far have lost to rounding, in the line's units:
    /// exact sum minus written sum. The next vector takes it, so the passage does not drift.
    pub(crate) carry: [f64; 2],
}

impl Start {
    /// The state before an entry as the text tracker has it.
    pub(crate) fn of(modal: &crate::modal::Modal) -> Self {
        Self {
            inches: modal.inches,
            incremental: modal.incremental,
            plane: modal.plane,
            motion: modal.motion,
            position: [modal.position[0], modal.position[1]],
            carry: [0.0; 2],
        }
    }
}

impl Start {
    /// Takes the modal words of `codes` (the G numbers times ten of a line): units, distance mode,
    /// plane and motion. The one mode tracker of the turn, the shift and the reach.
    pub(crate) fn apply(&mut self, codes: &[u16]) {
        for &c in codes {
            match c {
                200 => self.inches = true,
                210 => self.inches = false,
                900 => self.incremental = false,
                910 => self.incremental = true,
                170 => self.plane = 17,
                180 => self.plane = 18,
                190 => self.plane = 19,
                0 | 10 | 20 | 30 => self.motion = u8::try_from(c / 10).unwrap_or(0),
                _ => {}
            }
        }
    }

    /// Forgets the axes a machine-coordinate line moved: `G53` with X or Y, or `G28`/`G30` without
    /// axes. True when the line was one of those (its words are not in the work frame).
    pub(crate) fn forget_machine_move(&mut self, codes: &[u16], axes: [bool; 2]) -> bool {
        if codes.contains(&530) {
            for (slot, moved) in self.position.iter_mut().zip(axes) {
                if moved {
                    *slot = None;
                }
            }
            return true;
        }
        if codes.iter().any(|c| matches!(c, 280 | 281 | 300 | 301)) && !(axes[0] || axes[1]) {
            self.position = [None, None];
            return true;
        }
        false
    }

    /// Forgets the axes a probe moved: it stops where it touches, which the text does not say.
    pub(crate) fn forget_probed(&mut self, codes: &[u16], axes: [bool; 2]) {
        if codes.iter().any(|c| (380..=395).contains(c)) {
            for (slot, moved) in self.position.iter_mut().zip(axes) {
                if moved {
                    *slot = None;
                }
            }
        }
    }
}

/// A word the line writes, or one a turn adds.
enum Piece {
    Text(String),
    Word {
        letter: char,
        value: f64,
        /// The spaces that followed the number.
        tail: String,
    },
}

/// The pieces of `line`: the X, Y, I and J words with their numbers, the rest as it is. The word
/// that is not a plain number, or a letter written twice, is the error.
fn pieces(line: &str) -> Result<Vec<Piece>, String> {
    let chars: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    let mut text = String::new();
    let (mut i, mut comment) = (0, false);
    while i < chars.len() {
        let c = chars[i];
        if comment {
            text.push(c);
            comment = c != ')';
            i += 1;
        } else if c == '(' {
            comment = true;
            text.push(c);
            i += 1;
        } else if c == ';' {
            text.extend(&chars[i..]);
            break;
        } else if matches!(c.to_ascii_uppercase(), 'X' | 'Y' | 'I' | 'J') {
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
            if !text.is_empty() {
                out.push(Piece::Text(std::mem::take(&mut text)));
            }
            let tail: String = span
                .chars()
                .rev()
                .take_while(|c| c.is_whitespace())
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            out.push(Piece::Word {
                letter: c,
                value,
                tail,
            });
            i = end;
        } else {
            text.push(c);
            i += 1;
        }
    }
    if !text.is_empty() {
        out.push(Piece::Text(text));
    }
    let mut seen = String::new();
    for piece in &out {
        if let Piece::Word { letter, .. } = piece {
            let upper = letter.to_ascii_uppercase();
            if seen.contains(upper) {
                return Err("X Y".to_owned());
            }
            seen.push(upper);
        }
    }
    Ok(out)
}

fn value_of(pieces: &[Piece], letter: char) -> Option<f64> {
    pieces.iter().find_map(|p| match p {
        Piece::Word {
            letter: l, value, ..
        } if l.eq_ignore_ascii_case(&letter) => Some(*value),
        _ => None,
    })
}

/// `pieces` with the words of `pair` written as `new`; the one that is missing (at least one is
/// there) is added after the last, in its letter case, with a space before it.
fn write_pair(pieces: &mut Vec<Piece>, pair: [char; 2], new: [f64; 2]) {
    let is = |p: &Piece, c: char| matches!(p, Piece::Word { letter, .. } if letter.eq_ignore_ascii_case(&c));
    let Some(last) = pieces.iter().rposition(|p| pair.iter().any(|&c| is(p, c))) else {
        return;
    };
    for p in pieces.iter_mut() {
        if let Piece::Word { letter, value, .. } = p
            && let Some(k) = pair.iter().position(|c| c.eq_ignore_ascii_case(letter))
        {
            *value = new[k];
        }
    }
    let Some(k) = (0..2).find(|&k| !pieces.iter().any(|p| is(p, pair[k]))) else {
        return;
    };
    let lower = matches!(&pieces[last], Piece::Word { letter, .. } if letter.is_ascii_lowercase());
    let letter = if lower {
        pair[k].to_ascii_lowercase()
    } else {
        pair[k]
    };
    if k == 0 {
        // The first of the pair goes in front of the one that is there: `X` before `Y`.
        let first = pieces
            .iter()
            .position(|p| pair.iter().any(|&c| is(p, c)))
            .unwrap_or(last);
        pieces.insert(
            first,
            Piece::Word {
                letter,
                value: new[0],
                tail: " ".to_owned(),
            },
        );
    } else {
        let Piece::Word { tail, .. } = &mut pieces[last] else {
            return;
        };
        let added = Piece::Word {
            letter,
            value: new[k],
            tail: std::mem::take(tail),
        };
        pieces.insert(last + 1, Piece::Text(" ".to_owned()));
        pieces.insert(last + 2, added);
    }
}

/// `value` as `written` writes it: three decimals in millimetres, four in inches.
fn rounded(value: f64, inches: bool) -> f64 {
    let step = if inches { 1e4 } else { 1e3 };
    (value * step).round() / step
}

fn render(pieces: &[Piece], inches: bool) -> String {
    let mut out = String::new();
    for p in pieces {
        match p {
            Piece::Text(t) => out.push_str(t),
            Piece::Word {
                letter,
                value,
                tail,
            } => {
                out.push(*letter);
                out.push_str(&written(*value, inches));
                out.push_str(tail);
            }
        }
    }
    out
}

/// `line` in the turned frame of `map`; the state after it is in `walk`. A line with nothing to
/// write comes back as it is. The error is the word that cannot be turned.
pub(super) fn turn_line(line: &str, walk: &mut Start, map: &TextMap) -> Result<String, String> {
    let stripped = strip(line);
    if stripped.is_empty() || stripped.starts_with('$') {
        return super::jog_refused(&stripped, line);
    }
    let Some(parsed) = words(&stripped) else {
        // A word that starts with something else than a letter (an expression, a parameter).
        return if stripped.contains(['X', 'Y', 'I', 'J']) {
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
    walk.apply(&codes);
    let has = |l: char| parsed.iter().any(|(w, _)| *w == l);
    let (axes, centre) = (has('X') || has('Y'), has('I') || has('J'));
    if let Some(word) = super::refused_word(&codes, axes) {
        return Err(word);
    }
    // Machine coordinates are copied; the work position of an axis they moved is not known.
    if walk.forget_machine_move(&codes, [has('X'), has('Y')]) {
        return Ok(line.to_owned());
    }
    // A word that moves the head or sets an arc, wherever it is: an arc in another plane would
    // bulge along machine X even without X, Y, I or J on its line.
    let moves = axes || centre || parsed.iter().any(|(w, _)| matches!(w, 'Z' | 'K' | 'R'));
    if !moves {
        return Ok(line.to_owned());
    }
    let arc = matches!(walk.motion, 2 | 3);
    if arc && walk.plane != 17 {
        return Err(format!("G{}", walk.plane));
    }
    if !axes && !centre {
        return Ok(line.to_owned());
    }
    let mut pieces = pieces(line)?;
    let scale = if walk.inches { INCH } else { 1.0 };
    if axes {
        let [x, y] = ['X', 'Y'].map(|l| value_of(&pieces, l));
        if walk.incremental {
            let v = [x.unwrap_or(0.0), y.unwrap_or(0.0)];
            let exact = map.vector(v);
            let written = [0, 1].map(|k| rounded(exact[k] + walk.carry[k], walk.inches));
            walk.carry = [0, 1].map(|k| exact[k] + walk.carry[k] - written[k]);
            write_pair(&mut pieces, ['X', 'Y'], written);
            for (slot, d) in walk.position.iter_mut().zip(v) {
                *slot = slot.map(|p| p + d * scale);
            }
        } else {
            let target = [
                x.map(|v| v * scale).or(walk.position[0]),
                y.map(|v| v * scale).or(walk.position[1]),
            ];
            let [Some(tx), Some(ty)] = target else {
                let missing = if target[0].is_none() { 'X' } else { 'Y' };
                return Err(format!("{missing} unknown"));
            };
            walk.carry = [0.0; 2];
            let at = map.point([tx, ty]);
            write_pair(&mut pieces, ['X', 'Y'], at.map(|v| v / scale));
            walk.position = [Some(tx), Some(ty)];
        }
        walk.forget_probed(&codes, [has('X'), has('Y')]);
    }
    if arc && centre {
        let v = ['I', 'J'].map(|l| value_of(&pieces, l).unwrap_or(0.0));
        write_pair(&mut pieces, ['I', 'J'], map.vector(v));
    }
    Ok(render(&pieces, walk.inches))
}
