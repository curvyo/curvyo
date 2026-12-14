#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]
//! Acceptance tests of spec `3q0n` slice 3 at the session (S3-C8): the Program group is profile
//! data shown to everybody and edited only by an owner on a machine of their own; a member's view
//! is read-only, a built-in is read-only, the lines are no part of Write or of the Load/Save file
//! and are never locked. Written from the specification before the implementation's tests were
//! read (playbook: tester); the session is driven only through its public methods.

use curvyo_editor_wasm::Session;
use serde_json::Value;

const OWNER: &str = r#"{"owner":true,"state":"Idle"}"#;
const MEMBER: &str = r#"{"owner":false,"state":"Idle"}"#;

fn mill() -> (Session, String) {
    let mut s = Session::new(98_411);
    let id = s
        .duplicate_machine("generic-grbl-router", [5; 16], 1)
        .unwrap();
    (s, id)
}

fn laser() -> (Session, String) {
    let mut s = Session::new(98_412);
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    let id = s.duplicate_machine("generic-laser", [6; 16], 1).unwrap();
    (s, id)
}

fn view(s: &Session, id: &str, link: &str) -> Value {
    serde_json::from_str(&s.machine_settings_view_json(id, link)).unwrap()
}

fn check(s: &mut Session, id: &str, header_is: &str) {
    let o = view(s, id, OWNER);
    let m = view(s, id, MEMBER);
    assert_eq!(o["program"]["editable"], true, "{o}");
    assert_eq!(m["program"]["editable"], false, "{m}");
    // a member sees the same text
    assert_eq!(m["program"]["header"], o["program"]["header"]);
    assert_eq!(m["program"]["footer"], o["program"]["footer"]);
    assert_eq!(o["program"]["header"], header_is);
}

#[test]
fn s3_c8_owner_edits_member_reads_for_both_families() {
    for make in [mill, laser] {
        let (mut s, id) = make();
        check(&mut s, &id, "");
        s.set_machine_value(&id, "program_header", "G54\nM8", 2)
            .unwrap();
        s.set_machine_value(&id, "program_footer", "M9", 3).unwrap();
        check(&mut s, &id, "G54\nM8");
        let o = view(&s, &id, OWNER);
        assert_eq!(o["program"]["footer"], "M9");
        // a typed field held to the limits shows the cut notice, never refuses the rest
        let big = vec!["G54"; 60].join("\n");
        s.set_machine_value(&id, "program_header", &big, 4).unwrap();
        let o = view(&s, &id, OWNER);
        assert_eq!(o["program"]["header"].as_str().unwrap().lines().count(), 50);
    }
}

#[test]
fn s3_c8_a_built_in_is_read_only_for_everybody() {
    for built_in in ["generic-grbl-router", "generic-laser"] {
        let mut s = Session::new(98_413);
        if built_in == "generic-laser" {
            s.add_page_of_kind("curvyo.laser", None).unwrap();
        }
        for link in [OWNER, MEMBER] {
            let v = view(&s, built_in, link);
            assert_eq!(v["program"]["editable"], false, "{built_in} {link}");
        }
        assert!(
            s.set_machine_value(built_in, "program_header", "G54", 2)
                .is_err()
        );
        assert_eq!(view(&s, built_in, OWNER)["program"]["header"], "");
    }
}

#[test]
fn s3_c8_flags_show_under_the_field_and_the_lines_stay() {
    let (mut s, id) = mill();
    s.set_machine_value(&id, "program_header", "G91\n{nope}\ncaf\u{e9}", 2)
        .unwrap();
    let v = view(&s, &id, MEMBER);
    let flags = v["program"]["header_flags"].as_array().unwrap();
    assert_eq!(flags.len(), 3, "{flags:?}");
    assert_eq!(
        v["program"]["header"], "G91\n{nope}\ncaf\u{e9}",
        "written as typed, never refused"
    );
}

/// The Program group is profile data: no row of the controller table, no word in the Load/Save
/// file, no row of a Write, and a lock never names it.
#[test]
fn s3_c8_the_lines_are_no_part_of_write_save_or_locks() {
    for make in [mill, laser] {
        let (mut s, id) = make();
        s.set_machine_value(&id, "program_header", "G54 $110=1", 2)
            .unwrap();
        s.set_machine_value(&id, "program_footer", "M9", 3).unwrap();
        assert_eq!(
            s.machine_settings_changed(&id),
            0,
            "no controller row changed"
        );
        let save = s.machine_settings_save_text(&id);
        assert!(
            !save.contains("G54") && !save.contains("M9") && !save.contains("program"),
            "{save}"
        );
        let write = s.machine_settings_write_request(&id);
        assert!(
            !write.contains("G54") && !write.contains("program"),
            "{write}"
        );
        let v = view(&s, &id, OWNER);
        let rows = serde_json::to_string(&v["rows"]).unwrap_or_default();
        assert!(
            !rows.contains("program_header") && !rows.contains("G54"),
            "{rows}"
        );
        // the Settings edit path of controller keys does not reach the lines
        let before = view(&s, &id, OWNER)["program"].clone();
        let _ = s.machine_settings_edit(&id, "program_header", "G55");
        assert_eq!(view(&s, &id, OWNER)["program"], before);
    }
}

#[test]
fn s3_c8_a_loaded_file_never_writes_the_lines() {
    let (mut s, id) = mill();
    s.set_machine_value(&id, "program_header", "G54", 2)
        .unwrap();
    let _ = s.machine_settings_load(&id, "program_header=G99\n$110=500\n");
    assert_eq!(view(&s, &id, OWNER)["program"]["header"], "G54");
}
