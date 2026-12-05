//! The URI payloads of the five types: percent-encoding, a web address, `tel:`, `mailto:` and `sms:`.
//!
//! Sources, as read for slice 1 of `specs/0170-qr-studio`: RFC 3986 (URI syntax, percent-encoding),
//! RFC 3966 (`tel:`), RFC 6068 (`mailto:`, the `cc`, `bcc`, `subject` and `body` header fields, `%0D%0A`
//! for a line break) and RFC 5724 (`sms:`, the `body` field); the texts were not re-fetched for this
//! build (the architect re-checks them before the ADR is Accepted). Everything is text: no float, no
//! clock, no I/O.

use super::punycode::host_to_ascii;
use super::{Built, FieldProblem, Payload};

/// The schemes whose `scheme:` is read as a scheme even without `//` after it.
const KNOWN_SCHEMES: [&str; 11] = [
    "http",
    "https",
    "mailto",
    "tel",
    "sms",
    "geo",
    "ftp",
    "javascript",
    "data",
    "vbscript",
    "file",
];
/// The schemes a scanner may run or open directly (criterion 3).
const SCRIPT_SCHEMES: [&str; 4] = ["javascript", "data", "vbscript", "file"];
/// The schemes that need a host.
const WEB_SCHEMES: [&str; 3] = ["http", "https", "ftp"];
/// The characters of a web address kept as typed besides the unreserved ones.
const KEEP_URL: &str = ":/?#[]@!$&'()*+,;=%";
/// The digits of a percent escape, upper case.
const HEX: [char; 16] = [
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'A', 'B', 'C', 'D', 'E', 'F',
];
/// The characters of a mailbox kept as typed.
const KEEP_MAILBOX: &str = "@!$'*+=";

/// `text` with every byte outside the unreserved set (RFC 3986) and `keep` written as `%XX`.
#[must_use]
pub fn percent_encode(text: &str, keep: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        let plain = byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'.' | b'_' | b'~')
            || (byte.is_ascii() && keep.as_bytes().contains(&byte));
        if plain {
            out.push(char::from(byte));
        } else {
            out.push('%');
            out.push(HEX[usize::from(byte >> 4)]);
            out.push(HEX[usize::from(byte & 15)]);
        }
    }
    out
}

/// `text` with every `%XX` read as a byte; an incomplete escape stays as typed and a result that
/// is no UTF-8 is read lossily (a reader's leniency; the exact reader compares bytes after).
#[must_use]
pub fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = |byte: u8| char::from(byte).to_digit(16);
        if bytes[at] == b'%'
            && at + 2 < bytes.len()
            && let (Some(high), Some(low)) = (hex(bytes[at + 1]), hex(bytes[at + 2]))
        {
            out.push(u8::try_from(high * 16 + low).unwrap_or(b'?'));
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A line break as the payload carries it: every CR, LF or CRLF as one LF.
#[must_use]
pub fn lf(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// A line break as a mail header carries it: `%0D%0A`.
fn crlf(text: &str) -> String {
    lf(text).replace('\n', "\r\n")
}

/// The scheme and the rest of `text` when it starts with a scheme: `example.com:8080` and
/// `localhost:3000` are a host and a port.
#[must_use]
pub fn split_scheme(text: &str) -> Option<(&str, &str)> {
    let (scheme, rest) = text.split_once(':')?;
    let mut chars = scheme.chars();
    let first = chars.next()?;
    if !first.is_ascii_alphabetic()
        || !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    {
        return None;
    }
    let known = KNOWN_SCHEMES.contains(&scheme.to_ascii_lowercase().as_str());
    let host_and_port =
        scheme.contains('.') || rest.is_empty() || rest.starts_with(|c: char| c.is_ascii_digit());
    (known || rest.starts_with("//") || !host_and_port).then_some((scheme, rest))
}

/// The host and the `:port` of `host_port` (an IPv6 literal keeps its brackets).
fn split_port(host_port: &str) -> (&str, &str) {
    if host_port.starts_with('[') {
        return host_port
            .find(']')
            .map_or((host_port, ""), |end| host_port.split_at(end + 1));
    }
    match host_port.rfind(':') {
        Some(at) if host_port[at + 1..].chars().all(|c| c.is_ascii_digit()) => {
            host_port.split_at(at)
        }
        _ => (host_port, ""),
    }
}

/// A web address (criterion 3): an absolute URI with a scheme; spaces and non-ASCII path and query
/// bytes percent-encoded, a non-ASCII host as Punycode; scripts, plain `http` and credentials are
/// notes. Surrounding spaces are not part of the address.
pub(crate) fn url(key: &'static str, address: &str) -> Built {
    let address = address.trim();
    let fail = |id| Err(vec![FieldProblem::new(key, id)]);
    if address.is_empty() {
        return fail("url_empty");
    }
    let Some((scheme, rest)) = split_scheme(address) else {
        return fail("url_no_scheme");
    };
    let scheme = scheme.to_ascii_lowercase();
    let mut notes = Vec::new();
    if SCRIPT_SCHEMES.contains(&scheme.as_str()) {
        notes.push(FieldProblem::new(key, "url_script_scheme"));
    }
    if scheme == "http" {
        notes.push(FieldProblem::new(key, "url_http"));
    }
    let mut text = format!("{scheme}:");
    if let Some(after) = rest.strip_prefix("//") {
        let end = after.find(['/', '?', '#']).unwrap_or(after.len());
        let (authority, tail) = after.split_at(end);
        let (userinfo, host_port) = match authority.rsplit_once('@') {
            Some((userinfo, host_port)) => (Some(userinfo), host_port),
            None => (None, authority),
        };
        let (host, port) = split_port(host_port);
        if host.is_empty() && WEB_SCHEMES.contains(&scheme.as_str()) {
            return fail("url_incomplete");
        }
        let Some(host) = host_to_ascii(host) else {
            return fail("url_host");
        };
        text.push_str("//");
        if let Some(userinfo) = userinfo {
            notes.push(FieldProblem::new(key, "url_credentials"));
            text.push_str(&percent_encode(userinfo, ":!$&'()*+,;=%"));
            text.push('@');
        }
        text.push_str(&percent_encode(&host, "[]:!$&'()*+,;=%"));
        text.push_str(port);
        text.push_str(&percent_encode(tail, KEEP_URL));
    } else {
        text.push_str(&percent_encode(rest, KEEP_URL));
    }
    Ok(Payload { text, notes })
}

/// A phone number cleaned for `tel:` and `sms:` (criterion 4): spaces, dashes, dots, slashes and
/// brackets removed, a leading `+` kept, digits, `*` and `#` otherwise; the notes are the length
/// and the missing country code.
fn clean_number(
    key: &'static str,
    raw: &str,
) -> Result<(String, Vec<FieldProblem>), Vec<FieldProblem>> {
    let raw = raw.trim();
    let fail = |id| Err(vec![FieldProblem::new(key, id)]);
    if raw.is_empty() {
        return fail("phone_empty");
    }
    let mut cleaned = String::new();
    for (at, c) in raw.chars().enumerate() {
        match c {
            '+' if at == 0 => cleaned.push(c),
            '0'..='9' | '*' | '#' => cleaned.push(c),
            c if c.is_whitespace() || matches!(c, '-' | '.' | '(' | ')' | '/') => {}
            _ => return fail("phone_invalid_char"),
        }
    }
    let digits = cleaned.chars().filter(char::is_ascii_digit).count();
    if digits == 0 {
        return fail("phone_no_digits");
    }
    let mut notes = Vec::new();
    if !(3..=20).contains(&digits) {
        notes.push(FieldProblem::new(key, "phone_length"));
    }
    if !cleaned.starts_with(['+', '*', '#']) {
        notes.push(FieldProblem::new(key, "phone_no_country"));
    }
    Ok((cleaned, notes))
}

/// `tel:` and the number (criterion 4).
pub(crate) fn phone(key: &'static str, number: &str) -> Built {
    let (cleaned, notes) = clean_number(key, number)?;
    Ok(Payload {
        text: format!("tel:{cleaned}"),
        notes,
    })
}

/// `sms:<number>` and `?body=<message>` (criterion 6); a message over 160 characters is an info.
pub(crate) fn sms(
    number_key: &'static str,
    message_key: &'static str,
    number: &str,
    message: &str,
) -> Built {
    let (cleaned, mut notes) = clean_number(number_key, number)?;
    let mut text = format!("sms:{cleaned}");
    if !message.is_empty() {
        text.push_str("?body=");
        text.push_str(&percent_encode(&lf(message), ""));
        if message.chars().count() > 160 {
            notes.push(FieldProblem::new(message_key, "sms_long"));
        }
    }
    Ok(Payload { text, notes })
}

/// Whether `address` has one `@`, a local part, a dotted domain and no space (a syntactic check).
pub(crate) fn is_address(address: &str) -> bool {
    let Some((local, domain)) = address.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !domain.contains('@')
        && domain.contains('.')
        && domain.split('.').all(|label| !label.is_empty())
        && !address.chars().any(char::is_whitespace)
}

/// The addresses of a comma separated list, trimmed, empty items dropped.
fn addresses(list: &str) -> Vec<&str> {
    list.split(',')
        .map(str::trim)
        .filter(|address| !address.is_empty())
        .collect()
}

/// The list as it goes into `mailto:`: each mailbox percent-encoded, a non-ASCII domain Punycode.
fn mailboxes(list: &str, key: &'static str, notes: &mut Vec<FieldProblem>) -> String {
    let mut out = Vec::new();
    for (at, address) in addresses(list).into_iter().enumerate() {
        if !is_address(address) {
            let entry = u32::try_from(at + 1).unwrap_or(u32::MAX);
            notes.push(FieldProblem::new(key, "email_address").with_entry(entry));
        }
        let encoded = match address.rsplit_once('@') {
            Some((local, domain)) => format!(
                "{}@{}",
                percent_encode(local, KEEP_MAILBOX),
                percent_encode(
                    &host_to_ascii(domain).unwrap_or_else(|| domain.to_owned()),
                    ""
                )
            ),
            None => percent_encode(address, KEEP_MAILBOX),
        };
        out.push(encoded);
    }
    out.join(",")
}

/// The fields of an email (criterion 5).
pub(crate) struct Mail<'a> {
    pub to: &'a str,
    pub cc: &'a str,
    pub bcc: &'a str,
    pub subject: &'a str,
    pub body: &'a str,
}

/// `mailto:` with the addresses, then `cc`, `bcc`, `subject` and `body` for the filled fields.
pub(crate) fn email(mail: &Mail<'_>) -> Built {
    let nothing = [mail.to, mail.cc, mail.bcc]
        .iter()
        .all(|list| addresses(list).is_empty())
        && [mail.subject, mail.body]
            .iter()
            .all(|field| field.trim().is_empty());
    if nothing {
        return Err(vec![FieldProblem::new("email_to", "email_empty")]);
    }
    let mut notes = Vec::new();
    let mut text = format!("mailto:{}", mailboxes(mail.to, "email_to", &mut notes));
    let mut fields = Vec::new();
    let cc = mailboxes(mail.cc, "email_cc", &mut notes);
    if !cc.is_empty() {
        fields.push(format!("cc={cc}"));
    }
    let bcc = mailboxes(mail.bcc, "email_bcc", &mut notes);
    if !bcc.is_empty() {
        fields.push(format!("bcc={bcc}"));
    }
    if !mail.subject.is_empty() {
        fields.push(format!("subject={}", percent_encode(&lf(mail.subject), "")));
    }
    if !mail.body.is_empty() {
        fields.push(format!("body={}", percent_encode(&crlf(mail.body), "")));
    }
    if !fields.is_empty() {
        text.push('?');
        text.push_str(&fields.join("&"));
    }
    Ok(Payload { text, notes })
}
