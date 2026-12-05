//! A vCard text to the card's fields: the lenient reader behind a type pick and Import into the form
//! (criterion 24), and the names of the lines it cannot place so none is lost silently.

use curvyo_extension_core::Entry;

use super::vcard::{
    Contact, MAX_ADDRESSES, MAX_EMAILS, MAX_PHONES, MAX_SOCIAL, MAX_WEBSITES, VcardVersion,
    automatic_name, normalised_birthday, unfold,
};

/// The card a text holds and the property names it cannot place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Import {
    /// The fields found.
    pub contact: Contact,
    /// The names of the lines left out: unknown properties, an embedded photo, entries over the cap,
    /// a second value of a property that takes one. Never a value.
    pub not_kept: Vec<String>,
}

/// One content line: its name (group prefix and case dropped), its parameters and its raw value.
struct Line {
    name: String,
    types: Vec<String>,
    value: String,
}

fn parse_line(line: &str) -> Option<Line> {
    // The first colon outside double quotes ends the name and the parameters.
    let mut quoted = false;
    let colon = line.char_indices().find_map(|(at, c)| {
        if c == '"' {
            quoted = !quoted;
        }
        (c == ':' && !quoted).then_some(at)
    })?;
    let (head, value) = (&line[..colon], &line[colon + 1..]);
    let mut pieces = head.split(';');
    let name = pieces.next()?.to_ascii_uppercase();
    let name = name.rsplit('.').next().unwrap_or("").to_owned();
    let mut types = Vec::new();
    for parameter in pieces {
        let (key, text) = parameter.split_once('=').unwrap_or(("TYPE", parameter));
        if key.eq_ignore_ascii_case("TYPE") {
            types.extend(
                text.split(',')
                    .map(|word| word.trim_matches('"').to_ascii_lowercase()),
            );
        }
    }
    Some(Line {
        name,
        types,
        value: value.to_owned(),
    })
}

/// A value split at its unescaped semicolons, each part unescaped.
fn components(value: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut part = String::new();
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('n' | 'N') => part.push('\n'),
                Some(other) => part.push(other),
                None => {}
            },
            ';' => parts.push(std::mem::take(&mut part)),
            other => part.push(other),
        }
    }
    parts.push(part);
    parts
}

pub(crate) fn text_of(value: &str) -> String {
    components(value).join(";")
}

fn kind_of(types: &[String], names: &[(&str, &'static str)]) -> &'static str {
    names
        .iter()
        .find(|(word, _)| types.iter().any(|kind| kind == word))
        .map_or("other", |(_, id)| id)
}

fn entry(kind: Option<&str>, fields: &[(&str, String)]) -> Entry {
    Entry {
        kind: kind.map(str::to_owned),
        fields: fields
            .iter()
            .map(|(key, text)| ((*key).to_owned(), text.clone()))
            .collect(),
    }
}

fn is_http(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

/// The properties that appear once on a card.
const SINGLE: [&str; 9] = [
    "N", "FN", "NICKNAME", "ORG", "TITLE", "ROLE", "NOTE", "BDAY", "PHOTO",
];

/// Puts the property of `found` into `contact` when the form has a place for it: the name, the
/// organisation and the single-valued properties. `formatted` takes `FN`.
fn place_single(contact: &mut Contact, formatted: &mut String, found: &Line) -> bool {
    let value = found.value.as_str();
    match found.name.as_str() {
        "VERSION" => {
            contact.version = if value.trim() == "4.0" {
                VcardVersion::V4
            } else {
                VcardVersion::V3
            };
        }
        "N" => {
            let parts = components(value);
            let part = |at: usize| parts.get(at).cloned().unwrap_or_default();
            (contact.family, contact.given, contact.additional) = (part(0), part(1), part(2));
            (contact.prefix, contact.suffix) = (part(3), part(4));
        }
        "FN" => *formatted = text_of(value),
        "NICKNAME" => contact.nickname = text_of(value),
        "ORG" => {
            let parts = components(value);
            contact.organisation = parts.first().cloned().unwrap_or_default();
            contact.department = parts.get(1).cloned().unwrap_or_default();
        }
        "TITLE" => contact.title = text_of(value),
        "ROLE" => contact.role = text_of(value),
        "NOTE" => contact.note = text_of(value),
        "BDAY" => match normalised_birthday(value) {
            Some(date) => contact.birthday = date,
            None => return false,
        },
        // Only a link is kept; an embedded picture is the "not kept" line.
        "PHOTO" if is_http(value.trim()) => value.trim().clone_into(&mut contact.photo),
        _ => return false,
    }
    true
}

/// Puts a repeated property into its list while the cap allows.
fn place_list(contact: &mut Contact, found: &Line) -> bool {
    let value = found.value.as_str();
    let types = &found.types;
    match found.name.as_str() {
        "TEL" if contact.phones.len() < usize::from(MAX_PHONES) => {
            let kinds = [
                ("cell", "mobile"),
                ("work", "work"),
                ("home", "home"),
                ("fax", "fax"),
            ];
            let kind = kind_of(types, &kinds);
            contact
                .phones
                .push(entry(Some(kind), &[("number", text_of(value))]));
        }
        "EMAIL" if contact.emails.len() < usize::from(MAX_EMAILS) => {
            let kind = kind_of(types, &[("work", "work"), ("home", "home")]);
            contact
                .emails
                .push(entry(Some(kind), &[("address", text_of(value))]));
        }
        "ADR" if contact.addresses.len() < usize::from(MAX_ADDRESSES) => {
            let parts = components(value);
            let part = |at: usize| parts.get(at).cloned().unwrap_or_default();
            let kind = kind_of(types, &[("work", "work"), ("home", "home")]);
            contact.addresses.push(entry(
                Some(kind),
                &[
                    ("pobox", part(0)),
                    ("extended", part(1)),
                    ("street", part(2)),
                    ("city", part(3)),
                    ("region", part(4)),
                    ("postal", part(5)),
                    ("country", part(6)),
                ],
            ));
        }
        "URL" if contact.websites.len() < usize::from(MAX_WEBSITES) => {
            contact
                .websites
                .push(entry(None, &[("url", value.trim().to_owned())]));
        }
        "X-SOCIALPROFILE" if contact.social.len() < usize::from(MAX_SOCIAL) => {
            let kind = types
                .iter()
                .find_map(|kind| {
                    super::social::PLATFORMS
                        .iter()
                        .find(|platform| platform.id == kind)
                        .map(|platform| platform.id)
                })
                .unwrap_or("other");
            contact
                .social
                .push(entry(Some(kind), &[("profile", value.trim().to_owned())]));
        }
        _ => return false,
    }
    true
}

/// The card `payload` holds, `None` when it is no vCard.
#[must_use]
pub fn import(payload: &str) -> Option<Import> {
    let unfolded = unfold(payload);
    let mut lines = unfolded
        .split('\n')
        .map(|line| line.trim_end_matches('\r'))
        .filter(|line| !line.is_empty());
    if !lines.next()?.trim().eq_ignore_ascii_case("BEGIN:VCARD") {
        return None;
    }
    let mut contact = Contact::empty();
    let mut formatted = String::new();
    let mut not_kept = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for line in lines {
        let Some(found) = parse_line(line) else {
            not_kept.push("?".to_owned());
            continue;
        };
        let name = found.name.as_str();
        if matches!(name, "END" | "BEGIN") {
            continue;
        }
        if SINGLE.contains(&name) {
            if seen.iter().any(|known| known == name) {
                not_kept.push(name.to_owned());
                continue;
            }
            seen.push(name.to_owned());
        }
        if !place_single(&mut contact, &mut formatted, &found) && !place_list(&mut contact, &found)
        {
            not_kept.push(name.to_owned());
        }
    }
    // The formatted name is a setting only when it is not the one the form would derive.
    if formatted != automatic_name(&contact) {
        contact.formatted = formatted;
    }
    Some(Import { contact, not_kept })
}
