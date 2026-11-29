//! CPU budget of scribble delete (`specs/0158-pen-display` slice 5 criteria 25 to 28, ADR 0095
//! amendment H5), thread CPU time: with 200 objects on the page, one frame of a scribble in
//! progress costs at most 3 ms and its lift at most 50 ms in a release build
//! (`cargo nextest run --release --profile nightly -p curvyo-editor-wasm --test budget -E 'test(/^scribble_cpu_time::/)'`).
//! Debug builds get twelve times the budget, as the other budget tests do.

#![allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::many_single_char_names,
    clippy::similar_names,
    missing_docs
)]

mod cpu_time;

use std::time::Duration;

use cpu_time::cpu_time_of;
use curvyo_document_core::{AnchorId, Document, NewAnchor, Point, pack, unpack};
use curvyo_editor_wasm::{Session, Tool};
use curvyo_ui_core::PEN_SAMPLE_STRIDE;

const fn budget(native_ms: u64) -> Duration {
    Duration::from_millis(if cfg!(debug_assertions) {
        12 * native_ms
    } else {
        native_ms
    })
}

/// 200 squares of 6 mm, 20 by 10 on a 10 mm grid from (10, 10).
fn page_of_squares() -> Document {
    let d = Document::new(70);
    let mut tag = 0;
    for row in 0..10 {
        for column in 0..20 {
            let (x, y) = (
                10.0 + 10.0 * f64::from(column),
                10.0 + 10.0 * f64::from(row),
            );
            let mut a = |px: f64, py: f64| {
                tag += 1;
                NewAnchor::corner(AnchorId::new(70, tag), Point::new(px, py))
            };
            let anchors = [a(x, y), a(x + 6.0, y), a(x + 6.0, y + 6.0), a(x, y + 6.0)];
            let _ = d.create_path(&anchors, true);
        }
    }
    d
}

#[test]
fn a_scribble_frame_costs_at_most_3_ms_and_its_lift_50_ms_with_200_objects() {
    let d = page_of_squares();
    let mut s = Session::open(71, &pack(&d, "t").unwrap()).unwrap();
    s.set_tool(Tool::Pencil);
    assert!(s.restore_view_text("1 0 0"));
    let _ = s.draw_list();
    s.set_pencil_shape(true);
    let origin = s.screen_to_document(0.0, 0.0);
    let k = s.screen_to_document(1.0, 0.0).x - origin.x;
    let record = |at: (f64, f64), phase: f64, time: f64| {
        [
            (at.0 - origin.x) / k,
            (at.1 - origin.y) / k,
            0.5,
            f64::NAN,
            f64::NAN,
            0.0,
            phase,
            0.0,
            time,
        ]
    };
    // Eight legs across 40 mm over row 2, 1.5 mm lower each leg, one sample per 0.5 mm.
    let mut flat = Vec::new();
    let mut i = 0.0;
    for leg in 0..8 {
        let (a, b) = if leg % 2 == 0 {
            (12.0, 52.0)
        } else {
            (52.0, 12.0)
        };
        for n in 0..80 {
            let t = f64::from(n) / 80.0;
            flat.extend(record(
                (a + t * (b - a), 31.0 + 1.5 * (f64::from(leg) + t)),
                1.0,
                1000.0 + 4.0 * i,
            ));
            i += 1.0;
        }
    }
    let mut worst = Duration::ZERO;
    for frame in flat.chunks(8 * PEN_SAMPLE_STRIDE) {
        let ((), cost) = cpu_time_of(|| s.pen_samples(frame));
        worst = worst.max(cost);
    }
    let hits = s.pencil_scribble_hits().len();
    let lift = record((12.0, 43.0), 0.0, 1000.0 + 4.0 * i + 5.0);
    let ((), release) = cpu_time_of(|| s.pen_samples(&lift));
    let left = unpack(2, &s.pack("t").unwrap()).unwrap().object_ids().len();
    eprintln!("worst frame {worst:?}, lift {release:?}, {hits} highlighted, {left} left");
    assert!(hits > 0 && left < 200, "the scribble deleted something");
    assert!(worst <= budget(3), "frame {worst:?}");
    assert!(release <= budget(50), "lift {release:?}");
}
