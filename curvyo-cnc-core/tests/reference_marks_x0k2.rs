//! `specs/x0k2-continue-job` criterion 39 (adrs X14, mill half): the two spots of a mill job in the
//! written G-code, with and without marks, in every writer path; the pass starts and the marks'
//! lines. `CURVYO_BLESS=1` rewrites the goldens.
#![allow(clippy::unwrap_used, clippy::many_single_char_names)]

#[path = "support/round_trip.rs"]
mod round_trip;
use curvyo_cnc_core::{
    ChangeSetup, Clearance, CncJob, Depth, GcodeHeader, ItemOutline, JobOperation, KeepOut, Level,
    MachineXy, MachineZ, Measure, MoveKind, OpKind, OperationSettings, OutputFormat,
    ProbeFeedMmMin, RaiseOver, Side, SpinDownS, StockTop, Tool, ToolChange, Top, WorkPoint, WorkXy,
    build_job, builtin_tool, default_travel, move_lines, pass_starts, raise_over_fixtures,
    with_marks,
};
use curvyo_document_core::{Length, Point, Vec2};
use round_trip::{write_gcode, write_gcode_setup};

const HEIGHT: f64 = 150.0;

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

fn hole(cx: f64, cy: f64, r: f64) -> ItemOutline {
    let k = 0.552_284_749_830_793_4 * r;
    let a = |x: f64, y: f64, h: Vec2| (Point::new(x, y), Vec2::new(-h.x, -h.y), h);
    ItemOutline {
        anchors: vec![
            a(cx + r, cy, Vec2::new(0.0, k)),
            a(cx, cy + r, Vec2::new(-k, 0.0)),
            a(cx - r, cy, Vec2::new(0.0, -k)),
            a(cx, cy - r, Vec2::new(k, 0.0)),
        ],
        closed: true,
    }
}

fn op(kind: OpKind, tool: Tool, items: Vec<Vec<ItemOutline>>) -> JobOperation {
    let mut settings = OperationSettings::new(kind, &tool, 10.0);
    settings.tool.clone_from(&tool.id);
    settings.side = Side::Outside;
    settings.depth = Depth::new(3.0).unwrap();
    JobOperation {
        settings,
        tool,
        items,
        own_tabs: Vec::new(),
    }
}

fn one_tool() -> Vec<JobOperation> {
    vec![op(
        OpKind::Profile,
        builtin_tool("builtin-flat-3-175").unwrap(),
        vec![vec![rect(50.0, 40.0, 40.0, 30.0)]],
    )]
}

/// A drill first, then a flat end mill: two tools, the first one drilling.
fn drill_first() -> Vec<JobOperation> {
    vec![
        op(
            OpKind::Drill,
            builtin_tool("builtin-drill-3").unwrap(),
            (0..2)
                .map(|i| vec![hole(100.0 + 15.0 * f64::from(i), 40.0, 1.5)])
                .collect(),
        ),
        op(
            OpKind::Profile,
            builtin_tool("builtin-flat-3-175").unwrap(),
            vec![vec![rect(20.0, 70.0, 50.0, 30.0)]],
        ),
    ]
}

fn centres() -> [WorkPoint; 2] {
    [
        WorkPoint::mm(10.0, 20.0, 0.0),
        WorkPoint::mm(130.0, 120.0, 0.0),
    ]
}

fn marked(job: &CncJob, ops: &[JobOperation]) -> CncJob {
    let first = &ops[0];
    with_marks(
        job,
        centres(),
        safe(),
        first.settings.plunge.unwrap_or(first.tool.plunge),
    )
}

fn header<'a>(ops: &'a [JobOperation], change: &'a ToolChange) -> GcodeHeader<'a> {
    GcodeHeader {
        page: "marks",
        tool: &ops[0].tool,
        safe: Length::from_mm(5.0),
        change,
        program: Box::leak(Box::new(curvyo_library_core::ProgramLines::default())),
    }
}

fn plain_text(job: &CncJob, ops: &[JobOperation], format: OutputFormat) -> String {
    let change = ToolChange::default_for(Length::from_mm(5.0), Length::from_mm(60.0));
    write_gcode(job, &header(ops, &change), format, ops[0].tool.rpm)
}

fn golden(name: &str, text: &str) {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("CURVYO_BLESS").is_some() {
        std::fs::write(&path, text).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap();
    assert!(want == text, "{name} differs from its golden");
}

fn safe() -> Length {
    Length::from_mm(5.0)
}

#[test]
fn a_job_without_marks_writes_what_it_always_wrote() {
    let ops = one_tool();
    let job = build_job(&ops, Length::from_mm(HEIGHT), safe());
    assert_eq!(job.marks, None);
    golden(
        "cnc_grbl_reference_marks_off.nc",
        &plain_text(&job, &ops, OutputFormat::Grbl),
    );
}

#[test]
fn a_job_with_marks_cuts_two_spots_with_the_first_tool_before_the_first_cut() {
    let ops = one_tool();
    let job = marked(&build_job(&ops, Length::from_mm(HEIGHT), safe()), &ops);
    let text = plain_text(&job, &ops, OutputFormat::Grbl);
    golden("cnc_grbl_reference_marks.nc", &text);
    let lines: Vec<&str> = text.lines().collect();
    let spindle = lines.iter().position(|l| l.starts_with("M3 S")).unwrap();
    let first_spot = lines.iter().position(|l| l.contains("X10 Y20")).unwrap();
    let first_cut = lines
        .iter()
        .position(|l| {
            l.starts_with("G1")
                && !l.contains("X10 ")
                && !l.contains("X130 ")
                && !l.contains("Z-0.3")
        })
        .unwrap();
    assert!(spindle < first_spot && first_spot < first_cut, "{text}");
    assert_eq!(
        lines.iter().filter(|l| l.contains("Z-0.3")).count(),
        2,
        "two spots of 0.3 mm"
    );
}

#[test]
fn the_marks_lines_end_before_the_first_pass_start() {
    let ops = one_tool();
    let job = marked(&build_job(&ops, Length::from_mm(HEIGHT), safe()), &ops);
    let change = ToolChange::default_for(safe(), Length::from_mm(60.0));
    let h = header(&ops, &change);
    let lines = move_lines(&job, &h, OutputFormat::Grbl, ops[0].tool.rpm);
    let marks = job.marks.unwrap();
    let (first, last) = (lines[marks.first], lines[marks.last]);
    let text = plain_text(&job, &ops, OutputFormat::Grbl);
    let at = |n: usize| text.lines().nth(n - 1).unwrap();
    assert!(
        at(first).starts_with("G0") && at(first).contains("X10"),
        "{}",
        at(first)
    );
    assert!(
        at(last).starts_with("G0") && at(last).contains("Z5"),
        "{}",
        at(last)
    );
    let starts = pass_starts(&job.moves, &lines);
    assert_ne!(starts.len(), 0);
    assert!(
        starts
            .iter()
            .all(|s| usize::try_from(s.line).unwrap() > last),
        "a spot is no pass: {starts:?} after line {last}"
    );
    assert!(
        job.moves[marks.first..=marks.last]
            .iter()
            .all(|m| m.kind != MoveKind::Cut)
    );
}

#[test]
fn a_drill_first_with_a_canned_cycle_still_gets_plain_spots() {
    let ops = drill_first();
    let job = marked(&build_job(&ops, Length::from_mm(HEIGHT), safe()), &ops);
    let text = plain_text(&job, &ops, OutputFormat::GrblHal);
    golden("cnc_grblhal_reference_marks_drill_first.nc", &text);
    let spots = text
        .lines()
        .filter(|l| l.contains("Z-0.3") && !l.contains("G8"))
        .count();
    assert_eq!(spots, 2, "{text}");
    assert!(
        text.contains("G81") || text.contains("G83"),
        "the drill still cycles"
    );
}

#[test]
fn a_sensor_job_cuts_its_spots_after_the_reference_run_with_the_spindle_on() {
    let ops = drill_first();
    let job = marked(&build_job(&ops, Length::from_mm(HEIGHT), safe()), &ops);
    let safe_z = MachineZ::new(-5.0).unwrap();
    let xy = |x, y| MachineXy::new(x, y).unwrap();
    let setup = ChangeSetup {
        safe_z,
        change_at: Some(xy(-10.0, -10.0)),
        spin_down: SpinDownS::new(2.0).unwrap(),
        measure: Measure::Sensor {
            at: xy(-30.0, -40.0),
            top: MachineZ::new(-50.0).unwrap(),
        },
        probe_feed: ProbeFeedMmMin::new(100.0).unwrap(),
        max_probe_travel: default_travel(safe_z, -60.0, 0.0),
        route: vec![xy(-60.0, -10.0), xy(-60.0, -40.0)],
    };
    let stock = StockTop {
        min: WorkXy::new(0.0, 0.0).unwrap(),
        max: WorkXy::new(200.0, 150.0).unwrap(),
    };
    let change = ToolChange::default_for(safe(), Length::from_mm(60.0));
    let written = write_gcode_setup(
        &job,
        &header(&ops, &change),
        &setup,
        Some(&stock),
        OutputFormat::Grbl,
        ops[0].tool.rpm,
    );
    golden("cnc_grbl_reference_marks_sensor.nc", &written.text);
    let lines: Vec<&str> = written.text.lines().collect();
    let spindle = lines.iter().position(|l| l.starts_with("M3 S")).unwrap();
    let first_plunge = lines.iter().position(|l| l.contains("Z-0.3")).unwrap();
    assert!(
        spindle < first_plunge,
        "the spindle runs before the first spot"
    );
    let marks = job.marks.unwrap();
    // The reference run already brought the head over the first spot, so the span begins at the
    // spindle start and ends on the lift after the second spot.
    let (first, last) = (
        written.move_lines[marks.first],
        written.move_lines[marks.last],
    );
    assert!(first <= first_plunge + 1, "{first} {first_plunge}");
    assert!(last > first_plunge + 3, "{last}");
    assert!(
        written
            .text
            .lines()
            .nth(last - 1)
            .unwrap()
            .starts_with("G0 Z5")
    );
}

#[test]
fn raise_over_fixtures_lifts_the_spots_rapids_of_a_drill_first_job_in_a_canned_dialect() {
    let ops = drill_first();
    let job = marked(&build_job(&ops, Length::from_mm(HEIGHT), safe()), &ops);
    // A clamp across the diagonal from spot 1 (10, 20) to spot 2 (130, 120).
    let keep = [KeepOut {
        id: "Clamp".into(),
        name: "Clamp".into(),
        footprint: vec![[60.0, 0.0], [80.0, 0.0], [80.0, HEIGHT], [60.0, HEIGHT]],
        top: Top::Known(Level::new(20.0).unwrap()),
    }];
    let raised = raise_over_fixtures(
        &job,
        &RaiseOver {
            keep_out: &keep,
            clearance: Clearance::for_tool(1.5),
            retract: Level::new(5.0).unwrap(),
            leave_drills: true,
            z_top: Some(Level::new(60.0).unwrap()),
        },
    );
    let marks = raised.marks.unwrap();
    assert!(
        raised.moves[..=marks.last]
            .iter()
            .any(|m| m.kind == MoveKind::Rapid && (m.to.z() - 25.0).abs() < 1e-9),
        "the rapid from spot 1 to spot 2 hops over the clamp"
    );
}
