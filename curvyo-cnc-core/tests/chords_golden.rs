//! The helix of a Bore as the G-code writers print it, the same bytes natively and in wasm
//! (`specs/s3ax-same-bytes-everywhere` criteria 6 and 7, ADR vtqk): the Generic dialect chords the
//! helix through `machine-formats-core`'s `chords.rs`, Duet and Mach3 keep flat arcs and chord only
//! the helical part. The fixtures are embedded with `include_str!` so the same comparison runs
//! natively and in Node on `wasm32-unknown-unknown`:
//!
//! ```text
//! cargo test --target wasm32-unknown-unknown -p curvyo-cnc-core --test chords_golden
//! ```
//!
//! `CURVYO_BLESS=1` rewrites the files natively (`bn46_operations` blesses `cnc_generic_bore.nc`
//! too); read the diff.
#![allow(clippy::unwrap_used, clippy::missing_panics_doc, missing_docs)]

use curvyo_cnc_core::{
    CncJob, Depth, GcodeHeader, ItemOutline, JobOperation, OpKind, OperationSettings, OutputFormat,
    StepDown, Tool, ToolChange, ToolDiameter, build_job, write_gcode,
};
use curvyo_document_core::{Length, Point, Vec2};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

const K: f64 = 0.552_284_749_830_793_4;

/// The 20 mm circle at (50, 50), as `bn46_operations` draws it.
fn circle() -> ItemOutline {
    let (cx, cy, r) = (50.0, 50.0, 10.0);
    let k = K * r;
    let at = |x: f64, y: f64, h: Vec2| (Point::new(x, y), Vec2::new(-h.x, -h.y), h);
    ItemOutline {
        anchors: vec![
            at(cx + r, cy, Vec2::new(0.0, k)),
            at(cx, cy + r, Vec2::new(-k, 0.0)),
            at(cx - r, cy, Vec2::new(0.0, -k)),
            at(cx, cy - r, Vec2::new(k, 0.0)),
        ],
        closed: true,
    }
}

/// The G-code of the Bore in `format`; `page` is the name in the header, as `bn46_operations` writes it.
fn bore_text(format: OutputFormat, page: &str) -> String {
    let mut tool = Tool::default_with_id("default");
    tool.diameter = ToolDiameter::new(6.0).unwrap();
    tool.step_down = StepDown::new(3.0).unwrap();
    let mut settings = OperationSettings::new(OpKind::Bore, &tool, 60.0);
    settings.depth = Depth::new(6.0).unwrap();
    let op = JobOperation {
        settings,
        tool,
        items: vec![vec![circle()]],
        own_tabs: Vec::new(),
    };
    let safe = Length::from_mm(5.0);
    let job: CncJob = build_job(std::slice::from_ref(&op), Length::from_mm(150.0), safe);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page,
        tool: &op.tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    write_gcode(&job, &header, format, op.tool.rpm)
}

/// Compares `text` with the embedded golden; natively `CURVYO_BLESS=1` rewrites the file first.
fn check(name: &str, golden: &str, text: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::var_os("CURVYO_BLESS").is_some() {
        let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        std::fs::write(path, text).unwrap();
        return;
    }
    assert!(golden == text, "{name} differs from its golden");
}

#[test]
fn the_generic_bore_chords_the_helix_into_the_same_bytes() {
    check(
        "cnc_generic_bore.nc",
        include_str!("fixtures/cnc_generic_bore.nc"),
        &bore_text(OutputFormat::Generic, "cnc_generic_bore.nc"),
    );
}

#[test]
fn the_duet_bore_is_the_same_bytes() {
    check(
        "cnc_duet_bore.g",
        include_str!("fixtures/cnc_duet_bore.g"),
        &bore_text(OutputFormat::Duet, "cnc_duet_bore.g"),
    );
}

#[test]
fn the_mach3_bore_is_the_same_bytes() {
    check(
        "cnc_mach3_bore.tap",
        include_str!("fixtures/cnc_mach3_bore.tap"),
        &bore_text(OutputFormat::Mach3, "cnc_mach3_bore.tap"),
    );
}
