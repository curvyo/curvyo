use super::*;
use crate::operation::OpKind;
use crate::units::ToolDiameter;

fn flat(id: &str, d: f64) -> Tool {
    let mut t = Tool::default_with_id(id);
    t.diameter = ToolDiameter::new(d).unwrap();
    t
}

fn ball(id: &str, d: f64) -> Tool {
    let mut t = Tool::new_of(ToolKind::Ball, id);
    t.diameter = ToolDiameter::new(d).unwrap();
    t
}

/// Criterion 153's example: Rough (flat 10, Offset -0.5, Leave 0.3), Floor (flat 10), Edge
/// (ball `edge`), 10 mm deep.
fn rounded(edge: Tool) -> (OperationSettings, Vec<Tool>) {
    let tools = vec![flat("f10", 10.0), edge];
    let mut s = OperationSettings::new(OpKind::Pocket, &tools[0], 60.0);
    s.depth = Depth::new(10.0).unwrap();
    let s = s.edit("offset_mm", "-0.5", &tools, 60.0).unwrap();
    let s = s.edit("leave_mm", "0.3", &tools, 60.0).unwrap();
    let s = s.add_pass();
    let s = s.edit_pass(1, "offset_mm", "0", &tools, 60.0).unwrap();
    let s = s.edit_pass(1, "leave_mm", "0", &tools, 60.0).unwrap();
    let s = s.add_pass();
    let s = s.edit_pass(2, "kind", "edge", &tools, 60.0).unwrap();
    (s, tools)
}

fn passes(s: &OperationSettings, tools: &[Tool]) -> Vec<(OperationSettings, Tool)> {
    (0..=s.passes.len())
        .map(|k| {
            let p = s.pass_settings(k).unwrap();
            let tool = tools.iter().find(|t| t.id == p.tool).unwrap().clone();
            (p, tool)
        })
        .collect()
}

fn summary(units: &[(OperationSettings, Tool)]) -> Vec<(usize, f64, f64, bool, f64)> {
    units
        .iter()
        .map(|(s, _)| {
            let u = s.unit.unwrap();
            (u.pass, u.top_mm, u.bottom_mm, u.edge, s.pocket.offset.get())
        })
        .collect()
}

#[test]
fn c153_earlier_passes_keep_the_corner_and_the_edge_works_its_band() {
    let (s, tools) = rounded(ball("b6", 6.0));
    let units = pass_units(&passes(&s, &tools), s.depth);
    assert_eq!(
        summary(&units),
        [
            (0, 0.0, 7.0, false, -0.5),
            (0, 7.0, 9.7, false, -3.5),
            (1, 0.0, 7.0, false, 0.0),
            (1, 7.0, 10.0, false, -3.0),
            (2, 7.0, 10.0, true, 0.0),
        ]
    );
    // An 8 mm ball: R 4, with no other edit.
    let (s, tools) = rounded(ball("b8", 8.0));
    let units = pass_units(&passes(&s, &tools), s.depth);
    assert_eq!(summary(&units)[1], (0, 6.0, 9.7, false, -4.5));
    assert_eq!(summary(&units)[4], (2, 6.0, 10.0, true, 0.0));
}

#[test]
fn c153_an_edge_pass_without_a_ball_runs_nothing_and_reserves_nothing() {
    let (s, mut tools) = rounded(ball("b6", 6.0));
    tools[1].kind = ToolKind::Flat;
    let units = pass_units(&passes(&s, &tools), s.depth);
    assert_eq!(
        summary(&units),
        [(0, 0.0, 9.7, false, -0.5), (1, 0.0, 10.0, false, 0.0)]
    );
}

#[test]
fn c153_the_edge_levels_follow_its_step_down_down_to_the_floor() {
    let (s, mut tools) = rounded(ball("b6", 6.0));
    tools[1].step_down = crate::units::StepDown::new(1.0).unwrap();
    let units = pass_units(&passes(&s, &tools), s.depth);
    let (edge, tool) = &units[4];
    assert_eq!(edge.passes(tool), 3);
    let ItemLoops::Rings(r) = edge_item(&[square(40.0)], 3.0) else {
        panic!("rings")
    };
    assert_eq!(r.rings.len(), 1);
    let xs: Vec<f64> = r.rings[0].points.iter().map(|p| p.x).collect();
    let lo = xs.iter().copied().fold(f64::MAX, f64::min);
    assert!((lo - 3.0).abs() < 0.01, "{lo}");
}

#[test]
fn n65_a_clear_pass_after_the_edge_that_reaches_into_its_round_is_named() {
    let (s, tools) = rounded(ball("b6", 6.0));
    assert_eq!(into_edge(&passes(&s, &tools), s.depth), []);
    let late = s.move_pass(1, 2).unwrap();
    assert_eq!(into_edge(&passes(&late, &tools), late.depth), [(2, 3.0)]);
}

fn square(w: f64) -> ItemOutline {
    let p = [(0.0, 0.0), (w, 0.0), (w, w), (0.0, w)];
    ItemOutline {
        anchors: p
            .iter()
            .map(|&(x, y)| {
                (
                    curvyo_document_core::Point::new(x, y),
                    curvyo_document_core::Vec2::ZERO,
                    curvyo_document_core::Vec2::ZERO,
                )
            })
            .collect(),
        closed: true,
    }
}
