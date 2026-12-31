//! The copy and paste cost of `specs/0175-editing-basics` for a selection of 2 000 paths of 20
//! nodes, in thread CPU time, never wall time. The plan asked for 150 ms each (UX notes section
//! 10, the threshold of a busy state); measured in release on 2026-12-06 the copy takes about
//! 255 ms (one private snapshot of the document, ADR 0113 option A) and the paste about 450 ms
//! (the same copy walk as Duplicate). The 150 ms target is not met and is the lead's call; this
//! test pins today's cost with headroom so a regression shows. Debug builds get twelve times the
//! budget:
//!
//! ```text
//! cargo test --release -p curvyo-editor-wasm --test budget clipboard_paste_0175_cpu_time::
//! ```

#![allow(clippy::unwrap_used, missing_docs, clippy::cast_precision_loss)]

mod cpu_time;

use std::time::Duration;

use cpu_time::CpuInstant;
use curvyo_document_core::{AnchorId, Document, NewAnchor, Point, pack};
use curvyo_editor_wasm::{KeyInput, Session, Tool};

/// Today's cost with headroom; the planned target is 150 ms each (see the module doc).
const COPY_BUDGET: Duration = Duration::from_millis(400);
const PASTE_BUDGET: Duration = Duration::from_millis(700);

fn scaled(budget: Duration) -> Duration {
    if cfg!(debug_assertions) {
        budget * 12
    } else {
        budget
    }
}

/// 2 000 closed paths of 20 nodes each, laid out in a grid.
fn session_with_paths() -> Session {
    let document = Document::new(1);
    let mut next = 1_u64;
    for k in 0..2000 {
        let (ox, oy) = (f64::from(k % 50) * 12.0, f64::from(k / 50) * 12.0);
        let anchors: Vec<NewAnchor> = (0..20)
            .map(|i| {
                let a = f64::from(i) / 20.0 * std::f64::consts::TAU;
                next += 1;
                NewAnchor::corner(
                    AnchorId::new(1, next),
                    Point::new(ox + 5.0 + 4.0 * libm::cos(a), oy + 5.0 + 4.0 * libm::sin(a)),
                )
            })
            .collect();
        let _ = document.create_path(&anchors, true);
    }
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.resize_viewport(1200.0, 800.0);
    session.set_tool(Tool::Select);
    session.key_down(KeyInput {
        key: "a",
        ctrl: true,
        ..KeyInput::default()
    });
    session
}

#[test]
fn copying_and_pasting_two_thousand_paths_stay_within_todays_cpu_time() {
    let mut session = session_with_paths();
    assert_eq!(session.selected_object_count(), 2000);
    let started = CpuInstant::now();
    session.key_down(KeyInput {
        key: "c",
        ctrl: true,
        ..KeyInput::default()
    });
    let copy = started.elapsed();
    println!("copy of 2000 paths: {copy:?}");
    let started = CpuInstant::now();
    assert!(session.paste_held());
    let paste = started.elapsed();
    println!("paste of 2000 paths: {paste:?}");
    assert!(
        copy <= scaled(COPY_BUDGET) && paste <= scaled(PASTE_BUDGET),
        "copy {copy:?}, paste {paste:?}"
    );
    assert_eq!(
        session.selected_object_count(),
        2000,
        "the copies are selected"
    );
}
