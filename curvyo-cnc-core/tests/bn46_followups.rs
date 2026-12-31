//! `specs/b2jm-cnc-operations` "Follow-ups after bn46", row 1: criterion 29 of
//! `specs/bn46-cnc-flat-and-round-operations` (Chamfer's sloped face) measured on the height map.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use curvyo_cnc_core::height_map::{Grid, MapBuild, MapJob, MapTool, segments_of};
use curvyo_cnc_core::{
    AngleDeg, ItemOutline, JobOperation, OpKind, OperationSettings, Side, TipMm, Tool,
    ToolDiameter, ToolKind, build_job_flat,
};
use curvyo_document_core::{Length, Point, Vec2};

/// The page height: page y maps to work y = 150 - y.
const H: f64 = 150.0;

fn rect(x: f64, y: f64, w: f64, h: f64) -> ItemOutline {
    ItemOutline {
        anchors: [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
            .iter()
            .map(|&(px, py)| (Point::new(px, py), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: true,
    }
}

fn chamfer(width: f64, angle: f64, tip: f64) -> JobOperation {
    let mut tool = Tool::new_of(ToolKind::VBit, "v");
    tool.angle = AngleDeg::new(angle).unwrap();
    tool.tip = TipMm::new(tip).unwrap();
    tool.diameter = ToolDiameter::new(12.7).unwrap();
    let tools = vec![tool.clone()];
    let settings = OperationSettings::new(OpKind::Chamfer, &tool, 60.0)
        .edit("width_mm", &width.to_string(), &tools, 60.0)
        .unwrap()
        .edit("side", Side::Outside.key(), &tools, 60.0)
        .unwrap();
    JobOperation {
        settings,
        tool,
        items: vec![vec![rect(20.0, 20.0, 100.0, 60.0)]],
        own_tabs: Vec::new(),
    }
}

/// Criterion 29: across the kept side of the bottom edge (work y = 70, the part above it) the
/// surface rises in a straight line from (the outline, -z) to (Width inside, 0) within 0.05 mm,
/// and lies untouched beyond; checked at every cell centre of one column, so the cell size does
/// not matter.
fn check_sloped_face(width: f64, angle: f64, tip: f64) {
    let op = chamfer(width, angle, tip);
    let depth = width / libm::tan((angle * (core::f64::consts::PI / 180.0)) / 2.0);
    let job = build_job_flat(
        std::slice::from_ref(&op),
        Length::from_mm(H),
        Length::from_mm(5.0),
    );
    let map_job = Arc::new(MapJob::new(
        Grid::for_area(150.0, H),
        vec![MapTool::of(&op.tool)],
        segments_of(&job, &[0], |_, m| vec![m.to]),
    ));
    let mut build = MapBuild::new(Arc::clone(&map_job));
    assert!(build.step(usize::MAX));
    let grid = map_job.grid();
    let edge = H - 80.0;
    let (col, _) = grid.cell_at(70.0, edge + 1.0).unwrap();
    let mut on_face = 0;
    for row in 0..grid.rows() {
        let (_, y) = grid.centre(col, row);
        let d = y - edge;
        if !(0.0..=10.0).contains(&d) {
            continue;
        }
        let want = if d <= width {
            -depth * (1.0 - d / width)
        } else {
            0.0
        };
        let got = build.map().at(col, row).get();
        assert!(
            (got - want).abs() <= 0.05,
            "{angle} degrees, tip {tip}: {d} mm inside: {got} vs {want}"
        );
        on_face += usize::from(d > 0.0 && d < width);
    }
    assert!(on_face >= 2, "the face is sampled");
}

#[test]
fn c29_the_chamfers_sloped_face_rises_in_a_straight_line_on_the_height_map() {
    check_sloped_face(1.0, 90.0, 0.0);
    check_sloped_face(1.0, 60.0, 0.0);
    check_sloped_face(2.0, 90.0, 0.4);
}
