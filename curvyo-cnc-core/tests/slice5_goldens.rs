//! `specs/0161-cnc-output` slice 5 (criteria 64, 68): a page on "MDF" runs each tool with its MDF
//! row, the GRBL golden `cnc_grbl_material_feeds.nc`. `CURVYO_BLESS=1` rewrites the golden.
#![allow(clippy::unwrap_used)]

#[path = "support/one_tool.rs"]
mod one_tool;

use curvyo_cnc_core::{
    Depth, FeedMmMin, FeedRow, ItemOutline, JobOperation, OpKind, OperationSettings, Rpm, Tool,
    ToolKind,
};
use curvyo_document_core::{Point, Vec2};

fn rect(x: f64, y: f64, w: f64, h: f64) -> ItemOutline {
    ItemOutline {
        anchors: [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: true,
    }
}

/// "Upcut 6": a renamed flat end mill whose MDF row cuts at 1,200 mm/min and 11,000 rpm.
fn upcut() -> Tool {
    let mut tool = Tool::new_of(ToolKind::Flat, "5a1c2e3f-4b5d-4e6f-8a9b-0c1d2e3f4a5b");
    tool.named = Some("Upcut 6".to_owned());
    let mut row = FeedRow::of_tool(&tool, "MDF");
    row.feed = FeedMmMin::new(1_200.0).unwrap();
    row.plunge = FeedMmMin::new(400.0).unwrap();
    row.rpm = Rpm::new(11_000).unwrap();
    tool.feeds.push(row);
    tool
}

#[test]
fn c64_c68_a_page_on_mdf_writes_the_tool_s_mdf_feeds() {
    let (tool, missing) = upcut().for_material(Some("MDF"));
    assert!(!missing);
    let mut profile = OperationSettings::new(OpKind::Profile, &tool, 60.0);
    profile.depth = Depth::new(2.0).unwrap();
    let mut drill = OperationSettings::new(OpKind::Drill, &tool, 60.0);
    drill.depth = Depth::new(3.0).unwrap();
    let ops = [
        JobOperation {
            settings: profile,
            tool: tool.clone(),
            items: vec![vec![rect(20.0, 20.0, 50.0, 30.0)]],
            own_tabs: Vec::new(),
        },
        JobOperation {
            settings: drill,
            tool: tool.clone(),
            items: vec![vec![rect(100.0, 30.0, 2.0, 2.0)]],
            own_tabs: Vec::new(),
        },
    ];
    let (_, text) = one_tool::one_tool_gcode("cnc_grbl_material_feeds.nc", &ops, 150.0);
    assert!(text.contains("M3 S11000"));
    assert!(text.contains("F1200") && text.contains("F400"));
    assert!(!text.contains("F800"), "no Default feed on MDF");
    let path = format!(
        "{}/tests/fixtures/cnc_grbl_material_feeds.nc",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::env::var_os("CURVYO_BLESS").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    assert!(
        std::fs::read_to_string(&path).unwrap() == text,
        "the golden"
    );
}
