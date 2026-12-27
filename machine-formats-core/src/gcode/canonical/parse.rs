//! The parser of the canonical text (ADR bw87): the lines of a text read in order into a program,
//! the first refusal in a file winning. A written program parses back equal; foreign text is
//! normalised on the way in.

use super::lex::{Line, lex};
use super::program::{Head, Instruction, JobMode, Program};
use super::refusal::{Reason, Refusal};
use super::units::{Feed, PerMille, Speed};
use super::units::{Length, parse_grid};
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
    /// For each instruction of the body, the line it starts on (a raster line: its marker; a
    /// raised change: its `T<n> M6` line).
    pub lines: Vec<u32>,
    /// For each raised change (E6), the index of its instruction in the body and the line of its
    /// extension.
    pub safe_z_lines: Vec<(usize, u32)>,
    /// The line of `(curvyo home)` (E8), when the job has one.
    pub home_line: Option<u32>,
    /// The words read and dropped.
    pub warnings: Vec<Warning>,
}

/// The parser's modal state.
#[allow(clippy::struct_excessive_bools)] // invariant: one flag per modal fact of the text
pub(super) struct State {
    pub mode: JobMode,
    /// The version the E1 line names.
    pub version: u32,
    /// The tool changes read so far.
    pub tool_changes: usize,
    /// An E6 whose `T<n> M6` is the next line that is not blank: its z and its line.
    pub pending: Option<(Length, u32)>,
    pub stock_centre: Option<[Length; 2]>,
    pub home_first: bool,
    pub home_line: Option<u32>,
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
    let (mode, version) = e1(number_of_first, lines[first])?;
    // a `%` line at the end is dropped: the last line that is not blank
    let last = lines.iter().rposition(|l| !blank(l)).unwrap_or(first);
    let mut state = State {
        mode,
        version,
        tool_changes: 0,
        pending: None,
        stock_centre: None,
        home_first: false,
        home_line: None,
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
    let mut out = Collected::default();
    let mut k = first + 1;
    while k < lines.len() {
        let number = u32::try_from(k + 1).unwrap_or(u32::MAX);
        let source = lines[k];
        k += 1;
        if blank(source) {
            continue;
        }
        if let Some((_, e6_line)) = state.pending
            && source.trim() == "%"
        {
            return Err(e6_needs_change(e6_line));
        }
        if source.trim() == "%" {
            if k - 1 == last {
                continue;
            }
            return Err(Refusal::new(number, "%", Reason::NotTaken("%".to_owned())));
        }
        let line = lex(number, source)?;
        if let Some((z, e6_line)) = state.pending.take() {
            let instruction = state.raised_change(z, e6_line, line)?;
            out.safe_z_lines.push((out.body.len(), e6_line));
            out.body.push(instruction);
            out.at.push(number);
            continue;
        }
        if line.words.is_empty() {
            k += out.comment_or_extension(&mut state, number, &line, &lines[k..], k)?;
            continue;
        }
        out.in_header = false;
        if let Some(instruction) = state.block(line)? {
            if matches!(instruction, Instruction::ToolChange { .. }) {
                state.tool_changes += 1;
            }
            out.body.push(instruction);
            out.at.push(number);
        }
    }
    if let Some((_, e6_line)) = state.pending {
        return Err(e6_needs_change(e6_line));
    }
    Ok(Parsed {
        program: Program {
            mode,
            relative: state.relative,
            work_offset: state.work_offset,
            header: out.header,
            body: out.body,
            stock_centre: state.stock_centre,
            home_first: state.home_first,
        },
        lines: out.at,
        safe_z_lines: out.safe_z_lines,
        home_line: state.home_line,
        warnings: state.warnings,
    })
}

/// What the pass over the lines collects: the maker's header, the body, the source line of each
/// body instruction and the lines of the E6 raises.
struct Collected {
    header: Vec<String>,
    body: Vec<Instruction>,
    at: Vec<u32>,
    safe_z_lines: Vec<(usize, u32)>,
    /// Whether no instruction has come yet, so a comment belongs to the header.
    in_header: bool,
}

impl Default for Collected {
    fn default() -> Self {
        Self {
            header: Vec::new(),
            body: Vec::new(),
            at: Vec::new(),
            safe_z_lines: Vec::new(),
            in_header: true,
        }
    }
}

impl Collected {
    /// Takes a line without words: a comment, a marker line or an extension. `rest` are the lines
    /// after it, the first at index `next`; returns how many of them a raster marker used.
    fn comment_or_extension(
        &mut self,
        state: &mut State,
        number: u32,
        line: &Line,
        rest: &[&str],
        next: usize,
    ) -> Result<usize, Refusal> {
        let Some(text) = joined(line) else {
            return Ok(0);
        };
        let after_end = |marker: &str| {
            Refusal::new(
                number,
                format!("{marker})"),
                Reason::AfterEnd(format!("{marker})")),
            )
        };
        match extension(&text, line)? {
            None => {
                if state.ended || !self.in_header {
                    self.body.push(Instruction::Comment(text));
                    self.at.push(number);
                } else {
                    self.header.push(text);
                }
            }
            Some(Extension::Addon(id, value)) => {
                self.in_header = false;
                if state.ended {
                    return Err(after_end(ADDON_MARKER));
                }
                state.cycle = None;
                self.body.push(Instruction::Addon { id, value });
                self.at.push(number);
            }
            Some(ext @ (Extension::SafeZ(_) | Extension::StockCentre(_) | Extension::Home)) => {
                self.in_header = false;
                state.extension(number, &ext)?;
            }
            Some(Extension::Raster(count)) => {
                self.in_header = false;
                if state.ended {
                    return Err(after_end(RASTER_MARKER));
                }
                let (instruction, used) = state.raster(number, count, rest, next)?;
                self.body.push(instruction);
                self.at.push(number);
                return Ok(used);
            }
        }
        Ok(0)
    }
}

/// The word an E6 refusal names.
const CHANGE_SAFE_Z_WORD: &str = "(curvyo change_safe_z)";
const STOCK_CENTRE_WORD: &str = "(curvyo stock_centre)";
const HOME_WORD: &str = "(curvyo home)";

/// The refusal of an E6 whose next line that is not blank holds no `T<n> M6`.
fn e6_needs_change(line: u32) -> Refusal {
    Refusal::new(
        line,
        CHANGE_SAFE_Z_WORD,
        Reason::Needs(
            CHANGE_SAFE_Z_WORD.to_owned(),
            "T<n> M6 on the next line".to_owned(),
        ),
    )
}

impl State {
    /// The tool change an E6 at `e6_line` raises: `line`, the next line that is not blank, must be
    /// its `T<n> M6`, and the change must not be the first tool.
    fn raised_change(
        &mut self,
        z: Length,
        e6_line: u32,
        line: Line,
    ) -> Result<Instruction, Refusal> {
        let change = if line.words.is_empty() {
            None
        } else {
            self.block(line).ok().flatten()
        };
        let Some(Instruction::ToolChange { tool, .. }) = change else {
            return Err(e6_needs_change(e6_line));
        };
        if self.tool_changes == 0 {
            return Err(Refusal::new(
                e6_line,
                CHANGE_SAFE_Z_WORD,
                Reason::BeforeFirstTool(CHANGE_SAFE_Z_WORD.to_owned()),
            ));
        }
        self.tool_changes += 1;
        Ok(Instruction::ToolChange {
            tool,
            safe_z: Some(z),
        })
    }

    /// Takes an E6, E7 or E8 line: its version, its job mode and, for E7 and E8, once and before
    /// the first move. E6 waits for its `T<n> M6`.
    fn extension(&mut self, number: u32, ext: &Extension) -> Result<(), Refusal> {
        let (word, mode) = match ext {
            Extension::SafeZ(_) => (CHANGE_SAFE_Z_WORD, JobMode::Spindle),
            Extension::StockCentre(_) => (STOCK_CENTRE_WORD, JobMode::Spindle),
            Extension::Home => (HOME_WORD, JobMode::Laser),
            Extension::Addon(..) | Extension::Raster(_) => return Ok(()),
        };
        let refuse = |reason: Reason| Err(Refusal::new(number, word, reason));
        if self.version < 2 {
            return refuse(Reason::NeedsVersion(word.to_owned()));
        }
        if self.mode != mode {
            return refuse(Reason::NotInMode(word.to_owned(), self.mode));
        }
        if self.ended {
            return refuse(Reason::AfterEnd(word.to_owned()));
        }
        match ext {
            Extension::SafeZ(z) => self.pending = Some((*z, number)),
            Extension::StockCentre(centre) => {
                self.once_ext(word, number, self.stock_centre.is_some())?;
                self.stock_centre = Some(*centre);
            }
            Extension::Home => {
                self.once_ext(word, number, self.home_first)?;
                self.home_first = true;
                self.home_line = Some(number);
            }
            Extension::Addon(..) | Extension::Raster(_) => {}
        }
        Ok(())
    }

    /// E7 and E8 are given once, before the first move.
    fn once_ext(&self, word: &str, number: u32, given: bool) -> Result<(), Refusal> {
        let refuse = |reason: Reason| Err(Refusal::new(number, word, reason));
        if given {
            return refuse(Reason::GivenTwice(word.to_owned()));
        }
        if self.moved {
            return refuse(Reason::AfterFirstMove(word.to_owned()));
        }
        Ok(())
    }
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
    /// E6: the changer's safe Z for the next change.
    SafeZ(Length),
    /// E7: the stock's centre.
    StockCentre([Length; 2]),
    /// E8: home first.
    Home,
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
        [w, "change_safe_z", z] if *w == word && line.comments.len() == 1 => {
            parse_grid(z).map_or_else(unknown, |z| Ok(Some(Extension::SafeZ(Length(z)))))
        }
        [w, "stock_centre", x, y] if *w == word && line.comments.len() == 1 => {
            match (parse_grid(x), parse_grid(y)) {
                (Some(x), Some(y)) => Ok(Some(Extension::StockCentre([Length(x), Length(y)]))),
                _ => unknown(),
            }
        }
        [w, "home"] if *w == word && line.comments.len() == 1 => Ok(Some(Extension::Home)),
        _ => unknown(),
    }
}

/// The E1 line: `(curvyo canonical <v> <laser|spindle>)`.
fn e1(number: u32, source: &str) -> Result<(JobMode, u32), Refusal> {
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
    Ok((mode, version))
}
