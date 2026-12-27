//! Session tests of the machine's tool table in a CNC job (`specs/cac8` slice 4, criteria 24, 27,
//! 39, 40): the numbers a table asks for in the file, the copy that serves with the connector
//! stopped, a pushed table that rebuilds the job, another machine's table that does not apply.
#![allow(clippy::unwrap_used)]

use serde_json::{Value, json};

use super::super::Session;
use super::changer_tests::two_tool_page;

const CONNECTOR: &str = "workshop-pi";

/// A page of two tools (the built-in Flat 3.175 mm, then a Flat 6 mm) on an own machine with a
/// connector address; the id of the second tool.
fn page() -> (Session, String, String) {
    let mut s = two_tool_page();
    let id = s.save_cnc_profile([72; 16], 1).unwrap();
    s.set_machine_value(&id, "connector", "127.0.0.1:7447", 2)
        .unwrap();
    let second = s.active_cnc().unwrap().used_tool_ids()[1].clone();
    (s, id, second)
}

fn answer(rows: &Value) -> String {
    let table = json!({ "format": 1, "tools": rows });
    json!({ "type": "ToolTable", "table": table, "base": "aaaa" }).to_string()
}

fn text(s: &Session) -> String {
    String::from_utf8(s.cnc_export().unwrap().bytes).unwrap()
}

/// The file with every `T<digits>` word reduced to `T`.
fn without_numbers(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    let mut prev = ' ';
    while let Some(c) = chars.next() {
        out.push(c);
        if c == 'T' && !prev.is_alphanumeric() && chars.peek().is_some_and(char::is_ascii_digit) {
            while chars.peek().is_some_and(char::is_ascii_digit) {
                chars.next();
            }
        }
        prev = c;
    }
    out
}

fn numbers_of(s: &Session) -> Vec<usize> {
    let page = s.active_cnc().unwrap();
    s.cnc_job(&page, super::job::CncBuild::Cached)
        .job
        .runs
        .iter()
        .map(|r| r.number)
        .collect()
}

fn held_numbers(s: &Session) -> Vec<usize> {
    let page = s.active_cnc().unwrap();
    s.held_cnc_job(&page)
        .job
        .runs
        .iter()
        .map(|r| r.number)
        .collect()
}

#[test]
fn c27_a_linked_tool_takes_its_rows_number_and_the_others_skip_the_rows() {
    let (mut s, id, second) = page();
    let plain = text(&s);
    assert_eq!(numbers_of(&s), [1, 2], "today's numbers without a table");
    s.connector_tool_table_take(
        &id,
        &answer(&json!([{ "number": 7, "name": "Flat 6 mm", "tool_id": second }])),
        true,
        CONNECTOR,
        10,
    );
    // Flat 3.175 mm is in no row: T1; the linked one takes T7; the run order is the job's.
    assert_eq!(numbers_of(&s), [1, 7]);
    let with = text(&s);
    assert!(with.contains("T7"), "{with}");
    // C39: the table's cutting values are read by no generator
    assert_eq!(without_numbers(&with), without_numbers(&plain));
    // a blank T1 row is skipped by the unlinked tool
    s.connector_tool_table_take(
        &id,
        &answer(&json!([{ "number": 1, "name": "Blank" }])),
        true,
        CONNECTOR,
        11,
    );
    assert_eq!(numbers_of(&s), [2, 3]);
}

#[test]
fn c24_the_copy_numbers_the_job_with_the_connector_stopped_or_older() {
    let (mut s, id, second) = page();
    s.connector_tool_table_take(
        &id,
        &answer(&json!([{ "number": 5, "name": "Flat 6 mm", "tool_id": second }])),
        true,
        CONNECTOR,
        10,
    );
    s.connector_tool_table_lost(&id, 11);
    assert!(text(&s).contains("T5"));
    s.connector_tool_table_take(&id, "unsupported", true, CONNECTOR, 12);
    assert!(text(&s).contains("T5"));
}

#[test]
fn c27_a_pushed_table_rebuilds_the_held_job() {
    let (mut s, id, second) = page();
    assert_eq!(held_numbers(&s), [1, 2]);
    let row = |n: u32| answer(&json!([{ "number": n, "name": "Flat 6 mm", "tool_id": second }]));
    s.connector_tool_table_take(&id, &row(7), true, CONNECTOR, 10);
    assert_eq!(held_numbers(&s), [1, 7]);
    s.connector_tool_table_take(&id, &row(3), true, CONNECTOR, 11);
    assert_eq!(held_numbers(&s), [1, 3]);
}

#[test]
fn c40_another_machines_table_does_not_apply_to_the_page() {
    let (mut s, _id, second) = page();
    let other = s
        .duplicate_machine("generic-grbl-router", [9; 16], 3)
        .unwrap();
    s.set_machine_value(&other, "connector", "127.0.0.1:7448", 4)
        .unwrap();
    s.connector_tool_table_take(
        &other,
        &answer(&json!([{ "number": 7, "name": "Flat 6 mm", "tool_id": second }])),
        true,
        CONNECTOR,
        10,
    );
    assert_eq!(numbers_of(&s), [1, 2]);
}

#[test]
fn a_table_of_a_newer_format_refuses_export_and_send_even_offline() {
    let (mut s, id, _) = page();
    assert!(s.cnc_export().is_some());
    let newer =
        json!({ "type": "ToolTable", "table": { "format": 2, "tools": [] }, "base": "bbbb" });
    s.connector_tool_table_take(&id, &newer.to_string(), true, CONNECTOR, 10);
    assert!(s.cnc_export().is_none());
    s.connector_tool_table_lost(&id, 11);
    assert!(s.cnc_export().is_none(), "the copy is the newer table");
    assert_eq!(
        s.cnc_written(false).unwrap().refusal.as_deref(),
        Some("Update Curvyo to read the machine's tool table")
    );
}
