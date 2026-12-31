//! `specs/0161-cnc-output` slice 15 (criteria 152, 153 and 155): a Pocket's passes run item by
//! item or grouped by tool without running a pass before an earlier pass of its item, the Edge
//! radius pass rounds the wall-to-floor corner with the ball's own radius, and the golden
//! `cnc_grbl_pocket_rounded.nc` reads back. The wall profile is the exact lowest Z the tools
//! reach along a line across the wall, from each move's tool shape (finding 4's alternative: no
//! raster). `CURVYO_BLESS=1` rewrites the golden.
#![allow(clippy::unwrap_used, clippy::float_cmp, clippy::many_single_char_names)]

#[path = "support/one_tool.rs"]
#[allow(dead_code)]
mod one_tool;

#[path = "support/round_trip.rs"]
mod round_trip;
use curvyo_cnc_core::height_map::ToolShape;
use curvyo_cnc_core::{
    CncJob, Depth, GcodeHeader, ItemOutline, JobOperation, Move, OpKind, OperationSettings,
    OutputFormat, Tool, ToolChange, ToolDiameter, ToolKind, build_job, grouped_order,
    pass_operations, pass_units,
};
use curvyo_document_core::{Length, Point, Vec2};
use round_trip::write_gcode;

/// The page height: page y maps to work y = 150 - y.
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

fn tool(kind: ToolKind, id: &str, d: f64) -> Tool {
    let mut t = Tool::new_of(kind, id);
    t.diameter = ToolDiameter::new(d).unwrap();
    t
}

/// A Pocket `depth` deep on `tools[0]` over `items`, with `edits` applied in order: `(pass,
/// field, text)`, pass `usize::MAX` adds a pass.
fn pocket(
    items: Vec<Vec<ItemOutline>>,
    tools: &[Tool],
    depth: f64,
    edits: &[(usize, &str, &str)],
) -> JobOperation {
    let mut s = OperationSettings::new(OpKind::Pocket, &tools[0], 60.0);
    s.depth = Depth::new(depth).unwrap();
    for &(pass, field, text) in edits {
        s = if pass == usize::MAX {
            s.add_pass()
        } else {
            s.edit_pass(pass, field, text, tools, 60.0).unwrap()
        };
    }
    JobOperation {
        settings: s,
        tool: tools[0].clone(),
        items,
        own_tabs: Vec::new(),
    }
}

/// The job operations of the multi-pass `op` on a page of `tools`, grouped by tool or not.
fn operations(op: &JobOperation, tools: &[Tool], group: bool) -> Vec<JobOperation> {
    let s = &op.settings;
    let passes: Vec<(OperationSettings, Tool)> = (0..=s.passes.len())
        .map(|k| {
            let p = s.pass_settings(k).unwrap();
            let mut t = tools.iter().find(|t| t.id == p.tool).unwrap().clone();
            if let Some(step) = p.step_down {
                t.step_down = step;
            }
            (p, t)
        })
        .collect();
    let units = pass_units(&passes, s.depth);
    let ops = pass_operations(op, &units, group);
    if !group {
        return ops.into_iter().map(|p| p.operation).collect();
    }
    let keys: Vec<(usize, usize, &str)> = ops
        .iter()
        .map(|p| (0, p.unit, p.operation.tool.id.as_str()))
        .collect();
    grouped_order(&keys, &[])
        .into_iter()
        .map(|i| ops[i].operation.clone())
        .collect()
}

fn job(ops: &[JobOperation]) -> CncJob {
    build_job(ops, Length::from_mm(H), Length::from_mm(5.0))
}

/// Criterion 153's example: a 40 x 40 mm pocket 10 mm deep at page (20, 20); Rough with a 10 mm
/// flat mill (Offset -0.5, Leave 0.3), Floor with the same (Offset 0, Leave 0), Edge radius with
/// the ball `ball`.
fn rounded(ball: Tool) -> (JobOperation, Vec<Tool>) {
    let tools = vec![tool(ToolKind::Flat, "f10", 10.0), ball];
    let op = pocket(
        vec![vec![rect(20.0, 20.0, 40.0, 40.0)]],
        &tools,
        10.0,
        &[
            (0, "offset_mm", "-0.5"),
            (0, "leave_mm", "0.3"),
            (usize::MAX, "", ""),
            (1, "offset_mm", "0"),
            (1, "leave_mm", "0"),
            (usize::MAX, "", ""),
            (2, "kind", "edge"),
        ],
    );
    (op, tools)
}

/// The lowest Z any tool of `ops` reaches at work `(x, y)` along the chorded `moves`.
fn lowest(moves: &[Move], ops: &[JobOperation], x: f64, y: f64) -> f64 {
    let mut low = f64::MAX;
    let mut at = [0.0, 0.0, 0.0];
    for m in moves {
        let to = [m.to.x(), m.to.y(), m.to.z()];
        let shape = ToolShape::of(&ops[m.operation].tool);
        let r = shape.radius();
        let steps =
            if (at[2] - to[2]).abs() < 1e-9 || libm::hypot(at[0] - to[0], at[1] - to[1]) < 1e-9 {
                0
            } else {
                200
            };
        let mut reach = |a: [f64; 3], b: [f64; 3]| {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len2 = dx * dx + dy * dy;
            let t = if len2 < 1e-18 {
                0.0
            } else {
                (((x - a[0]) * dx + (y - a[1]) * dy) / len2).clamp(0.0, 1.0)
            };
            let d = libm::hypot(x - a[0] - t * dx, y - a[1] - t * dy);
            if d <= r {
                let z = a[2].min(b[2]);
                low = low.min(z + shape.profile(d).unwrap());
            }
        };
        if steps == 0 {
            reach(at, to);
        } else {
            for k in 0..steps {
                let p = |k: f64| {
                    let f = k / f64::from(steps);
                    [
                        at[0] + (to[0] - at[0]) * f,
                        at[1] + (to[1] - at[1]) * f,
                        at[2] + (to[2] - at[2]) * f,
                    ]
                };
                reach(p(f64::from(k)), p(f64::from(k + 1)));
            }
        }
        at = to;
    }
    low
}

/// Criterion 153: across the left wall at the pocket's middle, the profile is the quarter round
/// of `r` from the wall to `r` inside it, then the floor, flat.
fn assert_round(ball: Tool, r: f64) {
    let (op, tools) = rounded(ball);
    let ops = operations(&op, &tools, false);
    let j = job(&ops);
    let moves = one_tool::chords(&j.moves);
    let y = H - 40.0;
    let mut worst_round: f64 = 0.0;
    let mut worst_floor: f64 = 0.0;
    for k in 1..=2_000 {
        let x = 20.0 + f64::from(k) * 0.01;
        let z = lowest(&moves, &ops, x, y);
        if x <= 20.0 + r {
            let u = 20.0 + r - x;
            let want = -10.0 + r - (r * r - u * u).max(0.0).sqrt();
            worst_round = worst_round.max((z - want).abs());
        } else {
            worst_floor = worst_floor.max((z + 10.0).abs());
        }
    }
    assert!(
        worst_round <= 0.05,
        "R {r}: the round is {worst_round} mm off"
    );
    assert!(
        worst_floor <= 0.02,
        "R {r}: the floor is {worst_floor} mm off flat"
    );
}

#[test]
fn c153_the_edge_radius_pass_rounds_the_corner_with_the_ball_s_radius() {
    assert_round(tool(ToolKind::Ball, "b6", 6.0), 3.0);
    // Swapping the ball for an 8 mm one gives R 4 with no other edit.
    assert_round(tool(ToolKind::Ball, "b8", 8.0), 4.0);
}

/// The tools of `j`'s runs, in order.
fn run_tools(j: &CncJob) -> Vec<String> {
    j.runs.iter().map(|r| r.tool.id.clone()).collect()
}

#[test]
fn c152_passes_run_item_by_item_or_grouped_by_tool_in_their_order() {
    let tools = vec![
        tool(ToolKind::Flat, "t10", 10.0),
        tool(ToolKind::Flat, "t6", 6.0),
    ];
    let items = vec![
        vec![rect(20.0, 20.0, 30.0, 30.0)],
        vec![rect(70.0, 20.0, 30.0, 30.0)],
    ];
    let op = pocket(
        items.clone(),
        &tools,
        6.0,
        &[(usize::MAX, "", ""), (1, "tool", "t6")],
    );
    // Without Group by tool each item's passes finish before the next item starts.
    let plain = job(&operations(&op, &tools, false));
    assert_eq!(run_tools(&plain), ["t10", "t6", "t10", "t6"]);
    // With it both Rough passes, then both Floor passes: one change.
    let grouped = job(&operations(&op, &tools, true));
    assert_eq!(run_tools(&grouped), ["t10", "t6"]);
    assert_eq!(grouped.changes(), 1);
    // Rough T1, Floor T2, Edge T1 (T1 a ball): two changes, Edge never before Floor.
    let tools = vec![
        tool(ToolKind::Ball, "t1", 6.0),
        tool(ToolKind::Flat, "t2", 6.0),
    ];
    let op = pocket(
        items,
        &tools,
        6.0,
        &[
            (usize::MAX, "", ""),
            (1, "tool", "t2"),
            (usize::MAX, "", ""),
            (2, "kind", "edge"),
            (2, "tool", "t1"),
        ],
    );
    let ops = operations(&op, &tools, true);
    let order: Vec<(usize, bool)> = ops
        .iter()
        .map(|o| {
            let u = o.settings.unit.unwrap();
            (u.pass, u.edge)
        })
        .collect();
    // Rough and Floor each split at the corner of the Edge pass (CN58).
    assert_eq!(
        order,
        [(0, false), (0, false), (1, false), (1, false), (2, true)]
    );
    let grouped = job(&ops);
    assert_eq!(run_tools(&grouped), ["t1", "t2", "t1"]);
    assert_eq!(grouped.changes(), 2);
}

#[test]
fn c155_the_rounded_pocket_golden_reads_back_with_its_tool_change() {
    let (op, tools) = rounded(tool(ToolKind::Ball, "b6", 6.0));
    let ops = operations(&op, &tools, false);
    let j = job(&ops);
    let safe = Length::from_mm(5.0);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page: "Rounded pocket",
        tool: &ops[0].tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    let text = write_gcode(&j, &header, OutputFormat::Grbl, ops[0].tool.rpm);
    let path = format!(
        "{}/tests/fixtures/cnc_grbl_pocket_rounded.nc",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::env::var_os("CURVYO_BLESS").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap();
    assert!(
        want == text,
        "cnc_grbl_pocket_rounded.nc differs from its golden"
    );
    assert_eq!(j.changes(), 1);
    assert_eq!(text.matches("\nM0\n").count(), 1);
    let read = one_tool::gcode_read::read(&text);
    let written = one_tool::gcode_read::points(&read.segs, 0.001);
    let built = one_tool::ends(&j.moves);
    // Every built move lies on the written path (the change's own moves lie beside the job's).
    let (d, at) = one_tool::gcode_read::farthest(&built, &written);
    assert!(d <= 0.01, "read back {d} mm off at {at:?}");
}
