//! The header and footer lines of a laser or CNC machine as the Settings tab's Program group
//! shows and edits them (`specs/3q0n-machine-setup-and-jog` slice 3, ADR hg07): the typed text of
//! the two fields, the limits, the warnings under them and the History name of each edit.

use curvyo_library_core::{
    LINE_LENGTH, MAX_CHARS, MAX_LINES, ProgramLines, field_flags, lines_of, text_of,
};
use serde::Serialize;

/// The names a laser's writer fills (ADR hg07).
pub(in crate::session) const LASER_NAMES: &[&str] = &["s_max"];
/// The names a CNC writer fills (ADR hg07).
pub(in crate::session) const CNC_NAMES: &[&str] = &["tool", "rpm"];

/// The Program group of one machine, as the panel draws it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProgramView {
    /// The header lines, one per line break.
    pub header: String,
    /// The footer lines.
    pub footer: String,
    /// The warnings under the header field, in line order.
    pub header_flags: Vec<String>,
    /// The warnings under the footer field.
    pub footer_flags: Vec<String>,
    /// The viewer may edit the fields (an owner, on a machine of their own).
    pub editable: bool,
    /// Why the fields are read-only while the connector holds them: the block of `ux-notes.md`
    /// 2.3, a config of a newer format, or a member (their description for assistive technology).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locked: Option<String>,
}

/// The group of `program` for a family whose writer fills `names`.
pub(in crate::session) fn program_view(
    program: &ProgramLines,
    names: &[&str],
    editable: bool,
    locked: Option<String>,
) -> ProgramView {
    ProgramView {
        header: text_of(&program.header),
        footer: text_of(&program.footer),
        header_flags: field_flags(&program.header, LINE_LENGTH, names),
        footer_flags: field_flags(&program.footer, LINE_LENGTH, names),
        editable: editable && locked.is_none(),
        locked,
    }
}

/// What a Program edit says: the sentence of what was cut off ("At most 50 lines."), if anything.
pub(super) struct ProgramEdit {
    /// The notice of a cut.
    pub(super) notice: Option<String>,
}

/// The edit `key` (`program_header` or `program_footer`) of `program` from the typed `text`;
/// `None` for a key of another field.
pub(super) fn edit_program(
    program: &mut ProgramLines,
    key: &str,
    text: &str,
) -> Option<ProgramEdit> {
    let field = match key {
        "program_header" => &mut program.header,
        "program_footer" => &mut program.footer,
        _ => return None,
    };
    let (lines, cut) = lines_of(text);
    *field = lines;
    Some(ProgramEdit {
        notice: cut.map(|cut| cut.words().to_owned()),
    })
}

/// The History name of a Program edit; `None` for another key.
pub(super) fn step_name(key: &str) -> Option<&'static str> {
    match key {
        "program_header" => Some("Edit header lines"),
        "program_footer" => Some("Edit footer lines"),
        _ => None,
    }
}

/// A typed field held to the limits, as the panel's text area shows it: `{"text", "cut"}` with
/// the sentence under the field when something was cut off.
#[must_use]
pub fn limit_field_json(text: &str) -> String {
    let (lines, cut) = lines_of(text);
    // The text keeps a trailing line break, so the cursor can stand on a new line.
    let mut limited = text_of(&lines);
    if text.ends_with('\n') && lines.len() < MAX_LINES {
        limited.push('\n');
    }
    serde_json::json!({
        "text": limited,
        "cut": cut.map(curvyo_library_core::Cut::words),
        "max_lines": MAX_LINES,
        "max_chars": MAX_CHARS,
    })
    .to_string()
}
