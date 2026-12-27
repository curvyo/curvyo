//! The refusals of the canonical text (ADR bw87 decision 9): one text per case, the first
//! refusal in a file winning. `Refusal` is the structured answer; `text` words it for the
//! connector or for the app, which differ in one case only, a newer version.

use std::fmt;

/// Who words the refusal: the connector says "a newer connector", the app "a newer" and the name
/// of its product.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reader {
    /// The connector's parser.
    Connector,
    /// The app's parser, with its product name.
    App(&'static str),
}

/// What a line broke.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reason {
    /// No `(curvyo canonical <v> <laser|spindle>)` line first.
    ModeMissing,
    /// The E1 line names a version above the reader's.
    NewerVersion(u32),
    /// A line over 255 bytes.
    LineTooLong,
    /// A byte outside printable ASCII (the connector's intake answers this before parsing).
    NotAscii,
    /// A comment inside a comment.
    NestedComment,
    /// A comment that is not closed.
    UnclosedComment,
    /// `/` at the start of a line.
    BlockDelete,
    /// A number with an exponent, a missing digit or too large; the text is what was written.
    NotANumber(String),
    /// A letter with no number after it (`X`).
    NoNumber(String),
    /// A word that needs another word on its line: `(word, what)`, `S500` and `M3 or M4`.
    Needs(String, String),
    /// A word outside its range: `(word, range)`, `T10000` and `1 to 9999`.
    OutOfRange(String, String),
    /// A second `G0` to `G3` word on one line.
    SecondMotion(String),
    /// Two `M` words on one line.
    OneMWord,
    /// A word the subset does not take, or refuses by name.
    NotTaken(String),
    /// A word the job mode does not take (`M7` in a laser job).
    NotInMode(String, crate::gcode::canonical::JobMode),
    /// An extension of canonical 2 in a file that says canonical 1 (E6 to E8).
    NeedsVersion(String),
    /// An E6 line before the program's first `T<n> M6`.
    BeforeFirstTool(String),
    /// A once-per-program word given twice.
    GivenTwice(String),
    /// A once-per-program word after the first move.
    AfterFirstMove(String),
    /// `T` without `M6` on its line.
    NeedsM6(String),
    /// A word the block needs: `(code, word)`, `G83` and `R`.
    NeedsWord(String, char),
    /// `G2` or `G3` without `I` or `J`.
    NeedsIJ(String),
    /// A block after the program end.
    AfterEnd(String),
    /// `(curvyo raster 0)`.
    RasterEmpty,
    /// A `(curvyo ...)` comment that is not an extension.
    UnknownExtension(String),
    /// The raster line's stretches are not on one straight line.
    RasterNotStraight,
    /// The raster line goes back.
    RasterGoesBack,
    /// The marker's count and the blocks that follow differ: `(found, marker)`.
    RasterCount(usize, usize),
    /// A word the raster line does not take.
    RasterWord(String),
    /// An instruction the writer of the dialect cannot write yet (translation, not parsing).
    NotTranslated(String),
    /// An output change on a machine whose map has no such output (slice 1 maps none).
    OutputNotMapped(u16),
    /// An add-on marker the machine has no add-on for (slice 1 maps the air pump, `air`).
    AddonNotMapped(String),
    /// A word the dialect's table lacks: `(word, dialect key)`.
    NotInDialect(String, String),
    /// A dialect key this version of the crate does not write.
    UnknownDialect(String),
    /// A dialect key of the other job mode: `(key, the job's mode)`.
    DialectMode(String, crate::gcode::canonical::JobMode),
    /// What a laser dialect's row cannot say, by its controller's name (`Smoothieware has no air assist word yet`).
    DialectCannot(String),
    /// What the machine config cannot write for this job, in its own words (`T3 is in no pocket
    /// of the magazine`).
    Config(String),
}

/// The first thing a canonical text breaks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// The 1-based line, counted over the whole text (the E1 line included).
    pub line: u32,
    /// The word or thing refused, as written (empty when the whole line is).
    pub word: String,
    /// What it broke.
    pub reason: Reason,
}

impl Refusal {
    pub(super) fn new(line: u32, word: impl Into<String>, reason: Reason) -> Self {
        Self {
            line,
            word: word.into(),
            reason,
        }
    }

    /// The refusal in the words of ADR bw87 decision 9, `Line n: ...`, for `reader`.
    #[must_use]
    pub fn text(&self, reader: Reader) -> String {
        let n = self.line;
        let rest = match &self.reason {
            Reason::ModeMissing => "the job mode is missing".to_owned(),
            Reason::NewerVersion(v) => format!(
                "canonical {v} needs a newer {}",
                match reader {
                    Reader::Connector => "connector",
                    Reader::App(product) => product,
                }
            ),
            Reason::LineTooLong => "the line is longer than 255 bytes".to_owned(),
            Reason::NotAscii => "a byte outside printable ASCII is not taken".to_owned(),
            Reason::NestedComment => "a comment inside a comment is not taken".to_owned(),
            Reason::UnclosedComment => "a comment is not closed".to_owned(),
            Reason::BlockDelete => "/ (block delete) is not taken in a canonical job".to_owned(),
            Reason::NotANumber(token) => format!("{token} is not a number"),
            Reason::NoNumber(word) => format!("{word} has no number"),
            Reason::Needs(word, what) => format!("{word} needs {what}"),
            Reason::OutOfRange(word, range) => format!("{word} is outside {range}"),
            Reason::SecondMotion(word) => format!("{word} is a second motion on this line"),
            Reason::OneMWord => "one M word per line".to_owned(),
            Reason::NotTaken(word) => format!("{word} is not taken in a canonical job"),
            Reason::NotInMode(word, mode) => {
                format!("{word} is not taken in a {} job", mode.word())
            }
            Reason::NeedsVersion(word) => format!("{word} needs canonical 2"),
            Reason::BeforeFirstTool(word) => format!("{word} before the first tool is not taken"),
            Reason::GivenTwice(word) => format!("{word} is given twice"),
            Reason::AfterFirstMove(word) => {
                format!("{word} after the first move is not taken in a canonical job")
            }
            Reason::NeedsM6(word) => format!("{word} needs M6 on the same line"),
            Reason::NeedsWord(code, letter) => format!("{code} needs {letter}"),
            Reason::NeedsIJ(code) => format!("{code} needs I and J"),
            Reason::AfterEnd(word) => format!("{word} after the program end is not taken"),
            Reason::RasterEmpty => "the raster line needs at least 1 block".to_owned(),
            Reason::UnknownExtension(text) => {
                format!("({text}) is not a canonical extension")
            }
            Reason::RasterNotStraight => "the raster line is not straight".to_owned(),
            Reason::RasterGoesBack => "the raster line goes back".to_owned(),
            Reason::RasterCount(found, marker) => {
                format!("the raster line has {found} blocks, the marker says {marker}")
            }
            Reason::RasterWord(word) => format!("{word} in a raster line"),
            Reason::NotTranslated(what) => format!("{what} cannot be translated yet"),
            Reason::OutputNotMapped(k) => format!("output {k} is not mapped on this machine"),
            Reason::AddonNotMapped(id) => format!("add-on {id} is not mapped on this machine"),
            Reason::NotInDialect(word, key) => format!("{word} is not in the {key} dialect"),
            Reason::UnknownDialect(key) => format!("the dialect {key} is not known here"),
            Reason::DialectMode(key, mode) => {
                format!("{key} is not a dialect for a {} job", mode.word())
            }
            Reason::DialectCannot(text) | Reason::Config(text) => text.clone(),
        };
        match self.reason {
            // the caller's mistake, not a line of the file
            Reason::UnknownDialect(_) | Reason::DialectMode(..) => rest,
            _ => format!("Line {}: {rest}", group(n)),
        }
    }
}

/// `1234` as `1,234`, as the spec's refusals write line numbers.
fn group(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (k, c) in digits.chars().enumerate() {
        if k > 0 && (digits.len() - k).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text(Reader::Connector))
    }
}

impl std::error::Error for Refusal {}
