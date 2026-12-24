//! `specs/x0k2-continue-job` criteria 2 to 4 (adrs X1): the pass starts of a real written job lie
//! on the first cut of each pass, in order, and the state before each one is the head over the
//! pass.
#![allow(clippy::unwrap_used, clippy::many_single_char_names)]

#[path = "support/round_trip.rs"]
mod round_trip;
use curvyo_cnc_core::{
    Depth, GcodeHeader, ItemOutline, JobOperation, MoveKind, OpKind, OperationSettings,
    OutputFormat, Side, Tool, build_job, move_lines, pass_starts,
};
use curvyo_document_core::{Length, Point, Vec2};
use round_trip::write_gcode;

fn rect(x: f64, y: f64, w: f64, h: f64) -> ItemOutline {
    let p = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
    ItemOutline {
        anchors: p
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: true,
    }
}

fn profile(depth: f64, items: Vec<Vec<ItemOutline>>) -> JobOperation {
    let tool = Tool::default_with_id("default");
    let mut settings = OperationSettings::new(OpKind::Profile, &tool, 10.0);
    settings.side = Side::Outside;
    settings.depth = Depth::new(depth).unwrap();
    JobOperation {
        settings,
        tool,
        items,
        own_tabs: Vec::new(),
    }
}

#[test]
fn every_pass_starts_on_its_first_cut_in_the_order_of_the_text() {
    let ops = [
        profile(6.0, vec![vec![rect(20.0, 20.0, 40.0, 30.0)]]),
        profile(4.0, vec![vec![rect(80.0, 20.0, 20.0, 20.0)]]),
    ];
    let safe = Length::from_mm(5.0);
    let job = build_job(&ops, Length::from_mm(150.0), safe);
    let tool = &ops[0].tool;
    let change = curvyo_cnc_core::ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page: "x0k2",
        tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    let text = write_gcode(&job, &header, OutputFormat::Grbl, tool.rpm);
    let lines = move_lines(&job, &header, OutputFormat::Grbl, tool.rpm);
    let starts = pass_starts(&job.moves, &lines);

    assert!(starts.len() >= 3, "{starts:?}");
    assert!(
        starts.windows(2).all(|w| w[0].line < w[1].line),
        "ascending"
    );
    let text_lines: Vec<&str> = text.lines().collect();
    for s in &starts {
        let at = text_lines[usize::try_from(s.line).unwrap() - 1];
        assert!(
            !at.starts_with("G0"),
            "line {} is a cut, not a rapid: {at}",
            s.line
        );
        assert!(s.pass >= 1);
    }
    for op in 0..2 {
        let passes: Vec<u32> = starts
            .iter()
            .filter(|s| s.operation == op)
            .map(|s| s.pass)
            .collect();
        assert!(!passes.is_empty(), "operation {op} has a pass start");
        assert_eq!(passes[0], 1, "an operation's first start is its pass 1");
    }
    let first_of_second = starts.iter().find(|s| s.operation == 1).unwrap().line;
    assert!(
        starts
            .iter()
            .filter(|s| s.operation == 0)
            .all(|s| s.line < first_of_second)
    );
    // Every start is a non-rapid move of the job.
    assert!(job.moves.iter().any(|m| m.kind != MoveKind::Rapid));
}

/// One operation of `kind` on a flat end mill over a 40 by 30 mm rectangle (a Drill: a 2 mm
/// hole), deep enough for several passes or pecks.
fn operation(kind: OpKind, depth: f64) -> JobOperation {
    let mut op = profile(depth, vec![vec![rect(20.0, 20.0, 40.0, 30.0)]]);
    op.settings = OperationSettings::new(kind, &op.tool, 60.0);
    op.settings.depth = Depth::new(depth).unwrap();
    if kind == OpKind::Drill {
        op.items = vec![vec![rect(30.0, 30.0, 2.0, 2.0)]];
    }
    op
}

#[test]
fn every_kind_of_operation_gives_ascending_starts_on_cutting_lines_from_pass_one() {
    for kind in [OpKind::Profile, OpKind::Pocket, OpKind::Drill, OpKind::Face] {
        let ops = [operation(kind, 6.0), operation(OpKind::Profile, 3.0)];
        let safe = Length::from_mm(5.0);
        let job = build_job(&ops, Length::from_mm(150.0), safe);
        let tool = &ops[0].tool;
        let change = curvyo_cnc_core::ToolChange::default_for(safe, Length::from_mm(60.0));
        let header = GcodeHeader {
            page: "x0k2",
            tool,
            safe,
            change: &change,
            program: &curvyo_library_core::ProgramLines::default(),
        };
        let text = write_gcode(&job, &header, OutputFormat::Grbl, tool.rpm);
        let lines = move_lines(&job, &header, OutputFormat::Grbl, tool.rpm);
        let starts = pass_starts(&job.moves, &lines);
        let text_lines: Vec<&str> = text.lines().collect();
        assert!(!starts.is_empty(), "{kind:?}");
        assert!(starts.windows(2).all(|w| w[0].line < w[1].line), "{kind:?}");
        for s in &starts {
            let at = text_lines[usize::try_from(s.line).unwrap() - 1];
            assert!(
                at.starts_with('G') && !at.starts_with("G0 "),
                "{kind:?}: {at}"
            );
        }
        for op in 0..2 {
            let first = starts.iter().find(|s| s.operation == op);
            assert_eq!(first.map(|s| s.pass), Some(1), "{kind:?} operation {op}");
        }
    }
}
