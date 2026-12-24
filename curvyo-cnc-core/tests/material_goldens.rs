//! `specs/hhhm-cnc-materials` criteria 3 and 24: a Profile on a CNC material runs the numbers
//! calculated for its cutter, the GRBL golden `cnc_grbl_material_derived.nc` (feed, spindle speed
//! and pass depths of MDF on a 2,000 to 24,000 rpm spindle; the connector tests run it on the
//! virtual GRBL), and the nine starters are pinned by a golden. `CURVYO_BLESS=1` rewrites both.
#![allow(clippy::unwrap_used)]

#[path = "support/round_trip.rs"]
mod round_trip;
use curvyo_cnc_core::{
    CncMaterial, Depth, FeedMmMin, Flutes, GcodeHeader, ItemOutline, JobOperation, NumberSource,
    OpKind, OperationSettings, OutputFormat, PageMaterial, Rpm, SafeRange, Tool, ToolChange,
    ToolDiameter, ToolKind, build_job, operation_numbers, starter,
};
use curvyo_document_core::{Length, Point, Vec2};
use round_trip::write_gcode;

fn rect(x: f64, y: f64, w: f64, h: f64) -> ItemOutline {
    ItemOutline {
        anchors: [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: true,
    }
}

fn mdf() -> CncMaterial {
    starter("builtin-mdf").unwrap()
}

fn cutter(d: f64, z: u64) -> Tool {
    let mut tool = Tool::new_of(ToolKind::Flat, "5a1c2e3f-4b5d-4e6f-8a9b-0c1d2e3f4a5b");
    tool.diameter = ToolDiameter::new(d).unwrap();
    tool.flutes = Flutes::new(z).unwrap();
    tool
}

fn page(material: &CncMaterial) -> PageMaterial<'_> {
    PageMaterial {
        name: Some(&material.name),
        material: Some(material),
        safe_range: SafeRange::DEFAULT,
    }
}

fn bless(path: &str, text: &str) {
    if std::env::var_os("CURVYO_BLESS").is_some() {
        std::fs::write(path, text).unwrap();
    }
    assert!(
        std::fs::read_to_string(path).unwrap() == text,
        "the golden {path}"
    );
}

/// A Profile of `tool` on MDF at the safe-range position `own` (`None`: the page's 25 %).
fn profile_on_mdf(tool: &Tool, own: Option<u64>, at: f64) -> JobOperation {
    let material = mdf();
    let mut settings = OperationSettings::new(OpKind::Profile, tool, 60.0);
    settings.depth = Depth::new(3.0).unwrap();
    settings.safe_range = own.and_then(SafeRange::new);
    let mut values = curvyo_cnc_core::builtin("generic-grbl-router")
        .unwrap()
        .values;
    values.spindle_min = Rpm::new(2_000).unwrap();
    values.spindle_max = Rpm::new(24_000).unwrap();
    values.max_rate = [FeedMmMin::new(6_000.0).unwrap(); 3];
    let numbers = operation_numbers(tool, &page(&material), &values, &settings);
    assert_eq!(numbers.source, NumberSource::Material);
    JobOperation {
        settings,
        tool: numbers.tool,
        items: vec![vec![rect(at, 20.0, 40.0, 30.0)]],
        own_tabs: Vec::new(),
    }
}

/// Criterion 24, `adrs.md` MR7, MR13: a Flat 4 mm of two flutes on MDF at the page's 25 % (24,000 rpm,
/// the spindle's maximum), then at its own 0 % (19,894 rpm) and its own 50 % (24,000 rpm again): `M3 S`
/// while the spindle runs, no tool change; the profile is a 2,000 to 24,000 rpm mill with 6,000 mm/min,
/// not the built-in router. The connectors run the golden on the virtual GRBL.
#[test]
fn c24_a_job_on_mdf_writes_the_calculated_feeds_speeds_and_pass_depths() {
    let four = cutter(4.0, 2);
    let ops = [
        profile_on_mdf(&four, None, 10.0),
        profile_on_mdf(&four, Some(0), 60.0),
        profile_on_mdf(&four, Some(50), 110.0),
    ];
    let safe = Length::from_mm(5.0);
    let job = build_job(&ops, Length::from_mm(150.0), safe);
    assert_eq!(
        job.speeds.iter().map(|r| r.get()).collect::<Vec<_>>(),
        [24_000, 19_894, 24_000]
    );
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page: "cnc_grbl_material_derived.nc",
        tool: &ops[0].tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    let text = write_gcode(&job, &header, OutputFormat::Grbl, ops[0].tool.rpm);
    let spindle: Vec<&str> = text.lines().filter(|l| l.starts_with("M3 S")).collect();
    // The start, then each operation's own speed with no tool change between them.
    assert_eq!(spindle, ["M3 S24000", "M3 S19894", "M3 S24000"], "{text}");
    for feed in ["F3600", "F1440", "F2387", "F955", "F4320", "F1728"] {
        assert!(text.contains(feed), "{feed} in {text}");
    }
    assert_eq!(job.changes(), 0);
    // Step-down 2 mm (half the diameter) over a depth of 3 mm: two equal passes of 1.5 mm.
    assert!(text.contains("Z-1.5") && text.contains("Z-3"), "{text}");
    bless(
        &format!(
            "{}/tests/fixtures/cnc_grbl_material_derived.nc",
            env!("CARGO_MANIFEST_DIR")
        ),
        &text,
    );
}

/// Criterion 3: the nine starters are plain data, pinned by a golden; a change needs a release
/// (and a re-bless). `CURVYO_BLESS=1` rewrites it.
#[test]
fn c3_the_starters_are_pinned_by_a_golden() {
    let all: Vec<serde_json::Value> = curvyo_cnc_core::starters()
        .iter()
        .map(|m| {
            let mut value = m.copy_json();
            value.as_object_mut().unwrap().remove("modified");
            value
        })
        .collect();
    let mut text = serde_json::to_string_pretty(&all).unwrap();
    text.push('\n');
    bless(
        &format!(
            "{}/tests/fixtures/materials/cnc_starters.json",
            env!("CARGO_MANIFEST_DIR")
        ),
        &text,
    );
}
