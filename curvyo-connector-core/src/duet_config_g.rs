//! A Duet's `config.g` as a pure model (ADR xc9v decision 3): parsing keeps every byte of the
//! text, so a write splices the value text of one parameter and nothing else.
//!
//! Syntax as the `RepRapFirmware` G-code documentation states it (docs.duet3d.com, "G-code
//! meta commands", "G-code dictionary"): a line is a code (`M92`) and words, each a letter and
//! its value; `;` starts a comment outside a quoted string (`"..."`); `(` starts a comment too
//! (everything from it is ignored here, so a word after it is never a row); a line may start
//! with `N<line number>` and end with `*<checksum>`; a value may be an expression in `{...}`, a
//! quoted string or a colon list (`X80:80`); `if`, `elif`, `else` and `while` open indented
//! blocks. `M98 P"file"` runs another file and `M501` reads `config-override.g`.
//!
//! Rows: every parameter of a line of a code in `DUET_CODES`
//! is a row `duet:M92.X`, one parameter of one line; the other lines are kept and have no row.
//! Letters are read in either case. `M208` takes the kind of limit from its `S` word: `S1`
//! stays part of the key (`M208S1`), `S0` is the upper limit and the same code as no `S`, so
//! the two `M208` lines of a normal file are two codes and stay writable.
//!
//! Proposals (the documentation does not say, so each errs towards read-only): a code that
//! stands on two lines makes every row of both lines read-only (the later line may undo the
//! earlier one); a line of a code that the model does not read in full (a word without a
//! letter or a value, a parameter twice, an `S` other than `S0` or `S1`) makes every row of
//! that code read-only, and its parameter that stands twice is never written; a line with a
//! checksum, a line inside any open `if`, `elif`, `else` or `while` block (blocks are a stack of
//! indents) and a line whose indent is in doubt (tabs and blanks mixed, an indent outside every
//! block) are never written; a value is written only when the file's value is a plain number
//! (the same rule as the INI). Whether lower-case letters mean the same to the firmware is
//! unverified.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use crate::file_catalogue::DUET_CODES;
use crate::ini::{Hold, IniDoc, IniEntry, lines};
use crate::settings_source::is_duet_code;
use crate::settings_table::{SettingKey, SettingText};

/// The file `M501` reads.
pub const OVERRIDE_FILE: &str = "config-override.g";

/// The files at most followed from one `config.g`, and how deep.
pub const MAX_FOLLOWED: usize = 8;
/// How deep includes are followed.
pub const MAX_DEPTH: usize = 3;

/// One word of a line: where it stands in the line and the letter it starts with.
struct Word {
    range: Range<usize>,
}

/// The code part of `line` (before a comment, without a checksum) and the checksum flag.
fn code_part(line: &str) -> (&str, bool) {
    let mut in_quote = false;
    let mut end = line.len();
    for (i, c) in line.char_indices() {
        match c {
            '"' => in_quote = !in_quote,
            ';' | '(' if !in_quote => {
                end = i;
                break;
            }
            _ => {}
        }
    }
    let code = &line[..end];
    let trimmed = code.trim_end();
    match trimmed.rsplit_once('*') {
        // The checksum follows the last word, glued to it or after a blank: it is no part of
        // any value, so the words are read without it.
        Some((before, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => {
            (before, true)
        }
        _ => (code, false),
    }
}

/// The words of `code`: runs without blanks, braces and quotes kept whole.
fn words(code: &str) -> Vec<Word> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    let (mut depth, mut in_quote) = (0_usize, false);
    for (i, c) in code.char_indices() {
        if start.is_none() && !c.is_whitespace() {
            start = Some(i);
        }
        match c {
            '"' => in_quote = !in_quote,
            '{' if !in_quote => depth += 1,
            '}' if !in_quote => depth = depth.saturating_sub(1),
            c if c.is_whitespace() && !in_quote && depth == 0 => {
                if let Some(s) = start.take() {
                    out.push(Word { range: s..i });
                }
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        out.push(Word {
            range: s..code.len(),
        });
    }
    out
}

/// A line's code as a key spells it, upper case (`M92`), and the words after it.
fn code_of<'a>(code: &'a str, words: &'a [Word]) -> Option<(String, &'a [Word])> {
    let mut at = 0;
    let first = words.first()?;
    let text = &code[first.range.clone()];
    if text.len() > 1
        && matches!(text.as_bytes()[0], b'N' | b'n')
        && text[1..].bytes().all(|b| b.is_ascii_digit())
    {
        at = 1;
    }
    let word = &code[words.get(at)?.range.clone()];
    let upper = word.to_ascii_uppercase();
    is_duet_code(&upper).then(|| (upper, &words[at + 1..]))
}

/// The indent of `line` (its leading blanks), and whether it is blank or only a comment.
fn indent_of(line: &str) -> (&str, bool) {
    let body = line.trim_start();
    (
        &line[..line.len() - body.len()],
        body.is_empty() || body.starts_with([';', '(']),
    )
}

/// Whether two indents can be compared by length: both made of the same blank (or one empty).
fn comparable(a: &str, b: &str) -> bool {
    let kind = |s: &str| (s.contains(' '), s.contains('\t'));
    let (ka, kb) = (kind(a), kind(b));
    ka == (false, false) || kb == (false, false) || (ka == kb && ka != (true, true))
}

/// The blocks open at a line: the indents of their `if`, `elif`, `else` or `while` lines.
#[derive(Default)]
struct Blocks {
    open: Vec<String>,
}

impl Blocks {
    /// Closes the blocks `indent` ends and says whether a line so indented is held: inside any
    /// open block, or in doubt (tabs and blanks mixed, a dedent to no level a block stood at).
    fn held(&mut self, indent: &str) -> bool {
        if indent.contains(' ') && indent.contains('\t') {
            return true;
        }
        let mut closed: Option<String> = None;
        while let Some(top) = self.open.last() {
            if !comparable(top, indent) {
                // Which block the line belongs to cannot be told: every block stays open.
                return true;
            }
            if top.len() < indent.len() {
                break;
            }
            closed = self.open.pop();
        }
        let on_a_level = closed.is_none_or(|level| level == indent);
        !self.open.is_empty() || !on_a_level
    }

    fn push(&mut self, indent: &str) {
        self.open.push(indent.to_owned());
    }
}

/// The first word of `line`, lower case, when it opens a block (`if`, `elif`, `else`, `while`).
fn opens_block(line: &str) -> bool {
    let first = line.split_whitespace().next().unwrap_or("");
    matches!(
        first.to_ascii_lowercase().as_str(),
        "if" | "elif" | "else" | "while"
    )
}

/// A line's `M98 P"file"` target, and whether it is `M501`.
fn include_of(code: &str, words: &[Word]) -> Option<String> {
    let (name, rest) = code_of(code, words)?;
    match name.as_str() {
        "M501" => Some(OVERRIDE_FILE.to_owned()),
        "M98" => rest.iter().find_map(|w| {
            let text = &code[w.range.clone()];
            let value = text.get(1..)?;
            (text.as_bytes()[0].eq_ignore_ascii_case(&b'P') && value.starts_with('"'))
                .then(|| value.trim_matches('"').to_owned())
        }),
        _ => None,
    }
}

/// One line of a code in `DUET_CODES`, as far as the model understands it.
struct CodeLine {
    /// The code as the firmware names it (`M208`).
    name: String,
    /// The code with the kind of limit (`M208S1`); `None` when the line does not say it
    /// clearly.
    key_code: Option<String>,
    /// The parameters that are rows.
    entries: Vec<IniEntry>,
    /// A word the model does not read (no letter, no value, a parameter twice): the code may
    /// mean more than its rows say.
    unclear: bool,
}

/// The kind of limit an `M208` `S` word names: `S0` (the upper limit) is the line without `S`.
fn m208_code(value: &str) -> Option<String> {
    match value {
        "0" => Some("M208".to_owned()),
        "1" => Some("M208S1".to_owned()),
        _ => None,
    }
}

/// One line's rows, when it is a line of a code in `DUET_CODES`.
fn line_entries(code: &str, ws: &[Word], base: usize, hold: Option<Hold>) -> Option<CodeLine> {
    let (name, params) = code_of(code, ws)?;
    if !DUET_CODES.contains(&name.as_str()) {
        return None;
    }
    let mut line = CodeLine {
        key_code: Some(name.clone()),
        name,
        entries: Vec::new(),
        unclear: false,
    };
    let mut rows: Vec<(char, String, Range<usize>)> = Vec::new();
    let mut letters: Vec<char> = Vec::new();
    for w in params {
        let text = &code[w.range.clone()];
        let Some(letter) = text.chars().next().filter(char::is_ascii_alphabetic) else {
            line.unclear = true;
            continue;
        };
        let letter = letter.to_ascii_uppercase();
        if letters.contains(&letter) {
            line.unclear = true;
        }
        letters.push(letter);
        let value = &text[1..];
        let from = base + w.range.start + 1;
        if line.name == "M208" && letter == 'S' {
            line.key_code = line.key_code.take().and_then(|_| m208_code(value));
            continue;
        }
        if SettingText::new(value).is_err() || value.is_empty() {
            line.unclear = true;
            continue;
        }
        rows.push((letter, value.to_owned(), from..from + value.len()));
    }
    let key_code = line.key_code.clone().unwrap_or_else(|| line.name.clone());
    line.entries = rows
        .into_iter()
        .map(|(letter, value, span)| IniEntry {
            key: SettingKey::of_duet(&key_code, letter),
            value,
            span,
            hold,
        })
        .collect();
    Some(line)
}

/// A mapped code the first word of `code` holds glued to a line number or to its first
/// parameter (`N10M92`, `M92X90`): such a line is not read, so the code must count as unclear.
fn glued_code(code: &str, ws: &[Word]) -> Option<CodeLine> {
    let first = code[ws.first()?.range.clone()].to_ascii_uppercase();
    let rest = first
        .strip_prefix('N')
        .map(|t| t.trim_start_matches(|c: char| c.is_ascii_digit()))
        .filter(|t| t.len() < first.len() - 1)
        .unwrap_or(&first);
    let name = DUET_CODES.iter().find(|name| {
        rest.strip_prefix(**name).is_some_and(|after| {
            after.is_empty() || after.starts_with(|c: char| c.is_ascii_alphabetic())
        })
    })?;
    (rest != *name || rest.len() != first.len()).then(|| CodeLine {
        name: (*name).to_owned(),
        key_code: None,
        entries: Vec::new(),
        unclear: true,
    })
}

/// Whether an entry of the line at an index of `all` is held by the other lines: its code
/// stands on two lines, a line of the same code is not read in full, or its parameter stands
/// twice on its own line.
fn repeated(all: &[CodeLine]) -> impl Fn(usize, &IniEntry) -> bool + '_ {
    let mut codes: HashMap<&str, usize> = HashMap::new();
    let mut unclear: HashSet<&str> = HashSet::new();
    let mut twice: HashSet<(usize, &SettingKey)> = HashSet::new();
    for (i, line) in all.iter().enumerate() {
        match &line.key_code {
            Some(code) => *codes.entry(code.as_str()).or_default() += 1,
            None => {
                unclear.insert(line.name.as_str());
            }
        }
        if line.unclear {
            unclear.insert(line.name.as_str());
        }
        let mut seen: HashSet<&SettingKey> = HashSet::new();
        for entry in &line.entries {
            if !seen.insert(&entry.key) {
                twice.insert((i, &entry.key));
            }
        }
    }
    move |i, entry| {
        let line = &all[i];
        unclear.contains(line.name.as_str())
            || twice.contains(&(i, &entry.key))
            || line
                .key_code
                .as_deref()
                .is_some_and(|code| codes.get(code).copied().unwrap_or(0) > 1)
    }
}

/// Parses `text`; every text parses, a line the model does not understand is kept as it is.
#[must_use]
pub fn parse(text: &str) -> IniDoc {
    let bom = if text.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };
    let body = &text[bom..];
    let mut all: Vec<CodeLine> = Vec::new();
    let mut includes = Vec::new();
    let mut blocks = Blocks::default();
    for range in lines(body) {
        let line = &body[range.clone()];
        let (indent, quiet) = indent_of(line);
        if quiet {
            continue;
        }
        let conditional = blocks.held(indent);
        if opens_block(line) {
            blocks.push(indent);
            continue;
        }
        let (code, checksum) = code_part(line);
        let ws = words(code);
        if let Some(file) = include_of(code, &ws) {
            includes.push(file);
        }
        let hold = if checksum {
            Some(Hold::Checksum)
        } else if conditional {
            Some(Hold::Conditional)
        } else {
            None
        };
        if let Some(entry) =
            line_entries(code, &ws, bom + range.start, hold).or_else(|| glued_code(code, &ws))
        {
            all.push(entry);
        }
    }
    let held = repeated(&all);
    let mut entries = Vec::new();
    for (i, line) in all.iter().enumerate() {
        for entry in &line.entries {
            let mut entry = entry.clone();
            if held(i, &entry) {
                entry.hold = Some(Hold::Repeated);
            }
            entries.push(entry);
        }
    }
    IniDoc::from_parts(entries, includes)
}

/// Another file that sets a parameter `config.g` sets too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Override {
    /// The key both set.
    pub key: SettingKey,
    /// The other file's name, as `M98` or `M501` named it.
    pub file: String,
    /// The value the other file gives.
    pub value: String,
}

/// The parameters of `main` that a file of `others` (name, text, in the order the includes were
/// followed) sets again. Pure: the connector reads the files; a parameter is reported once per
/// file, with the file's first value.
#[must_use]
pub fn overrides(main: &IniDoc, others: &[(String, String)]) -> Vec<Override> {
    let mut out = Vec::new();
    for (name, text) in others {
        let doc = parse(text);
        for entry in main.entries() {
            if let Some(there) = doc.entries().iter().find(|e| e.key == entry.key)
                && !out
                    .iter()
                    .any(|o: &Override| o.key == entry.key && &o.file == name)
            {
                out.push(Override {
                    key: entry.key.clone(),
                    file: name.clone(),
                    value: there.value.clone(),
                });
            }
        }
    }
    out
}

/// The words of the detail line under an overridden row (UX 19.2).
#[must_use]
pub fn override_words(o: &Override) -> String {
    format!(
        "{} sets this again ({}). A change in config.g may not be the one that runs.",
        o.file, o.value
    )
}
