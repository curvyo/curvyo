//! CPU budgets of clip groups (`specs/0067-clipping` criterion 22, ADR 0109 §10), thread CPU time:
//! Set clip of a 200-node clip over 5,000-node content, the command plus the next draw list, in
//! 200 ms; the visible region of the same clip group for the laser output (the kernel of
//! `curvyo-geometry-core::clip_region`) in 500 ms; the first selection box of that group (the
//! visible boxes, criterion 9) within the same 500 ms, and an arrow-key nudge of it with the next
//! frame within the 100 ms of a move (`0050` criterion 51), no kernel run again, as a frame of a
//! move drag. Release build
//! numbers; debug builds get twelve times the budget, as the other budget tests do.

#![allow(clippy::unwrap_used, clippy::cast_precision_loss, missing_docs)]

mod cpu_time;

use std::time::Duration;

use cpu_time::cpu_time_of;
use curvyo_document_core::{AnchorId, Document, NewAnchor, Point, Tolerance, Vec2, pack};
use curvyo_editor_wasm::{KeyInput, Session};
use curvyo_geometry_core::{ClipArea, Outline, OutlineTriple, clip_closed};

const fn budget(native_ms: u64) -> Duration {
    Duration::from_millis(if cfg!(debug_assertions) {
        12 * native_ms
    } else {
        native_ms
    })
}

/// A closed zig-zag ring of `nodes` corners around (`cx`, `cy`), radius alternating `r` and
/// `r * 0.9`.
fn ring(cx: f64, cy: f64, r: f64, nodes: usize) -> Vec<Point> {
    (0..nodes)
        .map(|i| {
            let angle = std::f64::consts::TAU * i as f64 / nodes as f64;
            let radius = if i % 2 == 0 { r } else { r * 0.9 };
            Point::new(
                cx + radius * libm::cos(angle),
                cy + radius * libm::sin(angle),
            )
        })
        .collect()
}

fn path(document: &Document, points: &[Point], first_id: u64) {
    let anchors: Vec<NewAnchor> = points
        .iter()
        .enumerate()
        .map(|(i, &p)| NewAnchor::corner(AnchorId::new(5, first_id + i as u64), p))
        .collect();
    let _ = document.create_path(&anchors, true);
}

const CONTENT: (f64, f64, f64) = (100.0, 100.0, 80.0);
const CLIP: (f64, f64, f64) = (130.0, 100.0, 50.0);

fn document() -> Document {
    let document = Document::new(70);
    path(&document, &ring(CONTENT.0, CONTENT.1, CONTENT.2, 5_000), 0);
    path(&document, &ring(CLIP.0, CLIP.1, CLIP.2, 200), 10_000);
    document
}

#[test]
fn criterion_22_set_clip_of_200_over_5000_nodes_costs_at_most_200_ms() {
    let mut session = Session::open(71, &pack(&document(), "test").unwrap()).unwrap();
    let _ = session.draw_list();
    session.key_down(KeyInput {
        key: "a",
        ctrl: true,
        ..KeyInput::default()
    });
    let (result, spent) = cpu_time_of(|| {
        let result = session.set_clip_selection();
        let _ = session.draw_list();
        result
    });
    assert_eq!(result.code(), "clipped");
    eprintln!("clip budget: Set clip {spent:?}");
    assert!(spent <= budget(200), "Set clip took {spent:?}");
}

/// ADR 0109 §10 (amended 2026-11-30): the box of the visible region, first and after a nudge.
#[test]
fn criterion_9_the_first_box_and_a_nudge_of_200_over_5000_nodes_stay_in_budget() {
    let mut session = Session::open(71, &pack(&document(), "test").unwrap()).unwrap();
    session.key_down(KeyInput {
        key: "a",
        ctrl: true,
        ..KeyInput::default()
    });
    assert_eq!(session.set_clip_selection().code(), "clipped");
    let ((), first) = cpu_time_of(|| {
        let _ = session.draw_list();
    });
    eprintln!("clip budget: the first box {first:?}");
    assert!(first <= budget(500), "the first box took {first:?}");
    let ((), nudge) = cpu_time_of(|| {
        session.key_down(KeyInput {
            key: "ArrowRight",
            ..KeyInput::default()
        });
        let _ = session.draw_list();
    });
    eprintln!("clip budget: a nudge and its frame {nudge:?}");
    assert!(nudge <= budget(100), "a nudge took {nudge:?}");
}

/// A frame of a move drag of the clip group: the clip follows the live drag (UX review of
/// 2026-11-30) by its fill tessellation and the boxes by K9's affine fit, no kernel per frame, so
/// a frame stays within the 100 ms of a move (`0050` criterion 51).
#[test]
fn criterion_9_a_drag_frame_of_200_over_5000_nodes_stays_in_the_move_budget() {
    let mut session = Session::open(71, &pack(&document(), "test").unwrap()).unwrap();
    session.key_down(KeyInput {
        key: "a",
        ctrl: true,
        ..KeyInput::default()
    });
    assert_eq!(session.set_clip_selection().code(), "clipped");
    let _ = session.draw_list();
    let before = session.undo_len();
    // The group's centre handle, at the middle of the visible region's box.
    let centre = Point::new(129.5, 100.0);
    session.pointer_hover(centre, false, false);
    session.pointer_down(centre, false);
    session.pointer_hover(Point::new(134.5, 100.0), false, false);
    let _ = session.draw_list();
    let ((), frame) = cpu_time_of(|| {
        session.pointer_hover(Point::new(139.5, 100.0), false, false);
        let _ = session.draw_list();
    });
    session.pointer_up(Point::new(139.5, 100.0), false, false);
    assert_eq!(
        session.undo_len(),
        before + 1,
        "the drag moved the clip group"
    );
    eprintln!("clip budget: a drag frame {frame:?}");
    assert!(frame <= budget(100), "a drag frame took {frame:?}");
}

fn triples(points: &[Point]) -> Vec<OutlineTriple> {
    points
        .iter()
        .map(|&p| (p, Vec2::ZERO, Vec2::ZERO))
        .collect()
}

#[test]
fn criterion_22_the_visible_region_of_200_over_5000_nodes_costs_at_most_500_ms() {
    let content = triples(&ring(CONTENT.0, CONTENT.1, CONTENT.2, 5_000));
    let clip = triples(&ring(CLIP.0, CLIP.1, CLIP.2, 200));
    let tolerance = Tolerance::from_mm(0.01);
    let (region, spent) = cpu_time_of(|| {
        let area = ClipArea::of_chain(&[&[Outline::new(&clip, true)]], tolerance).unwrap();
        clip_closed(&[Outline::new(&content, true)], &area, tolerance).unwrap()
    });
    assert_ne!(region.len(), 0, "a visible region");
    eprintln!("clip budget: the visible region {spent:?}");
    assert!(spent <= budget(500), "the visible region took {spent:?}");
}

/// Criterion 34 (slice 2): masking the dots of a 200 x 200 mm raster item at Interval 0.1 mm (2,000
/// sweeps of 2,000 dots) by a circle of 200 nodes adds at most 10 % of the 200 ms Threshold budget
/// of `0123` criterion 37: 20 ms.
#[test]
fn criterion_34_masking_4_million_dots_by_a_clip_costs_at_most_20_ms() {
    use curvyo_laser_core::job::{Levels, Sweep, mask_sweeps};
    use std::sync::Arc;
    let sweeps: Vec<Arc<Sweep>> = (0..2_000_i64)
        .map(|k| {
            Arc::new(Sweep {
                start: curvyo_laser_core::job::PointUm::new(0, k * 100 + 50),
                end: curvyo_laser_core::job::PointUm::new(200_000, k * 100 + 50),
                levels: Levels::new(&[255; 2_000], false),
            })
        })
        .collect();
    let circle: Vec<Point> = ring(100.0, 100.0, 90.0, 200);
    let area = ClipArea::from_outlines(vec![circle]);
    let (masked, spent) = cpu_time_of(|| mask_sweeps(&sweeps, &area));
    assert_ne!(masked.len(), 0, "dots inside");
    eprintln!("clip budget: masking {spent:?}");
    assert!(spent <= budget(20), "masking took {spent:?}");
}
