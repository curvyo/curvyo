//! `specs/bkdk-canonical-machine-interface` S1b-C20: a canonical job's `SubmitJobMap` names the
//! block each pass starts on, and the connector's translation puts that block on the line the
//! dialect-text job's pass starts on (`machine_formats_core::gcode::canonical::from_spindle_job_mapped`).
#![allow(clippy::unwrap_used)]

use curvyo_cnc_core::{
    Depth, GcodeHeader, ItemOutline, JobOperation, OpKind, OperationSettings, OutputFormat, Peck,
    Side, Tool, ToolChange, ToolKind, build_job, canonical_job_mapped, canonical_pass_starts,
    move_lines, pass_starts,
};
use curvyo_document_core::{Length, Point, Vec2};
use machine_formats_core::gcode::canonical::{self, Facts};

fn rect(x: f64, y: f64, w: f64, h: f64) -> ItemOutline {
    ItemOutline {
        anchors: [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: true,
    }
}

fn profile(tool: &Tool, depth: f64, at: f64) -> JobOperation {
    let mut settings = OperationSettings::new(OpKind::Profile, tool, 10.0);
    settings.side = Side::Outside;
    settings.depth = Depth::new(depth).unwrap();
    JobOperation {
        settings,
        tool: tool.clone(),
        items: vec![vec![rect(at, 20.0, 40.0, 30.0)]],
        own_tabs: Vec::new(),
    }
}

fn drill(tool: &Tool, holes: &[(f64, f64)]) -> JobOperation {
    let mut settings = OperationSettings::new(OpKind::Drill, tool, 60.0);
    settings.depth = Depth::new(4.0).unwrap();
    settings.peck = Peck::new(2.0).unwrap();
    JobOperation {
        settings,
        tool: tool.clone(),
        items: holes
            .iter()
            .map(|&(x, y)| vec![rect(x, y, 2.0, 2.0)])
            .collect(),
        own_tabs: Vec::new(),
    }
}

/// The pass starts of `ops` named by the canonical blocks, translated back to output lines, are
/// the pass starts of the dialect text.
fn assert_same_passes(ops: &[JobOperation], format: OutputFormat) -> usize {
    let safe = Length::from_mm(5.0);
    let job = build_job(ops, Length::from_mm(150.0), safe);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page: "map",
        tool: &ops[0].tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    let rpm = ops[0].tool.rpm;
    let dialect = pass_starts(&job.moves, &move_lines(&job, &header, format, rpm));

    let (built, starts) =
        canonical_job_mapped(&job, &header, rpm, &curvyo_cnc_core::JobData::default());
    assert_eq!(starts.len(), job.moves.len(), "one block per move");
    let written = canonical::write(&built.program);
    let blocks: Vec<usize> = starts.iter().map(|&k| written.lines[k] as usize).collect();
    let named = canonical_pass_starts(&job, &blocks);
    let parsed = canonical::parse(&written.text).unwrap();
    let out = canonical::write_dialect(
        &parsed,
        format.dialect().key(),
        &Facts::default(),
        &machine_formats_core::gcode::canonical::Setup::default(),
    )
    .unwrap();

    assert!(dialect.len() >= 3, "{dialect:?}");
    let text: Vec<&str> = out.text.lines().collect();
    let line_of = |block: u32| {
        out.line_map
            .iter()
            .position(|&line| line == block)
            .map(|k| u32::try_from(k + 1).unwrap())
    };
    let (mut drilled, mut plain) = (0, 0);
    for c in &named {
        let first = line_of(c.line).unwrap_or_else(|| {
            panic!(
                "{format:?}: block line {} has no output line: {c:?}\n{}\n{:?}",
                c.line, written.text, out.line_map
            )
        });
        if ops[c.operation].settings.kind == OpKind::Drill {
            // a Drill is named at its first hole, where the dialect text has a start per peck (or
            // none for a canned cycle): the block's first line moves the head to that hole
            let at = text[first as usize - 1];
            let x = "X101";
            assert!(at.contains(x), "first hole: line {first} is {at:?}");
            drilled += 1;
        } else {
            // a pass: the dialect text's start, line for line
            assert!(
                dialect
                    .iter()
                    .any(|d| (d.operation, d.pass, d.line) == (c.operation, c.pass, first)),
                "{:?}: operation {} pass {}: block line {} is output line {first}, not a start of {dialect:?}",
                format,
                c.operation,
                c.pass,
                c.line
            );
            plain += 1;
        }
    }
    // one entry per Drill, at its first hole (see `canonical_pass_starts`)
    assert_eq!(
        drilled,
        ops.iter()
            .filter(|o| o.settings.kind == OpKind::Drill)
            .count()
    );
    plain
}

#[test]
fn s1b_c20_the_blocks_of_the_passes_are_the_dialect_lines_of_the_passes() {
    let mill = Tool::default_with_id("default");
    let drill_tool = Tool::new_of(ToolKind::Drill, "5a1c2e3f-4b5d-4e6f-8a9b-0c1d2e3f4a5b");
    let one_tool = [profile(&mill, 6.0, 20.0), profile(&mill, 4.0, 80.0)];
    let two_tools = [
        profile(&mill, 4.0, 20.0),
        drill(&drill_tool, &[(100.0, 30.0), (120.0, 30.0), (140.0, 45.0)]),
    ];
    for format in [OutputFormat::Grbl, OutputFormat::LinuxCnc] {
        // plain passes: exactly the dialect text's starts
        let all = assert_same_passes(&one_tool, format);
        assert!(all >= 3);
        assert_same_passes(&two_tools, format);
    }
}
