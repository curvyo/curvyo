//! A test-only vCard parser, written apart from the one the crate ships: it unfolds, splits and
//! unescapes a card into properties so a test can compare the decoded text with the entered fields.

/// One content line of a card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Property {
    /// The upper-case name.
    pub name: String,
    /// The parameters as written (`TYPE=CELL`).
    pub params: Vec<String>,
    /// The raw value, escapes not undone.
    pub raw: String,
}

impl Property {
    /// The value split at its unescaped `;` with each part unescaped.
    pub fn parts(&self) -> Vec<String> {
        let mut parts = vec![String::new()];
        let mut chars = self.raw.chars();
        while let Some(c) = chars.next() {
            let last = parts.len() - 1;
            match c {
                '\\' => match chars.next() {
                    Some('n') => parts[last].push('\n'),
                    Some(other) => parts[last].push(other),
                    None => {}
                },
                ';' => parts.push(String::new()),
                other => parts[last].push(other),
            }
        }
        parts
    }

    /// The whole value unescaped, structure ignored.
    pub fn text(&self) -> String {
        self.parts().join(";")
    }
}

/// The properties of a card between `BEGIN:VCARD` and `END:VCARD`; every physical line must be
/// at most 75 octets (the unfold is checked against that too).
pub fn parse(text: &str) -> Vec<Property> {
    assert!(text.ends_with("\r\n"), "a card ends with a line break");
    for physical in text.split("\r\n") {
        assert!(
            physical.len() <= 75,
            "{} octets: {physical:?}",
            physical.len()
        );
    }
    let mut logical: Vec<String> = Vec::new();
    for physical in text.split("\r\n").filter(|line| !line.is_empty()) {
        match physical.strip_prefix(' ') {
            Some(rest) => logical.last_mut().expect("a first line").push_str(rest),
            None => logical.push(physical.to_owned()),
        }
    }
    assert_eq!(logical.first().map(String::as_str), Some("BEGIN:VCARD"));
    assert_eq!(logical.last().map(String::as_str), Some("END:VCARD"));
    logical[1..logical.len() - 1]
        .iter()
        .map(|line| {
            let (head, raw) = line.split_once(':').expect("name:value");
            let mut pieces = head.split(';');
            Property {
                name: pieces.next().unwrap().to_ascii_uppercase(),
                params: pieces.map(str::to_owned).collect(),
                raw: raw.to_owned(),
            }
        })
        .collect()
}

/// The properties named `name`.
pub fn all<'a>(card: &'a [Property], name: &str) -> Vec<&'a Property> {
    card.iter().filter(|p| p.name == name).collect()
}
