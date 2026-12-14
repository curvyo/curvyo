//! The free header and footer lines of a laser or CNC machine profile, the warnings about them
//! and the closed list of names a writer fills (ADR hg07).

/// At most this many lines in a header or a footer.
pub const MAX_LINES: usize = 50;
/// At most this many characters in a line.
pub const MAX_CHARS: usize = 255;
/// The line length of the G-code dialects Curvyo writes (the controller's receive buffer).
pub const LINE_LENGTH: usize = 79;
/// The modal changes that break the moves Curvyo writes after them.
const MODAL: [&str; 5] = ["G20", "G91", "G18", "G19", "G93"];

/// The lines a job file starts and ends with, one entry per line, written as typed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProgramLines {
    /// After the dialect's start-up lines, before the first spindle or laser word.
    pub header: Vec<String>,
    /// After the last move and the spindle or laser off, before the program end word.
    pub footer: Vec<String>,
}

impl ProgramLines {
    /// Neither a header line nor a footer line.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.header.is_empty() && self.footer.is_empty()
    }
}

/// A warning about one line; the line is written as typed all the same.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineFlag {
    /// A character outside printable ASCII: the connector refuses such a job.
    NotAscii,
    /// Longer than the dialect's line length.
    TooLong {
        /// The dialect's line length.
        max: usize,
    },
    /// A `{name}` that is not on the family's list.
    UnknownName(String),
    /// A word that changes how the moves after it are read.
    ModalChange(&'static str),
    /// A `$` line: a command or a setting of the controller itself.
    ControllerCommand,
    /// `!`, `~` or `?` outside a comment: the controller acts on it at once.
    RealtimeCharacter,
}

impl LineFlag {
    /// The sentence under the field for line number `number` (from 1).
    #[must_use]
    pub fn words(&self, number: usize) -> String {
        match self {
            Self::NotAscii => format!(
                "Line {number} has a character outside printable ASCII. The connector refuses such a job."
            ),
            Self::TooLong { max } => format!("Line {number} is longer than {max} characters."),
            Self::UnknownName(name) => {
                format!("Line {number}: {{{name}}} is not a value Curvyo fills.")
            }
            Self::ModalChange(word) => format!(
                "Line {number} holds {word}, which changes how the moves after it are read."
            ),
            Self::ControllerCommand => format!(
                "Line {number} is a controller command. The connector refuses a job that changes a setting or unlocks; any other command runs as typed."
            ),
            Self::RealtimeCharacter => format!(
                "Line {number} holds '!', '~' or '?', which act at once on the controller. The connector refuses such a job."
            ),
        }
    }
}

/// The `{name}`s of `line`, in order, without the braces (an unclosed brace names nothing).
fn names_in(line: &str) -> Vec<&str> {
    let mut names = Vec::new();
    let mut rest = line;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else { break };
        // A brace pair that holds another brace is not a name.
        if after[..close].contains('{') {
            rest = &rest[open + 1..];
            continue;
        }
        names.push(&after[..close]);
        rest = &after[close + 1..];
    }
    names
}

/// `line` the way GRBL reads it: every `( ... )` comment (an unclosed one to the end) and
/// everything after `;` removed, spaces and tabs dropped, upper case.
fn controller_text(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_paren = false;
    for c in line.chars() {
        if in_paren {
            in_paren = c != ')';
            continue;
        }
        match c {
            '(' => in_paren = true,
            ';' => break,
            c if c.is_whitespace() => {}
            c => out.push(c.to_ascii_uppercase()),
        }
    }
    out
}

/// The modal word `code` (see [`controller_text`]) holds, if any: `G20`, `G91`, `G18`, `G19` or
/// `G93`, found among all its words wherever it stands (`G0G91`, `N10G91`); `G091` and `G91.0`
/// are `G91`, `G91.1` and `G910` are other words, a letter without a number ends the reading (the controller refuses such a line).
fn modal_change(code: &str) -> Option<&'static str> {
    if code.starts_with('$') {
        return None;
    }
    let mut rest = code;
    while let Some(at) = rest.find(|c: char| c.is_ascii_alphabetic()) {
        let letter = rest.as_bytes()[at];
        let after = &rest[at + 1..];
        let end = after
            .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '+' | '-')))
            .unwrap_or(after.len());
        rest = &after[end..];
        // A letter without a number is no word: the controller refuses the line (`MG91`).
        let Ok(value) = after[..end].parse::<f64>() else {
            return None;
        };
        if letter != b'G' {
            continue;
        }
        for word in MODAL {
            let wanted: f64 = word[1..].parse().unwrap_or(f64::NAN);
            if (value - wanted).abs() < 1e-9 {
                return Some(word);
            }
        }
    }
    None
}

/// The warnings of `line` against the dialect's `max_line` and the family's `names`; none for a
/// clean line. Warnings only: Curvyo writes every line as typed.
#[must_use]
pub fn flags(line: &str, max_line: usize, names: &[&str]) -> Vec<LineFlag> {
    let mut out = Vec::new();
    if !line.chars().all(|c| c == ' ' || c.is_ascii_graphic()) {
        out.push(LineFlag::NotAscii);
    }
    if line.chars().count() > max_line {
        out.push(LineFlag::TooLong { max: max_line });
    }
    for name in names_in(line) {
        let known = names.contains(&name);
        let flag = LineFlag::UnknownName(name.to_owned());
        if !known && !out.contains(&flag) {
            out.push(flag);
        }
    }
    let code = controller_text(line);
    if let Some(word) = modal_change(&code) {
        out.push(LineFlag::ModalChange(word));
    }
    if code.starts_with('$') {
        out.push(LineFlag::ControllerCommand);
    }
    if code.contains(['!', '~', '?']) {
        out.push(LineFlag::RealtimeCharacter);
    }
    out
}

/// The sentences for every line of a field, in line order.
#[must_use]
pub fn field_flags(lines: &[String], max_line: usize, names: &[&str]) -> Vec<String> {
    lines
        .iter()
        .enumerate()
        .flat_map(|(at, line)| {
            flags(line, max_line, names)
                .into_iter()
                .map(move |flag| flag.words(at + 1))
        })
        .collect()
}

/// `line` with each `{name}` of `values` replaced by its value; any other text, an unknown
/// `{name}` included, stays as typed (no template language).
#[must_use]
pub fn fill(line: &str, values: &[(&str, String)]) -> String {
    let mut out = line.to_owned();
    for (name, value) in values {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

/// What was cut off a typed field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cut {
    /// More than [`MAX_LINES`] lines.
    Lines,
    /// A line of more than [`MAX_CHARS`] characters.
    Chars,
}

impl Cut {
    /// The sentence under the field.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Lines => "At most 50 lines.",
            Self::Chars => "At most 255 characters per line.",
        }
    }
}

/// The lines of a typed field: one per line break, trailing empty lines dropped, what does not fit
/// the limits cut off (and said so).
#[must_use]
pub fn lines_of(text: &str) -> (Vec<String>, Option<Cut>) {
    let mut lines: Vec<String> = text
        .replace("\r\n", "\n")
        .split('\n')
        .map(str::to_owned)
        .collect();
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    let mut cut = None;
    if lines.len() > MAX_LINES {
        lines.truncate(MAX_LINES);
        cut = Some(Cut::Lines);
    }
    for line in &mut lines {
        if line.chars().count() > MAX_CHARS {
            *line = line.chars().take(MAX_CHARS).collect();
            cut = Some(Cut::Chars);
        }
    }
    (lines, cut)
}

/// `lines` held to the limits: the first [`MAX_LINES`] lines, each cut to [`MAX_CHARS`] characters
/// (a stored list that is too long reads what fits).
#[must_use]
pub fn limited(mut lines: Vec<String>) -> Vec<String> {
    lines.truncate(MAX_LINES);
    for line in &mut lines {
        if line.chars().count() > MAX_CHARS {
            *line = line.chars().take(MAX_CHARS).collect();
        }
    }
    lines
}

/// The text of a field for `lines`.
#[must_use]
pub fn text_of(lines: &[String]) -> String {
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: &[&str] = &["tool", "rpm"];

    #[test]
    fn a_clean_line_has_no_flag_and_each_problem_has_its_own() {
        assert_eq!(flags("G54", LINE_LENGTH, NAMES), vec![]);
        assert_eq!(
            flags("M3 S{rpm} (spindle {tool})", LINE_LENGTH, NAMES),
            vec![]
        );
        assert_eq!(
            flags("G1 \u{e9}", LINE_LENGTH, NAMES),
            vec![LineFlag::NotAscii]
        );
        assert_eq!(
            flags(&"G".repeat(80), LINE_LENGTH, NAMES),
            vec![LineFlag::TooLong { max: 79 }]
        );
        assert_eq!(
            flags("M3 S{feed} {feed}", LINE_LENGTH, NAMES),
            vec![LineFlag::UnknownName("feed".into())]
        );
        for word in ["G20", "G91", "G18", "G19", "G93"] {
            assert_eq!(
                flags(&format!("{word} X1"), LINE_LENGTH, NAMES),
                vec![LineFlag::ModalChange(word)]
            );
        }
        assert_eq!(
            flags("g091", LINE_LENGTH, NAMES),
            vec![LineFlag::ModalChange("G91")]
        );
    }

    #[test]
    fn a_modal_word_needs_to_be_a_whole_word_outside_a_comment() {
        for line in ["G91.1", "G200", "; G91", "(G20 inches)", "G9", "G"] {
            assert!(flags(line, LINE_LENGTH, NAMES).is_empty(), "{line}");
        }
    }

    #[test]
    fn a_modal_word_is_found_the_way_the_controller_reads_the_line() {
        for line in [
            "G0G91",
            "N10G91",
            "G1X1G20",
            "G 91",
            "(setup) G91",
            "(a)(b)G20 X1",
            "G0 (x) G91",
            "G091",
            "G91.0",
            "g 9 1",
            "G0 G93",
        ] {
            assert!(
                flags(line, LINE_LENGTH, NAMES)
                    .iter()
                    .any(|f| matches!(f, LineFlag::ModalChange(_))),
                "{line}"
            );
        }
        for line in [
            "G910",
            "G2",
            "G200",
            "G91.1",
            "(G91)",
            "(a) (G20) X1",
            "G0 ; G91",
            "$G91",
        ] {
            assert!(
                !flags(line, LINE_LENGTH, NAMES)
                    .iter()
                    .any(|f| matches!(f, LineFlag::ModalChange(_))),
                "{line}"
            );
        }
    }

    #[test]
    fn controller_commands_and_realtime_characters_are_flagged() {
        for line in ["$110=9999", "$X", "$H", "$RST=*", " $ 110=1", "(c) $X"] {
            assert!(
                flags(line, LINE_LENGTH, NAMES).contains(&LineFlag::ControllerCommand),
                "{line}"
            );
        }
        for line in ["!", "G1 X1 ~", "?", "G0 X1 (ok) !"] {
            assert!(
                flags(line, LINE_LENGTH, NAMES).contains(&LineFlag::RealtimeCharacter),
                "{line}"
            );
        }
        for line in [
            "G1 X1 $X",
            "(!) G1",
            "(?)",
            "; ~",
            "G1 (a $X)",
            "(hello) G54",
        ] {
            let f = flags(line, LINE_LENGTH, NAMES);
            assert!(!f.contains(&LineFlag::ControllerCommand), "{line}");
            assert!(!f.contains(&LineFlag::RealtimeCharacter), "{line}");
        }
    }

    #[test]
    fn the_sentences_name_the_line() {
        assert_eq!(
            LineFlag::TooLong { max: 79 }.words(2),
            "Line 2 is longer than 79 characters."
        );
        assert_eq!(
            LineFlag::UnknownName("feed".into()).words(1),
            "Line 1: {feed} is not a value Curvyo fills."
        );
        assert_eq!(
            LineFlag::ModalChange("G91").words(4),
            "Line 4 holds G91, which changes how the moves after it are read."
        );
    }

    #[test]
    fn fill_replaces_only_the_listed_names() {
        let values = [("s_max", "1000".to_owned())];
        assert_eq!(fill("M3 S{s_max} {x}", &values), "M3 S1000 {x}");
        assert_eq!(fill("{s_max}{s_max}", &values), "10001000");
    }

    #[test]
    fn a_typed_field_is_cut_at_the_limits() {
        assert_eq!(lines_of("a\nb\n\n").0, vec!["a", "b"]);
        assert_eq!(lines_of("").0, Vec::<String>::new());
        let many = vec!["x"; 51].join("\n");
        let (lines, cut) = lines_of(&many);
        assert_eq!((lines.len(), cut), (50, Some(Cut::Lines)));
        let (lines, cut) = lines_of(&"y".repeat(300));
        assert_eq!((lines[0].chars().count(), cut), (255, Some(Cut::Chars)));
    }
}
