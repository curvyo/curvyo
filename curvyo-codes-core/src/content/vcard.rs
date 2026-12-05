//! The Contact payload: a vCard 3.0 or 4.0, built from the card's fields.
//!
//! Sources, as read for slice 2 of `specs/0170-qr-studio`: RFC 2426 (vCard 3.0), RFC 6350 (vCard 4.0,
//! section 3.2 folding "to a maximum width of 75 octets, excluding the line break", section 6.4.1 the
//! `TEL` types, section 4.3 dates). RFC 6350 section 4.3 allows only the ISO 8601 **basic** date
//! (`19800517`, year-less `--0517`) and says `YYYY-MM-DD` is disallowed, so a 4.0 card writes the
//! basic form while a 3.0 card writes `YYYY-MM-DD`; this deviates from the letter of criterion 19
//! (**Proposal**, one function: [`birthday_line`]). RFC 2426 makes `N` and `FN` mandatory, so a 3.0
//! card with no name part still writes `N:;;;;` (**Proposal**; criterion 17 leaves empty properties
//! out). The first entry of a part with two or more is marked preferred (`TYPE=...,PREF` in 3.0,
//! `PREF=1` in 4.0, criterion 16). A card ends with a line break after `END:VCARD` (RFC 6350 section
//! 6.1 ABNF). The texts of 2426 were not re-fetched.
//!
//! Text values are escaped (`\\`, `\,`, `\;`, line break `\n`); `URL`, `PHOTO` and the profile links are
//! URI values and are written as typed, only whitespace and control characters being percent-encoded.
//! A line over 75 octets is folded with CRLF and one space, never inside a UTF-8 character.

use std::fmt::Write;

use curvyo_extension_core::{ChoiceOption, Entry};

use super::social::profile_url;
use super::{Built, FieldProblem, Payload};

/// The vCard version (Frage 504 A: 3.0 default, 4.0 selectable).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VcardVersion {
    /// vCard 3.0 (RFC 2426).
    V3,
    /// vCard 4.0 (RFC 6350).
    V4,
}

impl VcardVersion {
    /// Both versions, the default first.
    pub const ALL: [Self; 2] = [Self::V3, Self::V4];

    /// The stored id.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::V3 => "v3",
            Self::V4 => "v4",
        }
    }

    /// The version a stored id names; an unknown id reads as 3.0.
    #[must_use]
    pub fn from_id(id: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|version| version.id() == id)
            .unwrap_or(Self::V3)
    }

    const fn number(self) -> &'static str {
        match self {
            Self::V3 => "3.0",
            Self::V4 => "4.0",
        }
    }
}

/// The caps of the repeated parts (criterion 16: a **Proposal** to keep a code readable).
pub const MAX_PHONES: u8 = 8;
/// The most emails.
pub const MAX_EMAILS: u8 = 8;
/// The most addresses.
pub const MAX_ADDRESSES: u8 = 4;
/// The most websites.
pub const MAX_WEBSITES: u8 = 4;
/// The most social profiles.
pub const MAX_SOCIAL: u8 = 8;

const fn option(id: &'static str, label: &'static str) -> ChoiceOption {
    ChoiceOption {
        id,
        label,
        detail: None,
        group: None,
    }
}

/// The types of a phone entry (criterion 16).
pub(crate) const PHONE_KINDS: &[ChoiceOption] = &[
    option("mobile", "Mobile"),
    option("work", "Work"),
    option("home", "Home"),
    option("fax", "Fax"),
    option("other", "Other"),
];
/// The types of an email or an address entry.
pub(crate) const PLACE_KINDS: &[ChoiceOption] = &[
    option("work", "Work"),
    option("home", "Home"),
    option("other", "Other"),
];

/// The fields of a card, as the maker typed them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contact {
    /// The version written.
    pub version: VcardVersion,
    /// Name prefix ("Dr.").
    pub prefix: String,
    /// Given name.
    pub given: String,
    /// Additional names.
    pub additional: String,
    /// Family name.
    pub family: String,
    /// Name suffix.
    pub suffix: String,
    /// Formatted name; empty means automatic ([`automatic_name`]).
    pub formatted: String,
    /// Nickname.
    pub nickname: String,
    /// Organisation.
    pub organisation: String,
    /// Department (unit).
    pub department: String,
    /// Job title.
    pub title: String,
    /// Role.
    pub role: String,
    /// Phones: kind and `number`.
    pub phones: Vec<Entry>,
    /// Emails: kind and `address`.
    pub emails: Vec<Entry>,
    /// Addresses: kind and `pobox`, `extended`, `street`, `city`, `region`, `postal`, `country`.
    pub addresses: Vec<Entry>,
    /// Websites: `url`.
    pub websites: Vec<Entry>,
    /// Social profiles: platform and `profile`.
    pub social: Vec<Entry>,
    /// Note.
    pub note: String,
    /// Birthday as typed.
    pub birthday: String,
    /// Photo link.
    pub photo: String,
}

impl Contact {
    /// A card with nothing filled in, version 3.0.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            version: VcardVersion::V3,
            prefix: String::new(),
            given: String::new(),
            additional: String::new(),
            family: String::new(),
            suffix: String::new(),
            formatted: String::new(),
            nickname: String::new(),
            organisation: String::new(),
            department: String::new(),
            title: String::new(),
            role: String::new(),
            phones: Vec::new(),
            emails: Vec::new(),
            addresses: Vec::new(),
            websites: Vec::new(),
            social: Vec::new(),
            note: String::new(),
            birthday: String::new(),
            photo: String::new(),
        }
    }
}

/// The formatted name the form derives while "Formatted name" is empty: the name parts in the order
/// "prefix given additional family suffix", else the organisation (criteria 16 and 17).
#[must_use]
pub fn automatic_name(contact: &Contact) -> String {
    let parts: Vec<&str> = [
        &contact.prefix,
        &contact.given,
        &contact.additional,
        &contact.family,
        &contact.suffix,
    ]
    .into_iter()
    .map(|part| part.trim())
    .filter(|part| !part.is_empty())
    .collect();
    if parts.is_empty() {
        contact.organisation.trim().to_owned()
    } else {
        parts.join(" ")
    }
}

/// `text` as a vCard text value: backslash, comma and semicolon escaped, every line break `\n`.
pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.push_str("\\\\"),
            ',' => out.push_str("\\,"),
            ';' => out.push_str("\\;"),
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push_str("\\n");
            }
            '\n' => out.push_str("\\n"),
            other => out.push(other),
        }
    }
    out
}

/// A URI value as written: whitespace and control characters percent-encoded.
pub(crate) fn uri_value(text: &str) -> String {
    text.trim()
        .chars()
        .map(|c| {
            if c.is_whitespace() || c.is_control() {
                let mut buffer = [0; 4];
                let mut out = String::new();
                for byte in c.encode_utf8(&mut buffer).bytes() {
                    let _ = write!(out, "%{byte:02X}");
                }
                out
            } else {
                c.to_string()
            }
        })
        .collect()
}

/// `line` folded at 75 octets: CRLF and one space before each continuation, every physical line
/// (the space included) at most 75 octets, no UTF-8 character cut.
#[must_use]
pub fn fold(line: &str) -> String {
    let mut out = String::with_capacity(line.len() + line.len() / 70 * 3);
    let mut width = 0;
    for c in line.chars() {
        let bytes = c.len_utf8();
        if width + bytes > 75 {
            out.push_str("\r\n ");
            width = 1;
        }
        out.push(c);
        width += bytes;
    }
    out
}

/// A folded text unfolded: every CRLF (or LF) followed by a space or a tab removed.
#[must_use]
pub fn unfold(text: &str) -> String {
    text.replace("\r\n ", "")
        .replace("\r\n\t", "")
        .replace("\n ", "")
        .replace("\n\t", "")
}

/// The type words of an entry in `version`'s case; `None` for Other. The first entry of a part with
/// several is preferred.
fn parameters(kind: Option<&str>, version: VcardVersion, preferred: bool) -> String {
    let word = match (kind, version) {
        (Some("mobile"), VcardVersion::V3) => Some("CELL"),
        (Some("mobile"), VcardVersion::V4) => Some("cell"),
        (Some("work"), VcardVersion::V3) => Some("WORK"),
        (Some("work"), VcardVersion::V4) => Some("work"),
        (Some("home"), VcardVersion::V3) => Some("HOME"),
        (Some("home"), VcardVersion::V4) => Some("home"),
        (Some("fax"), VcardVersion::V3) => Some("FAX"),
        (Some("fax"), VcardVersion::V4) => Some("fax"),
        _ => None,
    };
    match (version, word, preferred) {
        (_, None, false) => String::new(),
        (_, Some(word), false) => format!(";TYPE={word}"),
        (VcardVersion::V3, Some(word), true) => format!(";TYPE={word},PREF"),
        (VcardVersion::V3, None, true) => ";TYPE=PREF".to_owned(),
        (VcardVersion::V4, Some(word), true) => format!(";TYPE={word};PREF=1"),
        (VcardVersion::V4, None, true) => ";PREF=1".to_owned(),
    }
}

/// A date as typed: `(year, month, day)`, the year `None` for `--MM-DD`.
pub(crate) fn date_of(text: &str) -> Option<(Option<u32>, u32, u32)> {
    let text = text.trim();
    let digits = |part: &str| -> Option<u32> {
        (!part.is_empty() && part.len() <= 4 && part.chars().all(|c| c.is_ascii_digit()))
            .then(|| part.parse().ok())
            .flatten()
    };
    let (year, month, day) = if let Some(rest) = text.strip_prefix("--") {
        let rest = rest.replace('-', "");
        if rest.len() != 4 {
            return None;
        }
        (None, digits(&rest[..2])?, digits(&rest[2..])?)
    } else if text.contains('.') {
        let parts: Vec<&str> = text.split('.').collect();
        let [day, month, year] = parts.as_slice() else {
            return None;
        };
        (Some(digits(year)?), digits(month)?, digits(day)?)
    } else {
        let plain = text.replace('-', "");
        if plain.len() != 8 || (text.contains('-') && text.matches('-').count() != 2) {
            return None;
        }
        (
            Some(digits(&plain[..4])?),
            digits(&plain[4..6])?,
            digits(&plain[6..])?,
        )
    };
    let leap = |year: u32| {
        (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
    };
    let longest = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        // A year-less 29 February is a day that exists in some years.
        2 if year.is_none_or(leap) => 29,
        2 => 28,
        _ => return None,
    };
    ((1..=longest).contains(&day) && year.is_none_or(|year| year >= 1))
        .then_some((year, month, day))
}

/// The birthday as the form writes it back at commit (criterion 19, the one field that does not
/// keep what was typed): `YYYY-MM-DD` or `--MM-DD`; `None` for text that is no date.
#[must_use]
pub fn normalised_birthday(text: &str) -> Option<String> {
    date_of(text).map(|(year, month, day)| match year {
        Some(year) => format!("{year:04}-{month:02}-{day:02}"),
        None => format!("--{month:02}-{day:02}"),
    })
}

/// The `BDAY` value of a typed birthday in `version`: the extended form in 3.0, the basic form in
/// 4.0 (RFC 6350 section 4.3).
fn birthday_line(date: (Option<u32>, u32, u32), version: VcardVersion) -> String {
    match (date, version) {
        ((Some(year), month, day), VcardVersion::V3) => {
            format!("BDAY:{year:04}-{month:02}-{day:02}")
        }
        ((Some(year), month, day), VcardVersion::V4) => {
            format!("BDAY:{year:04}{month:02}{day:02}")
        }
        ((None, month, day), _) => format!("BDAY:--{month:02}{day:02}"),
    }
}

fn is_http(text: &str) -> bool {
    let lower = text.trim().to_ascii_lowercase();
    ["http://", "https://"].iter().any(|scheme| {
        lower
            .strip_prefix(scheme)
            .is_some_and(|rest| !rest.is_empty())
    })
}

fn entry_number(at: usize) -> u32 {
    u32::try_from(at + 1).unwrap_or(u32::MAX)
}

/// What the builder collects while it walks the card.
struct Card {
    version: VcardVersion,
    lines: Vec<String>,
    problems: Vec<FieldProblem>,
    notes: Vec<FieldProblem>,
}

impl Card {
    fn text_line(&mut self, name: &str, text: &str) {
        if !text.trim().is_empty() {
            self.lines.push(format!("{name}:{}", escape(text)));
        }
    }

    /// `N`, `FN`, the nickname, the organisation, the title and the role.
    fn name_lines(&mut self, contact: &Contact, formatted: &str) {
        let name_parts = [
            &contact.family,
            &contact.given,
            &contact.additional,
            &contact.prefix,
            &contact.suffix,
        ];
        let named = name_parts.iter().any(|part| !part.trim().is_empty());
        if named || self.version == VcardVersion::V3 {
            let parts: Vec<String> = name_parts.iter().map(|part| escape(part)).collect();
            self.lines.push(format!("N:{}", parts.join(";")));
        }
        if !formatted.is_empty() {
            self.lines.push(format!("FN:{}", escape(formatted)));
        }
        self.text_line("NICKNAME", &contact.nickname);
        if !contact.organisation.trim().is_empty() || !contact.department.trim().is_empty() {
            let mut value = escape(&contact.organisation);
            if !contact.department.trim().is_empty() {
                value = format!("{value};{}", escape(&contact.department));
            }
            self.lines.push(format!("ORG:{value}"));
        }
        self.text_line("TITLE", &contact.title);
        self.text_line("ROLE", &contact.role);
    }

    /// The phones, emails and addresses.
    fn contact_lines(&mut self, contact: &Contact) {
        let version = self.version;
        for (at, entry) in contact.phones.iter().enumerate() {
            let number = entry.text("number").trim();
            if number.is_empty() {
                continue;
            }
            if !number
                .chars()
                .all(|c| c.is_ascii_digit() || matches!(c, '+' | ' ' | '-' | '(' | ')'))
            {
                self.problems.push(
                    FieldProblem::new("contact_phones", "contact_phone_char")
                        .with_entry(entry_number(at)),
                );
            }
            let kind = parameters(
                entry.kind.as_deref(),
                version,
                at == 0 && contact.phones.len() > 1,
            );
            self.lines.push(format!("TEL{kind}:{number}"));
        }
        for (at, entry) in contact.emails.iter().enumerate() {
            let address = entry.text("address").trim();
            if address.is_empty() {
                continue;
            }
            if !super::uri::is_address(address) {
                self.notes.push(
                    FieldProblem::new("contact_emails", "email_address")
                        .with_entry(entry_number(at)),
                );
            }
            let kind = parameters(
                entry
                    .kind
                    .as_deref()
                    .filter(|kind| *kind != "mobile" && *kind != "fax"),
                version,
                at == 0 && contact.emails.len() > 1,
            );
            self.lines.push(format!("EMAIL{kind}:{}", escape(address)));
        }
        for (at, entry) in contact.addresses.iter().enumerate() {
            let keys = [
                "pobox", "extended", "street", "city", "region", "postal", "country",
            ];
            let parts: Vec<String> = keys.iter().map(|key| escape(entry.text(key))).collect();
            if parts.iter().all(String::is_empty) {
                continue;
            }
            let kind = parameters(
                entry.kind.as_deref(),
                version,
                at == 0 && contact.addresses.len() > 1,
            );
            self.lines.push(format!("ADR{kind}:{}", parts.join(";")));
        }
    }

    /// The websites, the note, the birthday, the photo and the social profiles.
    fn other_lines(&mut self, contact: &Contact, date: Option<(Option<u32>, u32, u32)>) {
        for (at, entry) in contact.websites.iter().enumerate() {
            let url = entry.text("url").trim();
            if url.is_empty() {
                continue;
            }
            if !is_http(url) {
                self.notes.push(
                    FieldProblem::new("contact_websites", "contact_website")
                        .with_entry(entry_number(at)),
                );
            }
            self.lines.push(format!("URL:{}", uri_value(url)));
        }
        self.text_line("NOTE", &contact.note);
        if let Some(date) = date {
            self.lines.push(birthday_line(date, self.version));
        }
        let photo = contact.photo.trim();
        if !photo.is_empty() {
            self.lines.push(match self.version {
                VcardVersion::V3 => format!("PHOTO;VALUE=uri:{}", uri_value(photo)),
                VcardVersion::V4 => format!("PHOTO:{}", uri_value(photo)),
            });
        }
        for entry in &contact.social {
            let profile = entry.text("profile").trim();
            if profile.is_empty() {
                continue;
            }
            let kind = entry.kind.as_deref().unwrap_or("other");
            let url = uri_value(&profile_url(kind, profile));
            self.lines.push(if kind == "other" {
                format!("X-SOCIALPROFILE:{url}")
            } else {
                format!("X-SOCIALPROFILE;TYPE={kind}:{url}")
            });
        }
    }
}

/// The vCard of `contact` (criteria 16 to 22).
pub(crate) fn build(contact: &Contact) -> Built {
    let version = contact.version;
    let mut card = Card {
        version,
        lines: vec![
            "BEGIN:VCARD".to_owned(),
            format!("VERSION:{}", version.number()),
        ],
        problems: Vec::new(),
        notes: Vec::new(),
    };
    let formatted = if contact.formatted.trim().is_empty() {
        automatic_name(contact)
    } else {
        contact.formatted.trim().to_owned()
    };
    if formatted.is_empty() {
        card.problems
            .push(FieldProblem::new("contact_given", "contact_empty"));
    }
    let birthday = contact.birthday.trim();
    let date = if birthday.is_empty() {
        None
    } else if let Some(date) = date_of(birthday) {
        if date.0.is_none() && version == VcardVersion::V3 {
            card.problems.push(FieldProblem::new(
                "contact_birthday",
                "contact_birthday_year",
            ));
        }
        Some(date)
    } else {
        card.problems.push(FieldProblem::new(
            "contact_birthday",
            "contact_birthday_invalid",
        ));
        None
    };
    let photo = contact.photo.trim();
    if !photo.is_empty() && !is_http(photo) {
        card.problems
            .push(FieldProblem::new("contact_photo", "contact_photo"));
    }
    card.name_lines(contact, &formatted);
    card.contact_lines(contact);
    card.other_lines(contact, date);
    if !card.problems.is_empty() {
        return Err(card.problems);
    }
    card.lines.push("END:VCARD".to_owned());
    let mut text = card
        .lines
        .iter()
        .map(|line| fold(line))
        .collect::<Vec<_>>()
        .join("\r\n");
    text.push_str("\r\n");
    Ok(Payload {
        text,
        notes: card.notes,
    })
}
