//! CPU budget of building the handwriting crops on the main thread (`specs/0158-pen-display`
//! slice 6 criterion 7, ADR 0095 W9), thread CPU time: 200 strokes in five lines are grouped,
//! rendered and turned into crops in at most 10 ms in a release build
//! (`cargo nextest run --release --profile nightly -p curvyo-editor-wasm --test budget -E 'test(/^handwriting_crops_cpu_time::/)'`).
//! Debug builds get twelve times the budget, as the other budget tests do.

#![allow(clippy::unwrap_used, missing_docs)]

mod cpu_time;
#[path = "handwriting/fixtures.rs"]
#[allow(dead_code)]
mod fixtures;

use std::time::Duration;

use cpu_time::cpu_time_of;
use curvyo_document_core::Point;
use curvyo_ui_core::handwriting::{PEN_WIDTH, group_lines, paddle_crop, render_line};
use vectrace::ocr::LINE_HEIGHT;

const fn budget(native_ms: u64) -> Duration {
    Duration::from_millis(if cfg!(debug_assertions) {
        12 * native_ms
    } else {
        native_ms
    })
}

/// The first 40 strokes of five fixture sentences of Hershey Sans 1, one below the other.
fn five_lines() -> Vec<Vec<Point>> {
    let all = fixtures::load_all();
    let face = all.iter().find(|f| f.face == "Hershey Sans 1").unwrap();
    let mut strokes = Vec::new();
    for (row, case) in face
        .cases
        .iter()
        .filter(|c| c.category == "sentence" && c.strokes.len() >= 40)
        .take(5)
        .enumerate()
    {
        let dy = 16.0 * f64::from(u32::try_from(row).unwrap());
        strokes.extend(case.points().into_iter().take(40).map(|s| {
            s.into_iter()
                .map(|p| Point::new(p.x, p.y + dy))
                .collect::<Vec<_>>()
        }));
    }
    strokes
}

#[test]
fn criterion_7_crops_of_200_strokes_in_five_lines_cost_at_most_10_ms() {
    let strokes = five_lines();
    assert_eq!(strokes.len(), 200);
    let (crops, spent) = cpu_time_of(|| {
        group_lines(&strokes)
            .iter()
            .filter_map(|line| render_line(line, &strokes, LINE_HEIGHT, PEN_WIDTH))
            .map(|grey| paddle_crop(&grey))
            .collect::<Vec<_>>()
    });
    assert_eq!(crops.len(), 5);
    println!("crops of 200 strokes in five lines: {spent:?}");
    assert!(spent <= budget(10), "{spent:?}");
}
