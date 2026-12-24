//! The parser of the canonical text (ADR bw87): the lines of a text read in order into a program,
//! the first refusal in a file winning. A written program parses back equal; foreign text is
//! normalised on the way in.

use super::lex::{Line, lex};
use super::program::{Head, Instruction, JobMode, Program};
use super::refusal::{Reason, Refusal};
use super::units::{Feed, PerMille, Speed};
use super::{ADDON_MARKER, RASTER_MARKER, VERSION, marker_word};

/// A word read and dropped, with its line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    /// The 1-based line.
    pub line: u32,
    /// The word, `G40`, `G43`, `G49`, `G64` or `G80`.
    pub word: String,
}

/// A parsed text: the program, the line each instruction starts on, and what was dropped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    /// The program.
    pub program: Program,
    /// For each instruction of the body, the line it starts on (a raster line: its marker).
    pub lines: Vec<u32>,
    /// The words read and dropped.
    pub warnings: Vec<Warning>,
}

/// The parser's modal state.
#[allow(clippy::struct_excessive_bools)] // invariant: one flag per modal fact of the text
pub(super) struct State {
    pub mode: JobMode,
    pub relative: bool,
    pub work_offset: bool,
    pub head: Head,
    pub feed: Option<Feed>,
    pub power: PerMille,
    pub speed: Option<Speed>,
    /// The hole the active cycle repeats.
    pub cycle: Option<super::program::DrillHole>,
    pub moved: bool,
    pub ended: bool,
    /// Which once-per-program groups were given: units, distance, plane, feed mode, arc
    /// distance, offset.
    pub given: [bool; 6],
    pub warnings: Vec<Warning>,
}

/// The program of `text`.
///
/// # Errors
/// The first [`Refusal`]: the line, the word and what it broke.
#[allow(clippy::too_many_lines)] // invariant: one pass over the lines, split by the state it needs
pub fn parse(text: &str) -> Result<Parsed, Refusal> {
    let lines: Vec<&str> = {
        let mut all: Vec<&str> = text.split('\n').collect();
        if all.last() == Some(&"") {
            all.pop();
        }
        all.into_iter()
            .map(|l| l.strip_suffix('\r').unwrap_or(l))
            .collect()
    };
    let blank = |l: &str| l.bytes().all(|b| b == b' ');
    let skippable = |l: &str| blank(l) || l.trim() == "%";
    let first = lines.iter().position(|l| !skippable(l));
    let number_of_first = u32::try_from(first.unwrap_or(0) + 1).unwrap_or(u32::MAX);
    let Some(first) = first else {
        return Err(Refusal::new(1, "", Reason::ModeMissing));
    };
    let mode = e1(number_of_first, lines[first])?;
    // a `%` line at the end is dropped: the last line that is not blank
    let last = lines.iter().rposition(|l| !blank(l)).unwrap_or(first);
    let mut state = State {
        mode,
        relative: false,
        work_offset: false,
        head: [0; 3],
        feed: None,
        power: PerMille(0),
        speed: None,
        cycle: None,
        moved: false,
        ended: false,
        given: [false; 6],
        warnings: Vec::new(),
    };
    let mut header = Vec::new();
    let mut body = Vec::new();
    let mut at = Vec::new();
    let mut in_header = true;
    let mut k = first + 1;
    while k < lines.len() {
        let number = u32::try_from(k + 1).unwrap_or(u32::MAX);
        let source = lines[k];
        k += 1;
        if blank(source) {
            continue;
        }
        if source.trim() == "%" {
            if k - 1 == last {
                continue;
            }
            return Err(Refusal::new(number, "%", Reason::NotTaken("%".to_owned())));
        }
        let line = lex(number, source)?;
        if line.words.is_empty() {
            let Some(text) = joined(&line) else { continue };
            match extension(&text, &line)? {
                None => {
                    if state.ended || !in_header {
                        body.push(Instruction::Comment(text));
                        at.push(number);
                    } else {
                        header.push(text);
                    }
                }
                Some(Extension::Addon(id, value)) => {
                    in_header = false;
                    if state.ended {
                        return Err(Refusal::new(
                            number,
                            format!("{ADDON_MARKER})"),
                            Reason::AfterEnd(format!("{ADDON_MARKER})")),
                        ));
                    }
                    state.cycle = None;
                    body.push(Instruction::Addon { id, value });
                    at.push(number);
                }
                Some(Extension::Raster(count)) => {
                    in_header = false;
                    if state.ended {
                        return Err(Refusal::new(
                            number,
                            format!("{RASTER_MARKER})"),
                            Reason::AfterEnd(format!("{RASTER_MARKER})")),
                        ));
                    }
                    let (instruction, used) = state.raster(number, count, &lines[k..], k)?;
                    k += used;
                    body.push(instruction);
                    at.push(number);
                }
            }
            continue;
        }
        in_header = false;
        if let Some(instruction) = state.block(line)? {
            body.push(instruction);
            at.push(number);
        }
    }
    Ok(Parsed {
        program: Program {
            mode,
            relative: state.relative,
            work_offset: state.work_offset,
            header,
            body,
        },
        lines: at,
        warnings: state.warnings,
    })
}

/// The comment of a comment-only line: its comments joined by a space; `None` for a line that
/// holds no comment at all.
fn joined(line: &Line) -> Option<String> {
    (!line.comments.is_empty()).then(|| line.comments.join(" "))
}

/// An extension comment in the body.
enum Extension {
    Addon(String, u8),
    Raster(usize),
}

/// What a comment is: `None` for an ordinary one; a refusal for any other `(curvyo ...)`.
fn extension(text: &str, line: &Line) -> Result<Option<Extension>, Refusal> {
    // a line holding several comments is read as one; an extension must stand alone
    let trimmed = text.trim();
    let word = marker_word();
    if trimmed != word && !trimmed.starts_with(&format!("{word} ")) {
        return Ok(None);
    }
    let unknown = || {
        Err(Refusal::new(
            line.number,
            format!("({trimmed})"),
            Reason::UnknownExtension(trimmed.to_owned()),
        ))
    };
    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    match parts.as_slice() {
        [w, "canonical", ..] if *w == word && line.comments.len() == 1 => Err(Refusal::new(
            line.number,
            format!("({trimmed})"),
            Reason::GivenTwice(format!("({trimmed})")),
        )),
        [w, "raster", n] if *w == word && line.comments.len() == 1 => {
            match n
                .bytes()
                .all(|b| b.is_ascii_digit())
                .then(|| n.parse::<usize>())
            {
                Some(Ok(count)) => Ok(Some(Extension::Raster(count))),
                _ => unknown(),
            }
        }
        [w, "addon", id, value] if *w == word && line.comments.len() == 1 => {
            let id_ok = !id.is_empty()
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
            match (id_ok, value.parse::<u8>()) {
                (true, Ok(value)) => Ok(Some(Extension::Addon((*id).to_owned(), value))),
                _ => unknown(),
            }
        }
        _ => unknown(),
    }
}

/// The E1 line: `(curvyo canonical <v> <laser|spindle>)`.
fn e1(number: u32, source: &str) -> Result<JobMode, Refusal> {
    // S1-C8: the refusal names line 1, also when blank or `%` lines come first
    let missing = || Refusal::new(1, "", Reason::ModeMissing);
    let line = lex(number, source).map_err(|r| {
        if r.reason == Reason::LineTooLong || r.reason == Reason::NotAscii {
            r
        } else {
            missing()
        }
    })?;
    if !line.words.is_empty() || line.comments.len() != 1 {
        return Err(missing());
    }
    let parts: Vec<&str> = line.comments[0].split_whitespace().collect();
    let [w, "canonical", version, mode] = parts.as_slice() else {
        return Err(missing());
    };
    if *w != marker_word() {
        return Err(missing());
    }
    let version = version
        .bytes()
        .all(|b| b.is_ascii_digit())
        .then(|| version.parse::<u32>().ok())
        .flatten()
        .filter(|&v| v >= 1)
        .ok_or_else(missing)?;
    let mode = match *mode {
        "laser" => JobMode::Laser,
        "spindle" => JobMode::Spindle,
        _ => return Err(missing()),
    };
    if version > VERSION {
        return Err(Refusal::new(number, "", Reason::NewerVersion(version)));
    }
    Ok(mode)
}
