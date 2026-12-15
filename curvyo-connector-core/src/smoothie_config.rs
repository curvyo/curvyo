//! Smoothieware's `config` file as a pure model (ADR xc9v decision 2): parsing keeps every byte
//! of the text, so a write splices the value text of the changed keys and nothing else.
//!
//! Syntax as the Smoothieware documentation states it (smoothieware.org, "configuring
//! Smoothie": one `key value` pair per line, key and value separated by blanks, `#` starts a
//! comment, on its own line or after the value). Everything from the first `#` on a line is the
//! comment, so a trailing ` # comment` is **not** part of the value: the value's span ends
//! before the blanks that lead to it, a write replaces that span only, and the blanks and the
//! comment stay byte for byte (a longer value moves the comment's column, nothing else). That
//! is a property of `apply_doc` on the text, used for the preview, `export`
//! and the tests. Whether the firmware's own `config-set` keeps comments in the file on its SD
//! card is the firmware's behaviour and **unverified** until issue 58's simulator shows it.
//!
//! Proposals (the documentation does not say): a key outside `[A-Za-z0-9_.-]`, a key without a
//! value and a value over 255 bytes or with a control character have no row; a value with a
//! blank in it is a row to read, never to write (the writer only replaces plain numbers); a key
//! that stands twice is a row to read, never to write; a commented-out key has no row.

use std::ops::Range;

use crate::ini::{IniDoc, IniEntry, lines};
use crate::settings_source::is_smoothie_key;
use crate::settings_table::{SettingKey, SettingText};

/// The key and the value's byte range inside `line`; `None` for a line without a key and a value.
fn split_line(line: &str) -> Option<(&str, Range<usize>)> {
    let body_at = line.len() - line.trim_start().len();
    let rest = &line[body_at..];
    if rest.is_empty() || rest.starts_with('#') {
        return None;
    }
    let key_end = rest.find(char::is_whitespace)?;
    let key = &rest[..key_end];
    if !is_smoothie_key(key) {
        return None;
    }
    let after = &rest[key_end..];
    // The comment starts at the first `#`; the value is what stands before it, without blanks.
    let zone = &after[..after.find('#').unwrap_or(after.len())];
    let value = zone.trim();
    if value.is_empty() {
        return None;
    }
    let from = body_at + key_end + (zone.len() - zone.trim_start().len());
    Some((key, from..from + value.len()))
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
    let mut entries = Vec::new();
    for range in lines(body) {
        let line = &body[range.clone()];
        let Some((key, span)) = split_line(line) else {
            continue;
        };
        let value = &line[span.clone()];
        if SettingText::new(value).is_err() {
            continue;
        }
        let start = bom + range.start;
        entries.push(IniEntry {
            key: SettingKey::of_smoothie(key),
            value: value.to_owned(),
            span: start + span.start..start + span.end,
            hold: None,
        });
    }
    IniDoc::hold_repeats(&mut entries);
    IniDoc::from_parts(entries, Vec::new())
}
