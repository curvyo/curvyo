//! `specs/0161-cnc-output` slice 6 (criteria 71 to 76, 80): several tools in one job, the run
//! order with Group by tool and the Tool order, the tool numbers, and the GRBL goldens
//! `cnc_grbl_tool_change.nc`, `cnc_grbl_tool_change_probe.nc` and `cnc_grbl_tool_order.nc`.
//! `CURVYO_BLESS=1` rewrites the goldens.
#![allow(clippy::unwrap_used, clippy::float_cmp, clippy::many_single_char_names)]

#[path = "support/round_trip.rs"]
mod round_trip;
use curvyo_cnc_core::{
    CncJob, GcodeHeader, ItemOutline, JobOperation, MAX_LINE, OpKind, OperationSettings,
    OutputFormat, Tool, ToolChange, build_job, builtin_tool, run_order,
};
use curvyo_document_core::{Length, Point, Vec2};
use round_trip::write_gcode;

const K: f64 = 0.552_284_749_830_793_4;
const H: f64 = 150.0;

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

fn circle(cx: f64, cy: f64, r: f64) -> ItemOutline {
    let k = K * r;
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

fn flat() -> Tool {
    builtin_tool("builtin-flat-3-175").unwrap()
}

fn drill() -> Tool {
    builtin_tool("builtin-drill-3").unwrap()
}

fn op(kind: OpKind, tool: Tool, items: Vec<Vec<ItemOutline>>) -> JobOperation {
    let mut settings = OperationSettings::new(kind, &tool, 60.0);
    settings.tool.clone_from(&tool.id);
    JobOperation {
        settings,
        tool,
        items,
        own_tabs: Vec::new(),
    }
}

/// Criterion 71's example: three 5 mm circles in a Drill with Drill 3 mm, a 50 x 30 mm rectangle
/// in a Profile Outside with Flat 3.175 mm.
fn drill_and_profile() -> Vec<JobOperation> {
    let holes = (0..3)
        .map(|i| vec![circle(100.0 + 15.0 * f64::from(i), 40.0, 2.5)])
        .collect();
    vec![
        op(OpKind::Drill, drill(), holes),
        op(
            OpKind::Profile,
            flat(),
            vec![vec![rect(20.0, 20.0, 50.0, 30.0)]],
        ),
    ]
}

/// Criterion 73's list: Profile 1 (Flat 3.175 mm), Drill 1 (Drill 3 mm), Pocket 1 (Flat).
fn three_operations() -> Vec<JobOperation> {
    vec![
        op(
            OpKind::Profile,
            flat(),
            vec![vec![rect(20.0, 20.0, 50.0, 30.0)]],
        ),
        op(OpKind::Drill, drill(), vec![vec![circle(110.0, 40.0, 1.5)]]),
        op(
            OpKind::Pocket,
            flat(),
            vec![vec![rect(30.0, 80.0, 20.0, 20.0)]],
        ),
    ]
}

/// The operations of `ops` in run order, the job and its G-code with `change`.
fn run(
    ops: &[JobOperation],
    group: bool,
    stored: &[String],
    change: &ToolChange,
) -> (Vec<usize>, CncJob, String) {
    let ids: Vec<&str> = ops.iter().map(|op| op.tool.id.as_str()).collect();
    let order = run_order(&ids, group, stored);
    let ran: Vec<JobOperation> = order.iter().map(|&i| ops[i].clone()).collect();
    let safe = Length::from_mm(5.0);
    let job = build_job(&ran, Length::from_mm(H), safe);
    let header = GcodeHeader {
        page: "Tool changes",
        tool: &ran[0].tool,
        safe,
        change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    let text = write_gcode(&job, &header, OutputFormat::Grbl, job.runs[0].tool.rpm);
    (order, job, text)
}

fn change(probe: bool) -> ToolChange {
    let mut c = ToolChange::default_for(Length::from_mm(5.0), Length::from_mm(60.0));
    c.probe = probe;
    c
}

fn golden(name: &str, text: &str) {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("CURVYO_BLESS").is_some() {
        std::fs::write(&path, text).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap();
    assert!(want == text, "{name} differs from its golden");
    for line in text.lines() {
        assert!(line.len() <= MAX_LINE, "{line}");
        let code = line.split('(').next().unwrap();
        assert!(!code.contains(['?', '!', '~', '%']), "{line}");
    }
}

#[test]
fn c71_c75_two_tools_export_one_file_with_one_manual_change() {
    let (_, job, text) = run(&drill_and_profile(), false, &[], &change(false));
    assert_eq!(job.changes(), 1);
    assert_eq!(text.matches("\nM0\n").count(), 1);
    let at = text.find("(Tool change: T2 Flat 3.175 mm)\nM0\n").unwrap();
    let before: Vec<&str> = text[..at].lines().rev().take(2).collect();
    assert_eq!(before, ["G0 Z30", "M5"], "M5, then up to the Change height");
    let after: Vec<&str> = text[at..].lines().skip(2).take(3).collect();
    assert_eq!(after, ["M3 S12000", "G4 P3", "G0 Z5"]);
    assert!(text.contains("(T1: Drill 3 mm)\n(T2: Flat 3.175 mm, 2 flutes)\n"));
    assert_eq!(text.matches("M3 S").count(), 2);
    let (_, _, again) = run(&drill_and_profile(), false, &[], &change(false));
    assert!(again == text, "two exports are byte-identical");
    golden("cnc_grbl_tool_change.nc", &text);
}

#[test]
fn c76_the_probe_re_zeroes_z_between_two_pauses() {
    let (_, _, text) = run(&drill_and_profile(), false, &[], &change(true));
    let at = text
        .find("(Tool change: T2 Flat 3.175 mm. Fit the probe clip.)\nM0\n")
        .unwrap();
    let after: Vec<&str> = text[at..].lines().skip(2).take(8).collect();
    assert_eq!(
        after,
        [
            "G91 G38.2 Z-25 F50",
            "G90",
            "G10 L20 P0 Z10",
            "G0 Z5",
            "(Remove the probe clip.)",
            "M0",
            "M3 S12000",
            "G4 P3",
        ],
        "{text}"
    );
    assert_eq!(text.matches("\nM0\n").count(), 2);
    golden("cnc_grbl_tool_change_probe.nc", &text);
}

#[test]
fn c72_c73_c74_grouping_and_the_tool_order_decide_runs_and_numbers() {
    let ops = three_operations();
    let (order, job, _) = run(&ops, false, &[], &change(false));
    assert_eq!(order, [0, 1, 2]);
    assert_eq!(job.changes(), 2, "off: the list with two changes");
    let numbers: Vec<usize> = job.runs.iter().map(|r| r.number).collect();
    assert_eq!(numbers, [1, 2, 1]);
    let (order, job, _) = run(&ops, true, &[], &change(false));
    assert_eq!(order, [0, 2, 1], "on: Profile 1, Pocket 1, Drill 1");
    assert_eq!(job.changes(), 1);
    let dragged = vec![drill().id, flat().id];
    let (order, job, text) = run(&ops, true, &dragged, &change(false));
    assert_eq!(order, [1, 0, 2], "Drill 1 runs first");
    assert_eq!(job.runs[0].number, 1);
    assert_eq!(job.runs[0].tool.id, drill().id, "and is T1");
    assert!(text.contains("(T1: Drill 3 mm)"));
    golden("cnc_grbl_tool_order.nc", &text);
}
