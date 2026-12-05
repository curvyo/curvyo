//! The placeholders of a series' text: `{name}`, `{{` and `}}`, scanned left to right (ADR 0111 decision 4).

/// The longest name of a placeholder, in characters.
pub const MAX_NAME_CHARS: usize = 64;

/// What is wrong with a template text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceholderFault {
    /// A `{` with no `}` after it.
    Unclosed,
    /// A `}` that is not `}}`.
    LoneBrace,
    /// `{}`.
    Empty,
    /// A name that is no built-in and no column.
    Unknown,
    /// `{date}` while no date is entered.
    DateMissing,
}

impl PlaceholderFault {
    /// The stable id of the fault.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Unclosed => "unclosed_placeholder",
            Self::LoneBrace => "lone_brace",
            Self::Empty => "empty_placeholder",
            Self::Unknown => "unknown_placeholder",
            Self::DateMissing => "date_missing",
        }
    }
}

/// A fault with the byte offset of its brace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaceholderProblem {
    /// What is wrong.
    pub fault: PlaceholderFault,
    /// The byte offset of the brace in the text.
    pub offset: usize,
}

/// What a name stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lookup<'a> {
    /// The text to insert, verbatim.
    Value(std::borrow::Cow<'a, str>),
    /// No built-in and no column of this name.
    Unknown,
    /// `{date}` with no date entered.
    DateMissing,
}

/// Whether `text` holds a brace at all (a text without one is unchanged and needs no scan).
#[must_use]
pub fn has_braces(text: &str) -> bool {
    text.contains(['{', '}'])
}

/// `template` with every placeholder replaced; the first problem otherwise.
///
/// # Errors
/// The first [`PlaceholderProblem`] from left to right.
pub fn render<'a>(
    template: &str,
    resolve: &mut dyn FnMut(&str) -> Lookup<'a>,
) -> Result<String, PlaceholderProblem> {
    let mut out = String::with_capacity(template.len());
    let bytes = template.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        let next = template[at..]
            .find(['{', '}'])
            .map_or(bytes.len(), |n| at + n);
        out.push_str(&template[at..next]);
        if next >= bytes.len() {
            break;
        }
        let problem = |fault| PlaceholderProblem {
            fault,
            offset: next,
        };
        if bytes[next] == b'}' {
            if bytes.get(next + 1) == Some(&b'}') {
                out.push('}');
                at = next + 2;
                continue;
            }
            return Err(problem(PlaceholderFault::LoneBrace));
        }
        if bytes.get(next + 1) == Some(&b'{') {
            out.push('{');
            at = next + 2;
            continue;
        }
        let name_start = next + 1;
        let Some(close) = template[name_start..].find(['{', '}']) else {
            return Err(problem(PlaceholderFault::Unclosed));
        };
        let end = name_start + close;
        if bytes[end] == b'{' {
            return Err(problem(PlaceholderFault::Unclosed));
        }
        let name = &template[name_start..end];
        if name.is_empty() {
            return Err(problem(PlaceholderFault::Empty));
        }
        if name.chars().count() > MAX_NAME_CHARS || name.chars().any(char::is_control) {
            return Err(problem(PlaceholderFault::Unknown));
        }
        match resolve(name) {
            Lookup::Value(value) => out.push_str(&value),
            Lookup::Unknown => return Err(problem(PlaceholderFault::Unknown)),
            Lookup::DateMissing => return Err(problem(PlaceholderFault::DateMissing)),
        }
        at = end + 1;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lookup(name: &str) -> Lookup<'static> {
        match name {
            "serial" => Lookup::Value("7".into()),
            "product" => Lookup::Value("Lamp {x}".into()),
            "date" => Lookup::DateMissing,
            _ => Lookup::Unknown,
        }
    }

    fn ok(text: &str) -> String {
        render(text, &mut lookup).unwrap()
    }

    fn fault(text: &str) -> (PlaceholderFault, usize) {
        let p = render(text, &mut lookup).unwrap_err();
        (p.fault, p.offset)
    }

    #[test]
    fn grammar() {
        assert_eq!(ok("plain"), "plain");
        assert_eq!(ok("SN-{serial}!"), "SN-7!");
        assert_eq!(ok("{{serial}}"), "{serial}");
        assert_eq!(ok("{{{serial}}}"), "{7}");
        assert_eq!(ok("a}}b{{c"), "a}b{c");
        assert_eq!(ok("{product}"), "Lamp {x}", "a cell is inserted verbatim");
        assert_eq!(ok("äö {serial} €"), "äö 7 €");
    }

    #[test]
    fn faults_with_offsets() {
        assert_eq!(fault("ab{serial"), (PlaceholderFault::Unclosed, 2));
        assert_eq!(fault("{a{serial}"), (PlaceholderFault::Unclosed, 0));
        assert_eq!(fault("x}"), (PlaceholderFault::LoneBrace, 1));
        assert_eq!(fault("{}"), (PlaceholderFault::Empty, 0));
        assert_eq!(fault("ä {nope}"), (PlaceholderFault::Unknown, 3));
        assert_eq!(fault("{Serial}"), (PlaceholderFault::Unknown, 0));
        assert_eq!(fault("{date:%Y}"), (PlaceholderFault::Unknown, 0));
        assert_eq!(fault("{date}"), (PlaceholderFault::DateMissing, 0));
        assert_eq!(
            fault(&format!("{{{}}}", "a".repeat(65))),
            (PlaceholderFault::Unknown, 0)
        );
    }
}
