//! The machine's tool table in the connector core (`specs/cac8` slice 4 criteria 25, 26, 28, 35, 41):
//! one fixture per rule with its dotted path, the formats, the stored file and the pocket rules.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{fixture, sha256_hex};
use curvyo_connector_core::machine_config;
use curvyo_connector_core::tool_table::pockets::{pick, pocket_of};
use curvyo_connector_core::tool_table::{changes, file_text, load, numbers, read};
use serde_json::{Value, json};

fn table(name: &str) -> Value {
    serde_json::from_str(&fixture(&format!("tool_table/{name}.json"))).unwrap()
}

fn refusal(name: &str) -> String {
    read(&table(name)).unwrap_err().0
}

#[test]
fn c35_every_rule_refuses_with_its_dotted_path() {
    let rules = [
        (
            "refuse_number_zero",
            "tools[0].number: 0 is not a whole number from 1 to 99",
        ),
        (
            "refuse_number_100",
            "tools[0].number: 100 is not a whole number from 1 to 99",
        ),
        (
            "refuse_number_fraction",
            "tools[0].number: 5.5 is not a whole number from 1 to 99",
        ),
        (
            "refuse_number_repeat",
            "tools[1].number: 5 is used by tools[0]",
        ),
        ("refuse_name_empty", "tools[0].name: is empty"),
        ("refuse_name_41", "tools[0].name: 41 characters, at most 40"),
        (
            "refuse_tool_id_repeat",
            "tools[1].tool_id: a is used by tools[0]",
        ),
        (
            "refuse_length_501",
            "tools[0].length_mm: 501 is outside 0 to 500",
        ),
        (
            "refuse_length_negative",
            "tools[0].length_mm: -1 is outside 0 to 500",
        ),
        (
            "refuse_feed_0",
            "tools[0].feed_mm_min: 0.5 is outside 1 to 50000",
        ),
        (
            "refuse_feed_50001",
            "tools[0].feed_mm_min: 50001 is outside 1 to 50000",
        ),
        (
            "refuse_plunge_0",
            "tools[0].plunge_mm_min: 0 is outside 1 to 50000",
        ),
        (
            "refuse_rpm_0",
            "tools[0].spindle_rpm: 0 is outside 1 to 100000",
        ),
        (
            "refuse_rpm_100001",
            "tools[0].spindle_rpm: 100001 is outside 1 to 100000",
        ),
        (
            "refuse_step_down_small",
            "tools[0].step_down_mm: 0.05 is outside 0.1 to 25",
        ),
        (
            "refuse_step_down_26",
            "tools[0].step_down_mm: 26 is outside 0.1 to 25",
        ),
        ("refuse_100_rows", "tools: 100 rows, at most 99"),
        ("refuse_unknown_field", "unknown field tools[0].colour"),
        (
            "refuse_newer_format",
            "format: 2 was written by a newer version (this one reads 1 to 1)",
        ),
        ("refuse_format_0", "format: 0 is not a format"),
    ];
    for (name, expected) in rules {
        assert_eq!(refusal(name), expected, "{name}");
    }
}

#[test]
fn c35_a_whole_document_that_is_no_object_or_has_no_format_is_refused() {
    assert_eq!(
        read(&json!([])).unwrap_err().0,
        "table: expected a JSON object"
    );
    assert_eq!(
        read(&json!({"tools": []})).unwrap_err().0,
        "format: expected a whole number"
    );
}

#[test]
fn c35_a_number_that_no_pocket_holds_is_valid_and_ninety_nine_rows_are_valid() {
    let full = read(&table("ok_full")).unwrap();
    assert_eq!(full.tools[1].number.get(), 7);
    assert_eq!(read(&table("ok_99_rows")).unwrap().tools.len(), 99);
}

#[test]
fn c35_a_name_is_stored_trimmed() {
    let value = json!({"format": 1, "tools": [{"number": 1, "name": "  Flat  "}]});
    assert_eq!(read(&value).unwrap().tools[0].name, "Flat");
}

#[test]
fn c28_the_stored_file_is_pretty_with_one_newline_and_its_base_is_the_hash_of_the_bytes() {
    let parsed = read(&table("ok_full")).unwrap();
    let (text, held) = file_text(&parsed).unwrap();
    assert!(text.ends_with("}\n") && !text.ends_with("\n\n"));
    assert_eq!(held.base, sha256_hex(&text));
    // the bytes are the golden: the base is their hash, so a change of how they are written shows here
    assert_eq!(text, fixture("tool_table/stored_full.json"));
    assert!(held.newer.is_none());
    // what a restart reads is what was written: same value, same base
    let again = load(text.as_bytes()).unwrap();
    assert_eq!((again.value, again.base), (held.value, held.base));
    // an absent value is not written
    assert!(!text.contains("null"));
}

#[test]
fn c28_a_file_of_a_newer_format_is_held_and_a_file_of_format_one_that_does_not_read_is_damaged() {
    let newer = load(br#"{"format": 3, "tools": [], "surprise": 1}"#).unwrap();
    assert_eq!(newer.newer, Some(3));
    assert!(load(br#"{"format": 1, "tools": [{"number": 0, "name": "x"}]}"#).is_err());
    assert!(load(b"not json").is_err());
    assert!(load(b"[]").is_err());
    assert!(
        curvyo_connector_core::tool_table::stored_newer(3)
            .0
            .contains("format 3")
    );
}

#[test]
fn c26_the_link_and_the_numbers_for_the_job() {
    let parsed = read(&table("ok_full")).unwrap();
    let (linked, taken) = numbers(&parsed);
    assert_eq!(linked, vec![("builtin-flat-3".to_owned(), 1)]);
    assert_eq!(taken, vec![1, 7]);
}

#[test]
fn c28_changes_name_the_row_and_the_field() {
    let old = read(&table("ok_full")).unwrap();
    let mut new = old.clone();
    new.tools[0].length_mm = None;
    new.tools[0].name = "Flat".to_owned();
    new.tools.remove(1);
    new.tools.push(
        read(&json!({"format": 1, "tools": [{"number": 3, "name": "N"}]}))
            .unwrap()
            .tools
            .remove(0),
    );
    assert_eq!(
        changes(Some(&old), &new),
        ["T1 name", "T1 length_mm", "T3 added", "T7 removed"]
    );
    assert_eq!(changes(None, &old), ["T1 added", "T7 added"]);
}

fn config() -> machine_formats_core::gcode::MachineConfig {
    let value: Value = serde_json::from_str(&fixture("machine_config/config_v1.json")).unwrap();
    machine_config::read(&value).unwrap()
}

#[test]
fn c25_a_rows_pocket_is_the_first_pocket_that_holds_its_number() {
    let config = config();
    assert_eq!(pocket_of(&config, 1), Some(0));
    assert_eq!(pocket_of(&config, 2), Some(1));
    assert_eq!(pocket_of(&config, 5), None);
    let mut plain = config.clone();
    plain.spindle.as_mut().unwrap().changer = None;
    assert_eq!(pocket_of(&plain, 1), None);
    plain.spindle = None;
    assert_eq!(pocket_of(&plain, 1), None);
}

#[test]
fn c25_picking_a_pocket_swaps_the_numbers_and_keeps_the_positions() {
    let mut config = config();
    let at = |c: &machine_formats_core::gcode::MachineConfig| {
        c.spindle
            .as_ref()
            .unwrap()
            .changer
            .as_ref()
            .unwrap()
            .pockets
            .clone()
    };
    let start = at(&config);
    pick(&mut config, 2, 0).unwrap();
    let after = at(&config);
    assert_eq!((after[0].tool, after[1].tool), (2, 1));
    assert_eq!(
        (after[0].at_mm, after[1].pick_z_mm),
        (start[0].at_mm, start[1].pick_z_mm)
    );
    // a number with no pocket takes the pocket; the old number is gone, nothing else moves
    pick(&mut config, 5, 1).unwrap();
    assert_eq!((at(&config)[0].tool, at(&config)[1].tool), (2, 5));
    // the same pocket again changes nothing
    pick(&mut config, 5, 1).unwrap();
    assert_eq!(at(&config)[1].tool, 5);
}

#[test]
fn c25_a_pick_without_a_changer_or_pocket_is_refused() {
    let mut config = config();
    assert_eq!(
        pick(&mut config, 1, 9).unwrap_err().0,
        "spindle.changer.pockets.9: the changer has 2 pockets"
    );
    config.spindle.as_mut().unwrap().changer = None;
    assert_eq!(
        pick(&mut config, 1, 0).unwrap_err().0,
        "spindle.changer: the config has no changer"
    );
}
