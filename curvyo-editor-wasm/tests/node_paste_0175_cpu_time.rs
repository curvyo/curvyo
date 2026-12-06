//! The node copy and paste cost of `specs/0175-editing-basics` for 5 000 nodes, in thread CPU
//! time, never wall time: one subpath of 5 000 nodes, then 200 subpaths of 25, each under
//! 100 ms for the copy and for the paste into the object and as a new object. Debug builds get
//! twelve times the budget.

#![allow(clippy::unwrap_used, missing_docs, clippy::cast_precision_loss)]

mod cpu_time;

use std::time::Duration;

use cpu_time::CpuInstant;
use curvyo_document_core::{AnchorId, Document, NewAnchor, Point, Style, pack};
use curvyo_editor_wasm::{KeyInput, Session, Tool};

const BUDGET: Duration = Duration::from_millis(100);

fn scaled(budget: Duration) -> Duration {
    if cfg!(debug_assertions) {
        budget * 12
    } else {
        budget
    }
}

/// A session in the Node tool over one path made of `outlines` subpaths of `per_outline` nodes,
/// every node selected.
fn session_with(outlines: usize, per_outline: usize) -> Session {
    let document = Document::new(1);
    let mut next = 1_u64;
    let lists: Vec<(Vec<NewAnchor>, bool)> = (0..outlines)
        .map(|o| {
            let anchors = (0..per_outline)
                .map(|i| {
                    next += 1;
                    NewAnchor::corner(
                        AnchorId::new(1, next),
                        Point::new(i as f64 * 0.5, o as f64 * 3.0),
                    )
                })
                .collect();
            (anchors, false)
        })
        .collect();
    document.create_outlines(&lists, &Style::default()).unwrap();
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.resize_viewport(1200.0, 800.0);
    session.set_tool(Tool::Select);
    chord(&mut session, "a", false);
    session.set_tool(Tool::Node);
    chord(&mut session, "a", false);
    session
}

fn chord(session: &mut Session, key: &str, shift: bool) {
    session.key_down(KeyInput {
        key,
        ctrl: true,
        shift,
        ..KeyInput::default()
    });
}

fn measure(label: &str, outlines: usize, per_outline: usize) {
    let mut session = session_with(outlines, per_outline);
    let started = CpuInstant::now();
    chord(&mut session, "c", false);
    let copy = started.elapsed();
    let started = CpuInstant::now();
    chord(&mut session, "v", false);
    assert!(session.paste_held());
    let into = started.elapsed();
    let started = CpuInstant::now();
    chord(&mut session, "v", true);
    assert!(session.paste_held());
    let as_new = started.elapsed();
    println!("{label}: copy {copy:?}, paste into {into:?}, paste as new {as_new:?}");
    for (what, took) in [
        ("copy", copy),
        ("paste into", into),
        ("paste as new", as_new),
    ] {
        assert!(took <= scaled(BUDGET), "{label} {what} took {took:?}");
    }
}

#[test]
fn five_thousand_nodes_in_one_subpath_copy_and_paste_within_the_budget() {
    measure("1 x 5000", 1, 5000);
}

#[test]
fn five_thousand_nodes_in_two_hundred_subpaths_copy_and_paste_within_the_budget() {
    measure("200 x 25", 200, 25);
}
