//! The CNC tool record goldens of `specs/0161-cnc-output` criterion 67 (`tests/fixtures/tools/`):
//! one own tool per kind and a renamed one with three material rows read back and write byte for
//! byte; a damaged one and one of a newer format are skipped with their reason.
//! `CURVYO_UPDATE_GOLDEN=1` rewrites the readable goldens.

#![allow(clippy::unwrap_used, clippy::missing_panics_doc, missing_docs)]

use curvyo_cnc_core::{
    FeedMmMin, FeedRow, FluteForm, LibraryTool, Rpm, Tool, ToolError, ToolKind, merge_tool_record,
    read_tool_record, write_tool_record,
};
use curvyo_library_core::{MergeReason, RecordMerge, record_file_name};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

const IDS: [&str; 5] = [
    "1a1c2e3f-4b5d-4e6f-8a9b-0c1d2e3f4a5b",
    "2a1c2e3f-4b5d-4e6f-8a9b-0c1d2e3f4a5b",
    "3a1c2e3f-4b5d-4e6f-8a9b-0c1d2e3f4a5b",
    "4a1c2e3f-4b5d-4e6f-8a9b-0c1d2e3f4a5b",
    "5a1c2e3f-4b5d-4e6f-8a9b-0c1d2e3f4a5b",
];

fn own(kind: ToolKind, id: &str) -> LibraryTool {
    LibraryTool {
        modified: 1_764_500_000_000,
        tool: Tool::new_of(kind, id),
    }
}

/// "Upcut 6", a renamed flat end mill with MDF, Plywood and Aluminium rows.
fn upcut() -> LibraryTool {
    let mut tool = Tool::new_of(ToolKind::Flat, IDS[4]);
    tool.named = Some("Upcut 6".to_owned());
    for (material, feed, rpm) in [
        ("MDF", 1_200.0, 16_000),
        ("Plywood", 1_000.0, 16_000),
        ("Aluminium", 300.0, 10_000),
    ] {
        let mut row = FeedRow::of_tool(&tool, material);
        row.feed = FeedMmMin::new(feed).unwrap();
        row.rpm = Rpm::new(rpm).unwrap();
        tool.feeds.push(row);
    }
    LibraryTool {
        modified: 1_764_500_000_000,
        tool,
    }
}

fn fixture(name: &str) -> String {
    let path = format!("{}/tests/fixtures/tools/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).unwrap()
}

fn golden(name: &str, tool: &LibraryTool) {
    let text = write_tool_record(tool);
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        let path = format!("{}/tests/fixtures/tools/{name}", env!("CARGO_MANIFEST_DIR"));
        std::fs::write(path, &text).unwrap();
    }
    assert_eq!(text, fixture(name), "{name} writes byte for byte");
    let file = record_file_name(&tool.tool.id);
    assert_eq!(
        read_tool_record(&file, &text).as_ref(),
        Ok(tool),
        "{name} reads back"
    );
}

#[test]
fn c67_own_tools_of_each_kind_and_feeds_rows_read_and_write_byte_for_byte() {
    golden("flat.json", &own(ToolKind::Flat, IDS[0]));
    golden("ball.json", &own(ToolKind::Ball, IDS[1]));
    golden("v_bit.json", &own(ToolKind::VBit, IDS[2]));
    golden("drill.json", &own(ToolKind::Drill, IDS[3]));
    golden("upcut_feeds.json", &upcut());
}

#[test]
fn c67_a_damaged_and_a_newer_record_are_skipped_with_their_reason() {
    let file = record_file_name(IDS[4]);
    assert!(matches!(
        read_tool_record(&file, &fixture("damaged.json")),
        Err(ToolError::Damaged(_))
    ));
    assert_eq!(
        read_tool_record(&file, &fixture("newer.json")),
        Err(ToolError::Newer)
    );
    // A name over 40 characters, a spindle of 0 and 101 rows are each damage.
    let text = write_tool_record(&upcut());
    for (from, to) in [
        (
            "\"Upcut 6\"",
            "\"Upcut 6 with a name that is far too long!\"",
        ),
        ("\"rpm\": 16000", "\"rpm\": 0"),
        ("\"kind\": \"flat\"", "\"kind\": \"router\""),
    ] {
        let bad = text.replacen(from, to, 1);
        assert!(
            matches!(read_tool_record(&file, &bad), Err(ToolError::Damaged(_))),
            "{to}"
        );
    }
    let mut many = upcut();
    let row = many.tool.feeds[0].clone();
    many.tool.feeds = (0..101)
        .map(|n| FeedRow {
            material: format!("M{n}"),
            ..row.clone()
        })
        .collect();
    assert!(matches!(
        read_tool_record(&file, &write_tool_record(&many)),
        Err(ToolError::Damaged(_))
    ));
    // The merge keeps the newer record and never takes a damaged one.
    let mut newer = upcut();
    newer.modified += 1;
    let newer = write_tool_record(&newer);
    assert!(matches!(
        merge_tool_record(IDS[4], &newer, Some(&text)),
        RecordMerge::IncomingWins { .. }
    ));
    assert_eq!(
        merge_tool_record(IDS[4], &fixture("damaged.json"), Some(&text)),
        RecordMerge::SkipIncoming {
            reason: MergeReason::Damaged
        }
    );
}

/// Criterion 132, CN50: a V-bit record is format 2 with its cutting length, every other kind keeps
/// format 1; a format 1 V-bit reads its cutting length as its Diameter, and format 1 refuses the
/// key (so an older build lists an edited V-bit as "Needs a newer Curvyo", not "Damaged tool").
#[test]
fn c132_a_v_bit_record_is_format_2_and_the_others_stay_format_1() {
    let file = record_file_name(IDS[2]);
    let mut v = own(ToolKind::VBit, IDS[2]);
    v.tool.cutting_length = curvyo_cnc_core::CuttingLength::new(8.0);
    let text = write_tool_record(&v);
    assert!(text.contains("\"format_version\": 2"), "{text}");
    assert!(text.contains("\"cutting_length_mm\": 8"), "{text}");
    assert_eq!(read_tool_record(&file, &text).as_ref(), Ok(&v));
    for (kind, id) in [
        (ToolKind::Flat, IDS[0]),
        (ToolKind::Ball, IDS[1]),
        (ToolKind::Drill, IDS[3]),
    ] {
        let text = write_tool_record(&own(kind, id));
        assert!(text.contains("\"format_version\": 1"), "{kind:?}");
        assert!(!text.contains("cutting_length_mm"), "{kind:?}");
    }
    // A format 1 V-bit (written before this slice) reads its length as its Diameter.
    let old = text
        .replace("\"format_version\": 2", "\"format_version\": 1")
        .replace("    \"cutting_length_mm\": 8.0,\n", "");
    let read = read_tool_record(&file, &old).unwrap();
    assert_eq!(
        read.tool.cutting_length.unwrap().get(),
        read.tool.diameter.get()
    );
    // Format 1 does not hold the key.
    let early = text.replace("\"format_version\": 2", "\"format_version\": 1");
    assert!(matches!(
        read_tool_record(&file, &early),
        Err(ToolError::Damaged(_))
    ));
}

/// `specs/hhhm-cnc-materials` criteria 6, 7 (MR9): a tool with a flute form, no centre cut or the
/// flutes of a V-bit is format 3, and every record without them keeps the format it had.
#[test]
fn c6_c7_flute_form_centre_cutting_and_flutes_are_format_3_and_read_byte_for_byte() {
    let mut downcut = own(ToolKind::Flat, IDS[0]);
    downcut.tool.flute_form = FluteForm::SpiralDown;
    downcut.tool.centre_cutting = false;
    golden("flat_downcut_no_centre.json", &downcut);
    let mut one = own(ToolKind::VBit, IDS[2]);
    one.tool.flutes = curvyo_cnc_core::Flutes::new(1).unwrap();
    golden("v_bit_one_flute.json", &one);
    assert!(fixture("flat_downcut_no_centre.json").contains("\"format_version\": 3"));
    // A V-bit and a drill with 2 flutes and a Straight form write as before.
    for (kind, id) in [(ToolKind::VBit, IDS[2]), (ToolKind::Drill, IDS[3])] {
        let text = write_tool_record(&own(kind, id));
        assert!(
            !text.contains("flutes") && !text.contains("flute_form"),
            "{kind:?}"
        );
    }
    // A drill with 3 flutes keeps them, and a ball end mill a form.
    let mut drill = own(ToolKind::Drill, IDS[3]);
    drill.tool.flutes = curvyo_cnc_core::Flutes::new(3).unwrap();
    let text = write_tool_record(&drill);
    assert!(text.contains("\"format_version\": 3") && text.contains("\"flutes\": 3"));
    assert_eq!(
        read_tool_record(&record_file_name(IDS[3]), &text).as_ref(),
        Ok(&drill)
    );
    // The new keys in a record of format 1 or 2, an unknown form, a form on a drill and a
    // centre-cut key on a ball end mill are each damage.
    let file = record_file_name(IDS[0]);
    let text = fixture("flat_downcut_no_centre.json");
    for early in ["1", "2"] {
        let old = text.replace(
            "\"format_version\": 3",
            &format!("\"format_version\": {early}"),
        );
        assert!(
            matches!(read_tool_record(&file, &old), Err(ToolError::Damaged(_))),
            "{early}"
        );
    }
    let bad = fixture("damaged_flute_form.json");
    assert!(matches!(
        read_tool_record(&file, &bad),
        Err(ToolError::Damaged(_))
    ));
    let ball = text.replace("\"kind\": \"flat\"", "\"kind\": \"ball\"");
    assert!(matches!(
        read_tool_record(&file, &ball),
        Err(ToolError::Damaged(_))
    ));
    let drill = text.replace("\"kind\": \"flat\"", "\"kind\": \"drill\"");
    assert!(matches!(
        read_tool_record(&file, &drill),
        Err(ToolError::Damaged(_))
    ));
}
