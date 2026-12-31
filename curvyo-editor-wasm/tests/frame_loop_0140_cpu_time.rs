//! Thread CPU time of the re-plan of a looped frame (`specs/0140` criterion 4, adrs P5): on a
//! laser page of 1,000 Cut items of 20 nodes with a warm plan cache, one nudge key event through
//! its commit to the frame bytes, Rectangle and Rubber band, within 100 ms. The selection is the
//! whole page (the heaviest change one key can make). Asserted in release builds (`--release`),
//! printed in debug:
//!
//! ```text
//! cargo nextest run --release --workspace --no-capture \
//!     -E 'package(curvyo-editor-wasm) & test(/frame_loop_0140_cpu_time/)'
//! ```
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    missing_docs
)]

mod cpu_time;

use std::time::Duration;

use cpu_time::cpu_time_of;
use curvyo_document_core::{
    AnchorId, Document, DocumentSize, NewAnchor, NewOperation, NewOutputPage, NodeId, Point, pack,
};
use curvyo_editor_wasm::{KeyInput, Session, Tool};
use curvyo_laser_core::job::FrameShape;

const TIMED: bool = !cfg!(debug_assertions);
const BUDGET: Duration = Duration::from_millis(100);

fn polygon(d: &Document, cx: f64, cy: f64, first: u64) -> NodeId {
    let anchors: Vec<NewAnchor> = (0..20_u32)
        .map(|k| {
            let a = f64::from(k) * std::f64::consts::TAU / 20.0;
            NewAnchor::corner(
                AnchorId::new(1, first + u64::from(k)),
                Point::new(cx + 3.5 * libm::cos(a), cy + 3.5 * libm::sin(a)),
            )
        })
        .collect();
    d.create_path(&anchors, true)
}

/// A laser page of 400 x 300 mm with 1,000 polygons of 20 nodes in one Cut operation.
fn page() -> Session {
    let d = Document::new(1);
    let laser = d
        .add_output_page(NewOutputPage {
            process: "curvyo.laser",
            label: "Laser",
            profile: None,
            work_area: DocumentSize::from_mm(400.0, 300.0),
        })
        .unwrap();
    let o = laser.origin;
    let items: Vec<Vec<NodeId>> = (0..1_000_u64)
        .map(|i| {
            vec![polygon(
                &d,
                o.x + 6.0 + (i % 40) as f64 * 9.6,
                o.y + 6.0 + (i / 40) as f64 * 11.4,
                i * 20 + 10,
            )]
        })
        .collect();
    let m = laser.kind.manufacturing().unwrap();
    let cut = NewOperation {
        kind: "cut",
        name: "Cut",
        settings: None,
    };
    d.add_operation(m, &cut, 0, &items).unwrap();
    let mut s = Session::open(4, &pack(&d, "frame-loop-budget").unwrap()).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    s.set_tool(Tool::Select);
    s.load_machine_profiles_json("[]");
    s.load_materials(&[], None);
    assert!(s.activate_page(&laser.id));
    s
}

fn key(s: &mut Session, name: &str, ctrl: bool, time_ms: f64) {
    s.key_down(KeyInput {
        key: name,
        ctrl,
        time_ms,
        ..KeyInput::default()
    });
}

#[test]
fn c4_one_nudge_through_to_the_frame_bytes_on_1000_cut_items_within_100_ms() {
    let mut s = page();
    key(&mut s, "a", true, 0.0);
    for shape in [FrameShape::Rectangle, FrameShape::RubberBand] {
        // Warm: the plan cache holds the page, as it does while a loop runs.
        let before = s.frame_bytes(shape).expect("the page frames");
        key(&mut s, "ArrowRight", false, 10_000.0);
        let _ = s.frame_bytes(shape).unwrap();
        let (after, took) = cpu_time_of(|| {
            key(&mut s, "ArrowRight", false, 20_000.0);
            s.frame_bytes(shape).unwrap()
        });
        assert_ne!(before, after, "the frame follows the nudge");
        eprintln!("{shape:?}: nudge to frame bytes {took:?} (thread CPU, budget {BUDGET:?})");
        if TIMED {
            assert!(took <= BUDGET, "{shape:?}: {took:?} > {BUDGET:?}");
        }
    }
}
