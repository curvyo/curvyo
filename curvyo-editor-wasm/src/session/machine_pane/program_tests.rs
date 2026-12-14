//! `specs/3q0n-machine-setup-and-jog` slice 3, the Program group of the Settings tab: S3-C2
//! (warnings, never refusals), S3-C8 (a member only reads) and that the lines are profile data:
//! not part of Write, Save or the changed count, never locked, shown before any read.
#![allow(clippy::unwrap_used)]

use serde_json::Value;

use super::super::Session;

const OWNER: &str = r#"{"owner":true,"state":"Idle"}"#;
const MEMBER: &str = r#"{"owner":false,"state":"Idle"}"#;

fn session() -> (Session, String) {
    let mut s = Session::new(98_303);
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    let id = s.duplicate_machine("generic-laser", [4; 16], 1).unwrap();
    (s, id)
}

fn program(s: &Session, id: &str, link: &str) -> Value {
    let view: Value = serde_json::from_str(&s.machine_settings_view_json(id, link)).unwrap();
    view["program"].clone()
}

/// S3-C2: a line that is too long, not ASCII, names an unknown `{name}` or holds a modal change
/// has a warning sentence under its field and is kept as typed; a clean line has none.
#[test]
fn s3_c02_flags_are_sentences_under_the_field_and_the_lines_are_kept() {
    let (mut s, id) = session();
    let typed = format!(
        "G54\n{}\nG1 \u{e9}\nM3 S{{feed}} {{s_max}}\nG91 X1",
        "M".repeat(80)
    );
    assert_eq!(
        s.set_machine_value(&id, "program_header", &typed, 2),
        Ok(None)
    );
    let group = program(&s, &id, OWNER);
    assert_eq!(group["header"], typed, "written as typed");
    assert_eq!(
        group["header_flags"],
        serde_json::json!([
            "Line 2 is longer than 79 characters.",
            "Line 3 has a character outside printable ASCII. The connector refuses such a job.",
            "Line 4: {feed} is not a value Curvyo fills.",
            "Line 5 holds G91, which changes how the moves after it are read."
        ])
    );
    assert_eq!(group["footer_flags"], serde_json::json!([]));
}

/// S3-C2: a controller command and a realtime character are warned about, the line is kept.
#[test]
fn s3_c02_controller_commands_and_realtime_characters_have_their_sentence() {
    let (mut s, id) = session();
    let typed = "$110=9999\nG1 X1 !";
    assert_eq!(
        s.set_machine_value(&id, "program_footer", typed, 2),
        Ok(None)
    );
    let group = program(&s, &id, OWNER);
    assert_eq!(group["footer"], typed);
    let flags = group["footer_flags"].as_array().unwrap();
    assert_eq!(flags.len(), 2, "{flags:?}");
    assert!(
        flags[0]
            .as_str()
            .unwrap()
            .starts_with("Line 1 is a controller command.")
    );
    assert!(
        flags[1]
            .as_str()
            .unwrap()
            .starts_with("Line 2 holds '!', '~' or '?'")
    );
}

/// S3-C8 and UX 4.1: the group is there before any read, an owner edits it, a member reads it
/// with its warnings and cannot edit; the lines are not rows, not changed, not locked, not in
/// Write or in the saved file.
#[test]
fn s3_c08_a_member_only_reads_and_the_lines_are_no_settings() {
    let (mut s, id) = session();
    let before = s.machine_settings_save_text(&id);
    assert_eq!(
        s.set_machine_value(&id, "program_footer", "G91", 2),
        Ok(None)
    );
    let owner = program(&s, &id, OWNER);
    assert_eq!(owner["editable"], true);
    let member = program(&s, &id, MEMBER);
    assert_eq!(member["editable"], false);
    assert_eq!(member["footer"], "G91");
    assert_eq!(member["footer_flags"].as_array().unwrap().len(), 1);
    let view: Value = serde_json::from_str(&s.machine_settings_view_json(&id, OWNER)).unwrap();
    assert_eq!(view["not_read"], true);
    assert_eq!(view["groups"], serde_json::json!([]));
    assert_eq!(view["footer"]["changed"], 0);
    assert_eq!(view["footer"]["locked"], 0);
    assert_eq!(s.machine_settings_write_request(&id), "{}");
    assert_eq!(s.machine_settings_save_text(&id), before);
    assert_eq!(s.machine_settings_changed(&id), 0);
}

/// A CNC machine has the group with the CNC names; a plotter has none; the built-in shows its
/// (empty) lines read-only.
#[test]
fn the_group_follows_the_family_and_a_builtin_is_read_only() {
    let (s, _) = session();
    let built_in = program(&s, "generic-laser", OWNER);
    assert_eq!(built_in["editable"], false);
    assert_eq!(built_in["header"], "");
    let cnc = program(&s, curvyo_cnc_core::GENERIC_GRBL_ROUTER.id, OWNER);
    assert_eq!(cnc["editable"], false);
    let mut other = Session::new(98_304);
    other.add_page_of_kind("curvyo.cnc", None).unwrap();
    let id = other.save_cnc_profile([9; 16], 1).unwrap();
    other
        .set_machine_value(&id, "program_header", "(T{tool}) {s_max}", 2)
        .unwrap();
    let group = program(&other, &id, OWNER);
    assert_eq!(group["editable"], true);
    assert_eq!(
        group["header_flags"],
        serde_json::json!(["Line 1: {s_max} is not a value Curvyo fills."])
    );
}

/// The limits the field is held to, for the panel's text area.
#[test]
fn a_typed_field_is_held_to_the_limits() {
    let cut: Value =
        serde_json::from_str(&Session::machine_program_limit_json(&"a\n".repeat(60))).unwrap();
    assert_eq!(cut["cut"], "At most 50 lines.");
    assert_eq!(cut["text"].as_str().unwrap().lines().count(), 50);
    let kept: Value = serde_json::from_str(&Session::machine_program_limit_json("G54\n")).unwrap();
    assert_eq!(
        (kept["text"].as_str().unwrap(), kept["cut"].is_null()),
        ("G54\n", true)
    );
}
