//! CPU budget of editing a large traced project, in thread CPU time (the customer's
//! `patches.curvyo` of 2026-12-05: 44 objects, 26 500 nodes, 16 pictures; moving and scaling it
//! took 100 to 280 ms per release and about 0.5 s per undo, `docs/guides/editor-performance.md`).
//!
//! The project is generated here, of the same shape: 14 traced outlines of 1 900 nodes (corner
//! and asymmetric alternately), 20 rectangles and 3 pictures of 1.5 MB. It is packed and opened
//! like a file, so the document is a lazily loaded snapshot, as the customer's is. Budgets are for
//! a release build (`cargo nextest run --release --profile nightly -p curvyo-editor-wasm --test
//! budget -E 'test(/^large_project_cpu_time::/)'`); a debug build gets twelve times as much.

#![allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    missing_docs
)]

mod cpu_time;

use std::sync::Arc;
use std::time::Duration;

use cpu_time::cpu_time_of;
use curvyo_document_core::{
    Affine, AnchorId, AnchorKind, Document, NewAnchor, NewImage, Point, RectBounds, Vec2, pack,
};
use curvyo_editor_wasm::{KeyInput, Session, Tool};
use image::ImageEncoder;

const fn budget(native_ms: u64) -> Duration {
    Duration::from_millis(if cfg!(debug_assertions) {
        12 * native_ms
    } else {
        native_ms
    })
}

const OUTLINES: u64 = 14;
const NODES_PER_OUTLINE: u64 = 1_900;
const RECTS: u64 = 20;
const PICTURES: usize = 3;

/// A noisy RGB picture as a PNG: it does not compress, so the file is about 1.5 MB.
fn picture(seed: u32) -> Vec<u8> {
    let (width, height) = (720_u32, 720_u32);
    let mut state = seed | 1;
    let pixels: Vec<u8> = (0..width * height * 3)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state.to_le_bytes()[0]
        })
        .collect();
    let mut bytes = Vec::new();
    image::codecs::png::PngEncoder::new(&mut bytes)
        .write_image(&pixels, width, height, image::ExtendedColorType::Rgb8)
        .unwrap();
    bytes
}

/// The generated project, packed as a file.
fn project() -> Vec<u8> {
    let document = Document::new(1);
    for outline in 0..OUTLINES {
        let centre = Point::new(
            20.0 + 38.0 * (outline % 5) as f64,
            20.0 + 38.0 * (outline / 5) as f64,
        );
        let anchors: Vec<NewAnchor> = (0..NODES_PER_OUTLINE)
            .map(|n| {
                let angle = std::f64::consts::TAU * n as f64 / NODES_PER_OUTLINE as f64;
                let radius = 14.0 + 2.0 * (angle * 17.0).sin();
                let point = Point::new(
                    centre.x + radius * angle.cos(),
                    centre.y + radius * angle.sin(),
                );
                let handle = Vec2::new(-angle.sin() * 0.05, angle.cos() * 0.05);
                NewAnchor {
                    id: AnchorId::new(1, outline * NODES_PER_OUTLINE + n),
                    point,
                    handle_in: Vec2::new(-handle.x, -handle.y),
                    handle_out: handle,
                    kind: if n % 2 == 0 {
                        AnchorKind::Corner
                    } else {
                        AnchorKind::Asymmetric
                    },
                }
            })
            .collect();
        let _ = document.create_path(&anchors, true);
    }
    for rect in 0..RECTS {
        let _ = document.create_rect(RectBounds {
            origin: Point::new(10.0 + 9.0 * (rect % 20) as f64, 130.0),
            width: curvyo_document_core::Length::from_mm(8.0),
            height: curvyo_document_core::Length::from_mm(8.0),
        });
    }
    let images: Vec<NewImage> = (0..PICTURES)
        .map(|n| NewImage {
            bytes: Arc::from(picture(7 + n as u32).as_slice()),
            placement: Affine::new(40.0, 0.0, 0.0, 40.0, 10.0 + 50.0 * n as f64, 150.0),
            name: format!("picture {n}"),
        })
        .collect();
    document.add_images(&images).unwrap();
    pack(&document, "0.1.0").unwrap()
}

fn key(name: &str, ctrl: bool) -> KeyInput<'_> {
    KeyInput {
        key: name,
        ctrl,
        ..KeyInput::default()
    }
}

/// One frame as the host draws it: the list and the pictures, the GPU upload left out.
fn frame(session: &mut Session) -> Duration {
    cpu_time_of(|| {
        let mut list = session.frame_draw_list();
        let _ = session.frame_images(&mut list);
        list.triangle_count()
    })
    .1
}

fn opened(bytes: &[u8]) -> Session {
    let mut session = Session::open(2, bytes).unwrap();
    session.set_tool(Tool::Select);
    session.resize_viewport(1600.0, 1000.0);
    session
}

/// Prints one measurement and notes it when it is over its budget; the test asserts at the end,
/// so a failing run still shows every number.
fn report(over: &mut Vec<String>, name: &str, took: Duration, limit: Duration) {
    println!("{name}: {took:?} (budget {limit:?})");
    if took > limit {
        over.push(format!("{name} took {took:?}, the budget is {limit:?}"));
    }
}

/// Everything selected, a drag of 8 frames, its release, an arrow nudge and two undos.
#[test]
fn moving_a_large_traced_project_stays_within_budget() {
    let mut over = Vec::new();
    let bytes = project();
    let (mut session, opening) = cpu_time_of(|| opened(&bytes));
    println!("open: {opening:?}");
    session.key_down(key("a", true));
    assert_eq!(
        session.selected_object_count(),
        (OUTLINES + RECTS) as usize + PICTURES
    );
    // The first frame decodes the pictures and builds the caches; the budgets are for the next.
    let first = frame(&mut session);
    println!("first frame: {first:?}");
    report(
        &mut over,
        "a frame at rest",
        frame(&mut session),
        budget(40),
    );

    let from = Point::new(10.0, 134.0);
    session.pointer_hover(from, false, false);
    let ((), press) = cpu_time_of(|| session.pointer_down(from, false));
    report(&mut over, "pointer down", press, budget(60));
    let mut worst = Duration::ZERO;
    for step in 1..=8 {
        let to = Point::new(10.0 + f64::from(step), 134.0 + f64::from(step) / 2.0);
        let ((), hover) = cpu_time_of(|| session.pointer_hover(to, false, false));
        worst = worst.max(hover + frame(&mut session));
    }
    report(
        &mut over,
        "a drag frame (pointer move and frame)",
        worst,
        budget(60),
    );
    let steps = session.undo_len();
    let ((), release) = cpu_time_of(|| session.pointer_up(Point::new(18.0, 138.0), false, false));
    assert_eq!(session.undo_len(), steps + 1, "the release is one step");
    report(&mut over, "pointer up (the commit)", release, budget(250));
    report(
        &mut over,
        "the first frame after the commit",
        frame(&mut session),
        budget(60),
    );

    let (_, nudge) = cpu_time_of(|| session.key_down(key("ArrowRight", false)));
    report(&mut over, "an arrow nudge", nudge, budget(160));
    let (_, undo) = cpu_time_of(|| session.undo());
    report(&mut over, "undo", undo, budget(1100));
    report(
        &mut over,
        "the first frame after undo",
        frame(&mut session),
        budget(80),
    );
    assert!(over.is_empty(), "{over:#?}");
}

/// One traced outline selected in the same project: the commit of an arrow nudge, its undo and
/// the frames after each, which the whole project's size must not set.
#[test]
fn nudging_one_traced_outline_of_a_large_project_stays_within_budget() {
    let mut over = Vec::new();
    let bytes = project();
    let mut session = opened(&bytes);
    let _ = frame(&mut session);
    let _ = frame(&mut session);
    // A marquee round the first outline, which is alone in its box.
    let (from, to) = (Point::new(1.0, 1.0), Point::new(39.0, 39.0));
    session.pointer_hover(from, false, false);
    session.pointer_down(from, false);
    session.pointer_hover(to, false, false);
    session.pointer_up(to, false, false);
    assert_eq!(session.selected_object_count(), 1);
    report(
        &mut over,
        "a frame at rest",
        frame(&mut session),
        budget(40),
    );
    let (_, nudge) = cpu_time_of(|| session.key_down(key("ArrowRight", false)));
    report(&mut over, "an arrow nudge", nudge, budget(60));
    report(
        &mut over,
        "the first frame after the commit",
        frame(&mut session),
        budget(40),
    );
    let (_, undo) = cpu_time_of(|| session.undo());
    report(&mut over, "undo", undo, budget(300));
    report(
        &mut over,
        "the first frame after undo",
        frame(&mut session),
        budget(60),
    );
    assert!(over.is_empty(), "{over:#?}");
}
