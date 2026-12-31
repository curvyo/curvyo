//! A node drag on a dashed path whose dashes are fitted to its corners
//! (`specs/0180-dash-corners` criterion 13): the fit is recomputed in the frame, and one frame of
//! the drag (the move and the draw list) stays at most 16 ms of the thread's CPU time on a closed
//! path of 1,000 nodes, every node a corner between two curved pieces, the median of 15 frames.
//!
//! Budgets are asserted in release builds only; a debug build runs a tenth of the size and prints
//! the numbers. Run: `cargo test --release -p curvyo-editor-wasm --test budget
//! dash_fit_drag_budget:: -- --nocapture`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation
)]

mod cpu_time;

use std::time::Duration;

use cpu_time::cpu_time_of;

use curvyo_document_core::{
    AnchorId, AnchorKind, DashPattern, Document, Length, NewAnchor, NodeId, Point, StyleEdit, Vec2,
    pack,
};
use curvyo_editor_wasm::{Session, Tool};

const NODES: u64 = if cfg!(debug_assertions) { 100 } else { 1000 };
const FRAMES: usize = 15;
const RADIUS_MM: f64 = 2000.0;

/// A closed ring of `NODES` corners on a circle, each piece bowed outwards by its handles, so
/// every node starts a section and every piece is a curve.
fn ring() -> (Document, NodeId) {
    let document = Document::new(1);
    let step = std::f64::consts::TAU / NODES as f64;
    let anchors: Vec<NewAnchor> = (0..NODES)
        .map(|i| {
            let angle = i as f64 * step;
            let (sin, cos) = libm::sincos(angle);
            let reach = RADIUS_MM * step / 3.0;
            let mut anchor = NewAnchor::corner(
                AnchorId::new(1, i + 1),
                Point::new(RADIUS_MM * cos, RADIUS_MM * sin),
            );
            // Handles along the tangent, turned outwards by a fifth of a radian.
            let (out_sin, out_cos) = libm::sincos(angle + std::f64::consts::FRAC_PI_2 - 0.2);
            let (in_sin, in_cos) = libm::sincos(angle - std::f64::consts::FRAC_PI_2 + 0.2);
            anchor.handle_out = Vec2::new(reach * out_cos, reach * out_sin);
            anchor.handle_in = Vec2::new(reach * in_cos, reach * in_sin);
            anchor.kind = AnchorKind::Corner;
            anchor
        })
        .collect();
    let id = document.create_path(&anchors, true);
    document
        .edit_style(&[id], &StyleEdit::StrokeWidth(Length::from_mm(2.0)))
        .unwrap();
    document
        .edit_style(
            &[id],
            &StyleEdit::StrokeDash(DashPattern::new(vec![6.0, 4.0]).unwrap()),
        )
        .unwrap();
    (document, id)
}

fn check(name: &str, measured: Duration, budget: Duration) {
    println!("{name}: {measured:?} (budget {budget:?})");
    if !cfg!(debug_assertions) {
        assert!(
            measured <= budget,
            "{name}: {measured:?} is over {budget:?}"
        );
    }
}

#[test]
fn a_node_drag_on_a_fitted_dashed_ring_of_1000_nodes_stays_within_16_ms_a_frame() {
    let (document, id) = ring();
    assert!(document.object(id).unwrap().style().stroke.dash_fit);
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.resize_viewport(1200.0, 800.0);
    session.set_tool(Tool::Select);
    let _ = session.draw_list();
    session.set_tool(Tool::Node);
    let _ = session.draw_list();

    let dashed = session.draw_list().triangles.len();
    let solid = {
        document
            .edit_style(&[id], &StyleEdit::StrokeDash(DashPattern::solid()))
            .unwrap();
        let mut other = Session::open(4, &pack(&document, "0.1.0").unwrap()).unwrap();
        other.resize_viewport(1200.0, 800.0);
        other.draw_list().triangles.len()
    };
    assert_ne!(dashed, solid, "the ring is drawn dashed");

    let from = Point::new(RADIUS_MM, 0.0);
    session.pointer_hover(from, false, false);
    session.pointer_down(from, false);
    let mut frames = Vec::with_capacity(FRAMES);
    for step in 1..=FRAMES {
        let ((), frame) = cpu_time_of(|| {
            session.pointer_hover(Point::new(RADIUS_MM + step as f64, 0.0), false, false);
            let _ = session.draw_list();
        });
        frames.push(frame);
    }
    let to = Point::new(RADIUS_MM + FRAMES as f64, 0.0);
    session.pointer_up(to, false, false);
    let moved = curvyo_document_core::unpack(3, &session.pack("0.1.0").unwrap())
        .unwrap()
        .path(id)
        .unwrap();
    assert!(
        (moved.anchors[0].point.x - to.x).abs() < 1e-6,
        "the node was dragged"
    );
    let during = session.draw_list().triangles.len();
    println!("triangles: {solid} solid, {dashed} dashed, {during} after the drag");
    frames.sort_unstable();
    check("drag frame", frames[FRAMES / 2], Duration::from_millis(16));
}
