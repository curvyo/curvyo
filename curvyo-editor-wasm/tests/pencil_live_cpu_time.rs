//! CPU budget of the live fit (`specs/0158-pen-display` slice 3 criterion 11, ADR 0095 amendment
//! S3), thread CPU time: 2000 samples on a 300 mm S-curve in batches of 64; the cost of a batch is
//! the session's `pen_samples` for it plus the frame's draw list, the minimum of 5 replays in fresh
//! sessions. The batch ending at sample 200 and the one ending at 2000 each cost at most 3 ms in a
//! release build (`cargo test --release -p curvyo-editor-wasm --test budget pencil_live_cpu_time::`), and
//! the second at most twice the first. Debug builds get twelve times the limits.

#![allow(clippy::unwrap_used, missing_docs)]

mod cpu_time;

use std::time::Duration;

use cpu_time::cpu_time_of;
use curvyo_document_core::Point;
use curvyo_editor_wasm::{Session, Tool};
use curvyo_ui_core::{Brush, PEN_SAMPLE_STRIDE};

const BATCH: usize = 64;
const REPLAYS: usize = 5;

const fn budget(native_us: u64) -> Duration {
    Duration::from_micros(if cfg!(debug_assertions) {
        12 * native_us
    } else {
        native_us
    })
}

/// 2000 contact samples on a 300 mm S-curve with a hand's tremor and rising pressure.
fn s_curve(session: &Session) -> Vec<f64> {
    let origin = session.screen_to_document(0.0, 0.0);
    let unit = session.screen_to_document(1.0, 0.0);
    let px = 1.0 / (unit.x - origin.x);
    let raw = |t: f64| Point::new(t * 100.0, 20.0 * libm::sin(std::f64::consts::TAU * t));
    let length: f64 = (0..1000)
        .map(|k| {
            let (a, b) = (raw(f64::from(k) / 1000.0), raw(f64::from(k + 1) / 1000.0));
            libm::hypot(b.x - a.x, b.y - a.y)
        })
        .sum();
    let scale = 300.0 / length;
    let mut flat = Vec::new();
    for i in 0..2000 {
        let t = f64::from(i) / 1999.0;
        let p = raw(t);
        let tremor = libm::sin(f64::from(i) * 12.9898) * 0.05;
        let (x, y) = (-50.0 + p.x * scale, 120.0 + p.y * scale + tremor);
        flat.extend([
            (x - origin.x) * px,
            (y - origin.y) * px,
            0.1 + 0.8 * t,
            f64::NAN,
            f64::NAN,
            0.0,
            1.0,
            0.0,
            f64::from(i) * 2.0,
        ]);
    }
    flat
}

/// The least cost of the batch ending at sample `end`, over fresh sessions.
fn batch_cost(end: usize, smoothing_mm: f64, brush: Brush) -> Duration {
    (0..REPLAYS)
        .map(|_| {
            let mut session = Session::new(1);
            let _ = session.draw_list();
            session.set_tool(Tool::Pencil);
            session.set_pencil_brush(brush);
            assert!(
                session.set_pencil_smoothing(curvyo_document_core::Length::from_mm(smoothing_mm))
            );
            let flat = s_curve(&session);
            let start = end - BATCH;
            for part in flat[..start * PEN_SAMPLE_STRIDE].chunks(BATCH * PEN_SAMPLE_STRIDE) {
                session.pen_samples(part);
                let _ = session.draw_list();
            }
            let batch = &flat[start * PEN_SAMPLE_STRIDE..end * PEN_SAMPLE_STRIDE];
            let (triangles, cost) = cpu_time_of(|| {
                session.pen_samples(batch);
                session.draw_list().triangle_count()
            });
            assert!(triangles > 0);
            cost
        })
        .min()
        .unwrap()
}

fn check(smoothing_mm: f64, brush: Brush) {
    let early = batch_cost(200, smoothing_mm, brush);
    let late = batch_cost(2000, smoothing_mm, brush);
    eprintln!("{brush:?}, smoothing {smoothing_mm} mm: batch at 200 {early:?}, at 2000 {late:?}");
    assert!(early <= budget(3000), "batch at 200: {early:?}");
    assert!(late <= budget(3000), "batch at 2000: {late:?}");
    assert!(late <= 2 * early, "{late:?} vs {early:?}");
}

#[test]
fn criterion_11_a_batch_costs_little_and_does_not_grow_with_the_stroke() {
    check(0.4, Brush::Round);
}

#[test]
fn criterion_11_at_smoothing_100() {
    check(1.0, Brush::Round);
}

/// Slice 4 criterion 9 (ADR 0095 amendment B6): the flat-nib preview costs what Round costs.
#[test]
fn slice4_c9_a_calligraphy_batch_costs_little_and_does_not_grow() {
    check(0.4, Brush::Calligraphy);
}
