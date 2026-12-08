//! Independent acceptance tests of `specs/0161-cnc-output` criteria 132 to 135 (slice 12: V-bit
//! cutting length, V-carve Max depth limit, "Go deeper than the bit", tool record format 2 for
//! V-bits only). Written from the specification before the implementation was read.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::missing_panics_doc,
    missing_docs
)]

use curvyo_cnc_core::{
    CuttingLength, LibraryTool, OpKind, OperationSettings, Tool, ToolError, ToolKind,
    builtin_tools, deeper_than_bit_text, read_tool_record, write_tool_record,
};
use curvyo_library_core::record_file_name;
use serde_json::{Map, Value};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

const ID: &str = "1a1c2e3f-4b5d-4e6f-8a9b-0c1d2e3f4a5b";

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

/// A V-bit with the given cutting length (criterion 132), stored as the library would.
fn vbit_with(cut: f64) -> Tool {
    let mut tool = Tool::new_of(ToolKind::VBit, ID);
    tool.cutting_length = CuttingLength::new(cut);
    tool
}

fn record(tool: Tool) -> LibraryTool {
    LibraryTool {
        modified: 1_764_500_000_000,
        tool,
    }
}

fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// The first value of `key` anywhere in the record (the tool's own object holds it, criterion 135).
fn find_key<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    match value {
        Value::Object(map) => map
            .get(key)
            .or_else(|| map.values().find_map(|v| find_key(v, key))),
        Value::Array(items) => items.iter().find_map(|v| find_key(v, key)),
        _ => None,
    }
}

// --- criterion 132: the tool's cutting length and its record -------------------------------

#[test]
fn c132_cutting_length_accepts_0_1_to_100_mm_only() {
    assert!(CuttingLength::new(0.1).is_some());
    assert!(CuttingLength::new(100.0).is_some());
    assert!(CuttingLength::new(0.09).is_none());
    assert!(CuttingLength::new(100.01).is_none());
}

#[test]
fn c132_builtin_v_bit_cuts_12_7_mm() {
    let vbit = builtin_tools()
        .into_iter()
        .find(|t| t.kind == ToolKind::VBit)
        .expect("a built-in V-bit");
    assert!(close(vbit.cutting_depth().unwrap(), 12.7));
}

#[test]
fn c132_new_v_bit_starts_at_its_diameter() {
    let vbit = Tool::new_of(ToolKind::VBit, ID);
    assert!(close(vbit.cutting_depth().unwrap(), vbit.diameter.get()));
}

#[test]
fn c132_v_bit_record_is_format_2_with_cutting_length_mm() {
    let json = parse(&write_tool_record(&record(vbit_with(12.7))));
    assert_eq!(json["format_version"], 2);
    assert!(close(
        find_key(&json, "cutting_length_mm")
            .unwrap()
            .as_f64()
            .unwrap(),
        12.7
    ));
}

#[test]
fn c132_other_kinds_stay_format_1_without_the_key() {
    let json = parse(&write_tool_record(&record(Tool::new_of(
        ToolKind::Flat,
        ID,
    ))));
    assert_eq!(json["format_version"], 1);
    assert!(find_key(&json, "cutting_length_mm").is_none());
}

#[test]
fn c132_v_bit_record_round_trips_byte_for_byte() {
    let text = write_tool_record(&record(vbit_with(8.0)));
    let back = read_tool_record(&record_file_name(ID), &text).unwrap();
    assert!(close(back.tool.cutting_depth().unwrap(), 8.0));
    assert_eq!(write_tool_record(&back), text);
}

#[test]
fn c132_format_1_v_bit_reads_its_cutting_length_as_its_diameter() {
    let vbit = Tool::new_of(ToolKind::VBit, ID);
    let mut json = parse(&write_tool_record(&record(vbit.clone())));
    remove_key(&mut json, "cutting_length_mm");
    json["format_version"] = Value::from(1);
    let back = read_tool_record(&record_file_name(ID), &json.to_string()).unwrap();
    assert!(close(
        back.tool.cutting_depth().unwrap(),
        vbit.diameter.get()
    ));
}

/// Removes every `key` of the record (the tool's own object holds it).
fn remove_key(value: &mut Value, key: &str) {
    match value {
        Value::Object(map) => {
            map.remove(key);
            map.values_mut().for_each(|v| remove_key(v, key));
        }
        Value::Array(items) => items.iter_mut().for_each(|v| remove_key(v, key)),
        _ => {}
    }
}

#[test]
fn c132_newer_format_than_this_build_is_refused() {
    let mut json = parse(&write_tool_record(&record(vbit_with(12.7))));
    json["format_version"] = Value::from(4);
    let err = read_tool_record(&record_file_name(ID), &json.to_string()).unwrap_err();
    assert!(matches!(err, ToolError::Newer));
}

// --- criterion 133: V-carve Max depth limited to the cutting length -------------------------

#[test]
fn c133_new_v_carve_starts_at_the_smaller_of_3_mm_and_the_cutting_length() {
    let long = vbit_with(12.7);
    let short = vbit_with(2.0);
    let on_long = OperationSettings::new(OpKind::VCarve, &long, 30.0);
    let on_short = OperationSettings::new(OpKind::VCarve, &short, 30.0);
    assert!(close(on_long.depth.get(), 3.0));
    assert!(close(on_short.depth.get(), 2.0));
}

#[test]
fn c133_max_depth_limit_is_the_cutting_length_not_the_z_travel() {
    let vbit = vbit_with(12.7);
    let op = OperationSettings::new(OpKind::VCarve, &vbit, 30.0);
    assert!(close(
        op.depth_limit(std::slice::from_ref(&vbit), 30.0),
        12.7
    ));
}

#[test]
fn c133_limit_never_exceeds_the_z_travel() {
    let vbit = vbit_with(12.7);
    let op = OperationSettings::new(OpKind::VCarve, &vbit, 10.0);
    assert!(close(
        op.depth_limit(std::slice::from_ref(&vbit), 10.0),
        10.0
    ));
}

#[test]
fn c133_warn_check_text_for_a_too_deep_stored_value() {
    assert_eq!(
        deeper_than_bit_text("V-carve 1", 20.0, 12.7, false),
        "V-carve 1: Max depth 20 mm is deeper than the bit cuts (12.7 mm)."
    );
}

// --- criterion 134: "Go deeper than the bit" ---------------------------------------------------

#[test]
fn c134_go_deeper_is_off_by_default() {
    let vbit = vbit_with(12.7);
    let op = OperationSettings::new(OpKind::VCarve, &vbit, 30.0);
    assert!(!op.go_deeper);
}

#[test]
fn c134_go_deeper_lifts_the_limit_to_the_z_travel() {
    let vbit = vbit_with(12.7);
    let mut op = OperationSettings::new(OpKind::VCarve, &vbit, 30.0);
    op.go_deeper = true;
    assert!(close(
        op.depth_limit(std::slice::from_ref(&vbit), 30.0),
        30.0
    ));
}

#[test]
fn c134_go_deeper_warning_text_is_a_warning_not_a_block() {
    assert_eq!(
        deeper_than_bit_text("V-carve 1", 20.0, 12.7, true),
        "V-carve 1 goes deeper than the bit cuts (12.7 mm)."
    );
}

// --- criterion 135: the file stores go_deeper (always) and the tool's cutting length --------

#[test]
fn c135_options_always_store_go_deeper_as_a_bool() {
    let vbit = vbit_with(12.7);
    let mut op = OperationSettings::new(OpKind::VCarve, &vbit, 30.0);
    assert_eq!(op.options().get("go_deeper"), Some(&Value::Bool(false)));
    op.go_deeper = true;
    assert_eq!(op.options().get("go_deeper"), Some(&Value::Bool(true)));
}

#[test]
fn c135_go_deeper_survives_a_read_back() {
    let vbit = vbit_with(12.7);
    let mut op = OperationSettings::new(OpKind::VCarve, &vbit, 30.0);
    op.go_deeper = true;
    op.tool = ID.to_owned();
    let options: Map<String, Value> = op.options();
    let settings: Map<String, Value> = op.settings();
    let (back, damaged) = OperationSettings::read(
        OpKind::VCarve,
        &options,
        &settings,
        std::slice::from_ref(&vbit),
        30.0,
    );
    assert_eq!(damaged, 0);
    assert!(back.go_deeper);
}
