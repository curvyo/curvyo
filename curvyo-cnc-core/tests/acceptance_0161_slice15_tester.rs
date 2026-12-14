//! `specs/0161-cnc-output` slice 15, criteria 151 to 153, 156 and 158, edge cases the
//! implementer's tests leave open: a Pocket brought back to one pass is the Pocket it was; a
//! tool too big for the pocket, an Edge radius pass on a flat mill and a pass whose tool is gone
//! never panic and never refuse the operation; the Tool order never puts a pass before an
//! earlier pass of its item.
#![allow(clippy::unwrap_used, clippy::float_cmp, clippy::many_single_char_names)]

use curvyo_cnc_core::{
    CncJob, GcodeHeader, ItemOutline, JobOperation, OpKind, OperationSettings, OutputFormat, Tool,
    ToolChange, ToolDiameter, ToolKind, build_job, grouped_order, pass_operations, pass_units,
    write_gcode,
};
use curvyo_document_core::{Length, Point, Vec2};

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

fn op_of(s: OperationSettings, tools: &[Tool], size: f64) -> JobOperation {
    JobOperation {
        settings: s,
        tool: tools[0].clone(),
        items: vec![vec![rect(20.0, 20.0, size, size)]],
        own_tabs: Vec::new(),
    }
}

/// The job operations of `op` as the page runs them (units of its passes, item by item).
fn operations(op: &JobOperation, tools: &[Tool]) -> Vec<JobOperation> {
    let s = &op.settings;
    let passes: Vec<(OperationSettings, Tool)> = (0..=s.passes.len())
        .map(|k| {
            let p = s.pass_settings(k).unwrap();
            // A tool that is gone from the page runs as the pass's first tool, as the page's
            // own lookup does not panic either.
            let t = tools
                .iter()
                .find(|t| t.id == p.tool)
                .unwrap_or(&tools[0])
                .clone();
            (p, t)
        })
        .collect();
    let units = pass_units(&passes, s.depth);
    pass_operations(op, &units, false)
        .into_iter()
        .map(|p| p.operation)
        .collect()
}

fn gcode(j: &CncJob, ops: &[JobOperation]) -> String {
    let safe = Length::from_mm(5.0);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page: "Passes",
        tool: &ops[0].tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    write_gcode(j, &header, OutputFormat::Grbl, ops[0].tool.rpm)
}

fn job(ops: &[JobOperation]) -> CncJob {
    build_job(ops, Length::from_mm(150.0), Length::from_mm(5.0))
}

/// Criteria 151 and 156 (the guard): a Pocket that grew a pass and lost it again, by delete or
/// by move-then-delete, stores `passes: []` and is byte-identical to the Pocket it was.
#[test]
fn c151_c156_a_pocket_deleted_down_to_one_pass_is_the_pocket_it_was() {
    let tools = vec![
        tool(ToolKind::Flat, "f6", 6.0),
        tool(ToolKind::Ball, "b6", 6.0),
    ];
    let one = OperationSettings::new(OpKind::Pocket, &tools[0], 60.0);
    assert_eq!(one.passes_value(), serde_json::json!([]));
    assert_eq!(one.pass_list().len(), 1);

    let two = one.add_pass();
    assert_eq!(two.pass_list().len(), 2);
    assert_eq!(two.passes_value().as_array().unwrap().len(), 1);
    // The last pass cannot be deleted away.
    assert!(one.delete_pass(0).is_none());
    // Delete the copy.
    let back = two.delete_pass(1).unwrap();
    assert_eq!(back.passes_value(), serde_json::json!([]));
    assert_eq!(back, one);
    // Move the copy to the top, then delete the (old) first: still one pass.
    let moved = two.move_pass(1, 0).unwrap();
    let back = moved.delete_pass(1).unwrap();
    assert_eq!(back.passes_value(), serde_json::json!([]));
    assert_eq!(back.pass_list().len(), 1);

    let a = operations(&op_of(one.clone(), &tools, 40.0), &tools);
    let b = operations(&op_of(two.delete_pass(1).unwrap(), &tools, 40.0), &tools);
    assert_eq!(gcode(&job(&a), &a), gcode(&job(&b), &b));
    // And it equals the Pocket cut without any pass machinery.
    let plain = vec![op_of(one, &tools, 40.0)];
    assert_eq!(gcode(&job(&plain), &plain), gcode(&job(&a), &a));
}

/// Criterion 151: a pass can be reordered and Add pass copies the last pass.
#[test]
fn c151_add_pass_copies_the_last_pass_and_move_keeps_every_pass() {
    let tools = vec![
        tool(ToolKind::Flat, "f10", 10.0),
        tool(ToolKind::Flat, "f6", 6.0),
    ];
    let s = OperationSettings::new(OpKind::Pocket, &tools[0], 60.0)
        .add_pass()
        .edit_pass(1, "tool", "f6", &tools, 60.0)
        .unwrap()
        .add_pass();
    let list = s.pass_list();
    assert_eq!(list.len(), 3);
    assert_eq!(list[2].tool, "f6", "copied from the last pass");
    assert_eq!(list[2].name, "Edge");
    let moved = s.move_pass(0, 2).unwrap();
    let names: Vec<_> = moved.pass_list().iter().map(|p| p.name.clone()).collect();
    assert_eq!(names, ["Floor", "Edge", "Rough"]);
    assert!(s.move_pass(0, 3).is_none());
}

/// A tool far bigger than the pocket: no panic, the other passes still cut.
#[test]
fn c151_a_tool_too_big_for_the_pocket_never_panics_or_refuses() {
    let tools = vec![
        tool(ToolKind::Flat, "f6", 6.0),
        tool(ToolKind::Flat, "f40", 25.0),
        tool(ToolKind::Ball, "b40", 25.0),
    ];
    let s = OperationSettings::new(OpKind::Pocket, &tools[0], 60.0)
        .add_pass()
        .edit_pass(1, "tool", "f40", &tools, 60.0)
        .unwrap()
        .add_pass()
        .edit_pass(2, "kind", "edge", &tools, 60.0)
        .unwrap();
    assert_eq!(s.pass_list()[2].tool, "b40");
    let ops = operations(&op_of(s, &tools, 8.0), &tools);
    let j = job(&ops);
    // The 6 mm pass cuts the 8 mm square; the 40 mm passes cut nothing.
    assert!(
        j.moves
            .iter()
            .any(|m| ops[m.operation].tool.id == "f6" && m.to.z() < 0.0),
        "the pass that fits still cuts"
    );
    assert!(
        j.moves
            .iter()
            .all(|m| ops[m.operation].tool.id == "f6" || m.to.z() >= 0.0),
        "the oversized tools cut nothing"
    );
    let _ = gcode(&j, &ops);
}

/// Criterion 153: an Edge radius pass on a flat mill runs nothing (the page names it); the
/// other passes are unaffected; no radius is derived.
#[test]
fn c153_an_edge_radius_pass_on_a_flat_mill_runs_nothing() {
    let tools = vec![tool(ToolKind::Flat, "f6", 6.0)];
    let base = OperationSettings::new(OpKind::Pocket, &tools[0], 60.0);
    // No ball on the page: switching to Edge keeps the flat tool.
    let s = base
        .add_pass()
        .edit_pass(1, "kind", "edge", &tools, 60.0)
        .unwrap();
    let edge = &s.pass_list()[1];
    assert_eq!(edge.tool, "f6");
    assert_eq!(s.passes[0].kind, curvyo_cnc_core::PassKind::Edge);
    assert!(s.pass_list()[1].edge_radius(&tools).is_none());
    // A flat mill is refused in the Tool pick of an Edge pass (no change).
    assert!(s.edit_pass(1, "tool", "f6", &tools, 60.0).is_err());
    let ops = operations(&op_of(s, &tools, 30.0), &tools);
    assert!(
        ops.iter().all(|o| !o.settings.unit.unwrap().edge),
        "no Edge unit for a flat mill"
    );
    let j = job(&ops);
    assert!(j.moves.iter().any(|m| m.to.z() < 0.0));
}

/// Criteria 153 and 158: a stored Edge pass whose tool is no longer a ball (the library tool
/// changed) keeps its tool, a stored pass whose tool is gone reads as the pass it copies; the file
/// reads without panic.
#[test]
fn c158_stored_passes_with_a_changed_or_deleted_tool_read_without_panic() {
    let tools = vec![
        tool(ToolKind::Flat, "f6", 6.0),
        tool(ToolKind::Ball, "b6", 6.0),
    ];
    let s = OperationSettings::new(OpKind::Pocket, &tools[0], 60.0)
        .add_pass()
        .edit_pass(1, "kind", "edge", &tools, 60.0)
        .unwrap()
        .add_pass();
    assert_eq!(s.pass_list()[1].tool, "b6");
    let options = s.options();
    // The ball was changed to a flat mill in the library: the Edge pass keeps its tool.
    let flat_only = vec![
        tool(ToolKind::Flat, "f6", 6.0),
        tool(ToolKind::Flat, "b6", 6.0),
    ];
    let (read, _) = OperationSettings::read(
        OpKind::Pocket,
        &options,
        &serde_json::Map::new(),
        &flat_only,
        60.0,
    );
    assert_eq!(
        read.pass_list()[1].tool,
        "b6",
        "an Edge pass keeps its tool"
    );
    assert_eq!(read.pass_list()[1].kind, curvyo_cnc_core::PassKind::Edge);
    // The tool was deleted from the library altogether.
    let only = vec![tool(ToolKind::Flat, "f6", 6.0)];
    let (read, _) = OperationSettings::read(
        OpKind::Pocket,
        &options,
        &serde_json::Map::new(),
        &only,
        60.0,
    );
    assert_eq!(read.passes.len(), 2, "no pass is dropped");
    for p in read.pass_list() {
        assert_eq!(p.tool, "f6", "a gone tool reads as the pass it copies");
    }
    let ops = operations(&op_of(read, &only, 30.0), &only);
    let _ = job(&ops);
}

/// Criterion 152: the stored Tool order never moves a pass before an earlier pass of its item.
#[test]
fn c152_the_tool_order_never_puts_a_pass_before_an_earlier_pass() {
    // Rough T1, Floor T2, Edge T1, each key (list op, pass, tool).
    let keys = [(0, 0, "t1"), (0, 1, "t2"), (0, 2, "t1")];
    for stored in [
        vec![],
        vec!["t1".to_owned(), "t2".to_owned()],
        vec!["t2".to_owned(), "t1".to_owned()],
    ] {
        let order = grouped_order(&keys, &stored);
        assert_eq!(order, [0, 1, 2], "Tool order {stored:?}");
    }
    // Two independent Pockets: the Tool order may interleave them, never within one.
    let keys = [(0, 0, "t1"), (0, 1, "t2"), (1, 0, "t2"), (1, 1, "t1")];
    let order = grouped_order(&keys, &["t2".to_owned(), "t1".to_owned()]);
    let at = |i: usize| order.iter().position(|&o| o == i).unwrap();
    assert!(at(0) < at(1) && at(2) < at(3));
    assert_eq!(order.len(), 4);
}
