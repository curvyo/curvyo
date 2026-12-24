//! One line of canonical text as a list of words with their comments (ADR bw87 decision 1): printable ASCII, at
//! most 255 bytes, a word is a letter with a number, lower case and missing spaces are read, a
//! `;` comment and the `N` words are dropped, a `( ... )` comment is kept.

use super::refusal::{Reason, Refusal};
use super::units::parse_grid;

/// The longest line, in bytes, as in `LinuxCNC`.
pub(super) const MAX_LINE_BYTES: usize = 255;

/// One word: a letter and its number.
#[derive(Debug, Clone)]
pub(super) struct Word {
    /// The letter, upper case.
    pub letter: char,
    /// The number as written.
    pub text: String,
    /// The number on the thousandths grid, `None` while the text is no number.
    pub grid: Option<i64>,
    /// Whether a block handler consumed it.
    pub used: bool,
}

impl Word {
    /// The word as written, upper case: `G83`, `X1.5`.
    pub fn spelled(&self) -> String {
        format!("{}{}", self.letter, self.text)
    }
}

/// A line of words and comments.
#[derive(Debug, Clone)]
pub(super) struct Line {
    /// The 1-based line number.
    pub number: u32,
    /// The words in order.
    pub words: Vec<Word>,
    /// The comments in order, without their parentheses.
    pub comments: Vec<String>,
}

fn at(line: u32, word: &str, reason: Reason) -> Refusal {
    Refusal::new(line, word, reason)
}

/// The words and comments of `source`, the text of line `number`.
pub(super) fn lex(number: u32, source: &str) -> Result<Line, Refusal> {
    if source.len() > MAX_LINE_BYTES {
        return Err(at(number, "", Reason::LineTooLong));
    }
    if source.bytes().any(|b| !(b' '..=b'~').contains(&b)) {
        return Err(at(number, "", Reason::NotAscii));
    }
    let bytes = source.as_bytes();
    let mut line = Line {
        number,
        words: Vec::new(),
        comments: Vec::new(),
    };
    let mut k = 0;
    while k < bytes.len() {
        let c = bytes[k];
        match c {
            b' ' => k += 1,
            b'(' => {
                let close = source[k + 1..]
                    .find([')', '('])
                    .map(|n| k + 1 + n)
                    .ok_or_else(|| at(number, "", Reason::UnclosedComment))?;
                if bytes[close] == b'(' {
                    return Err(at(number, "", Reason::NestedComment));
                }
                line.comments.push(source[k + 1..close].to_owned());
                k = close + 1;
            }
            b')' => return Err(at(number, ")", Reason::NotTaken(")".to_owned()))),
            b';' => break,
            b'/' => return Err(at(number, "/", Reason::BlockDelete)),
            b'#' | b'[' | b']' | b'$' | b'%' | b'*' | b'=' | b'<' | b'>' | b'@' | b'&' | b'!'
            | b'?' | b'~' | b'^' | b'"' | b'\'' | b'`' | b'{' | b'}' | b'|' | b'\\' | b':'
            | b',' | b'_' => {
                let token = source[k..].split([' ', '(']).next().unwrap_or("");
                let shown: String = token.chars().take(12).collect();
                return Err(at(number, &shown, Reason::NotTaken(shown.clone())));
            }
            c if c.is_ascii_alphabetic() => {
                let (word, next) = word_at(source, k);
                if let Some(word) = word {
                    line.words.push(word);
                } else {
                    // an `N` word: dropped
                }
                k = next;
            }
            _ => {
                let shown = (c as char).to_string();
                return Err(at(number, &shown, Reason::NotTaken(shown.clone())));
            }
        }
    }
    Ok(line)
}

/// The word that starts at byte `k` and the byte after it; `None` for an `N` word.
fn word_at(source: &str, k: usize) -> (Option<Word>, usize) {
    let bytes = source.as_bytes();
    let letter = (bytes[k] as char).to_ascii_uppercase();
    let start = k + 1;
    let mut end = start;
    if matches!(bytes.get(end), Some(b'+' | b'-')) {
        end += 1;
    }
    while bytes.get(end).is_some_and(u8::is_ascii_digit) {
        end += 1;
    }
    if bytes.get(end) == Some(&b'.') {
        end += 1;
        while bytes.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
        }
    }
    // an exponent is no part of a number: keep it in the token so the refusal can show it
    if matches!(bytes.get(end), Some(b'e' | b'E'))
        && matches!(bytes.get(end + 1), Some(b'0'..=b'9' | b'+' | b'-'))
    {
        end += 1;
        if matches!(bytes.get(end), Some(b'+' | b'-')) {
            end += 1;
        }
        while bytes.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
        }
    }
    let text = source[start..end].to_owned();
    if letter == 'N' && parse_grid(&text).is_some() {
        return (None, end);
    }
    let grid = parse_grid(&text);
    (
        Some(Word {
            letter,
            text,
            grid,
            used: false,
        }),
        end,
    )
}
