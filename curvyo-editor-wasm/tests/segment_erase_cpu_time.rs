//! CPU budget of Segment erase (`specs/0158-pen-display` slice 3 criterion 32, ADR 0095 amendment
//! S8), thread CPU time: on the grid of `0036` criterion 13 (50 horizontal and 50 vertical lines,
//! 2,500 crossings) one Segment erase of a line costs at most 200 ms at the lift and at most 3 ms
//! per hover frame in a release build
//! (`cargo test --release -p curvyo-editor-wasm --test budget segment_erase_cpu_time::`); debug builds get
//! twelve times the limits.

#![allow(clippy::unwrap_used, missing_docs)]

mod cpu_time;

use std::time::Duration;

use cpu_time::cpu_time_of;
use curvyo_document_core::{AnchorId, Document, NewAnchor, Point, pack, unpack};
use curvyo_editor_wasm::{Session, Tool};

const fn budget(native_us: u64) -> Duration {
    Duration::from_micros(if cfg!(debug_assertions) {
        12 * native_us
    } else {
        native_us
    })
}

fn grid() -> Session {
    let document = Document::new(1);
    let mut next = 0;
    let mut line = |a: (f64, f64), b: (f64, f64)| {
        let anchors = [a, b].map(|(x, y)| {
            next += 1;
            NewAnchor::corner(AnchorId::new(1, next), Point::new(x, y))
        });
        let _ = document.create_path(&anchors, false);
    };
    for k in 0..50 {
        let at = f64::from(k) * 10.0 + 5.0;
        line((0.0, at), (500.0, at));
        line((at, 0.0), (at, 500.0));
    }
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.resize_viewport(1200.0, 800.0);
    let _ = session.draw_list();
    session.set_tool(Tool::Pencil);
    session.set_pencil_erase_segment(true);
    session
}

/// A flat eraser record at document point `at`.
fn record(session: &Session, at: Point, phase: f64, time: f64) -> Vec<f64> {
    let origin = session.screen_to_document(0.0, 0.0);
    let unit = session.screen_to_document(1.0, 0.0);
    let px = 1.0 / (unit.x - origin.x);
    vec![
        (at.x - origin.x) * px,
        (at.y - origin.y) * px,
        0.5,
        f64::NAN,
        f64::NAN,
        1.0,
        phase,
        0.0,
        time,
    ]
}

#[test]
fn criterion_32_a_segment_erase_on_the_grid_is_quick() {
    let mut session = grid();
    // The horizontal line at y = 255 between the crossings at x = 245 and 255.
    let at = Point::new(250.0, 255.0);
    session.pen_samples(&record(&session, at, 0.0, 0.0));
    let _ = session.draw_list();
    let (_, hover) = cpu_time_of(|| {
        session.pen_samples(&record(&session, Point::new(250.5, 255.0), 0.0, 1.0));
        session.draw_list().triangle_count()
    });
    let mut stroke = Vec::new();
    for i in 0..=10 {
        stroke.extend(record(
            &session,
            Point::new(250.0, 254.0 + 0.2 * f64::from(i)),
            1.0,
            f64::from(i),
        ));
    }
    session.pen_samples(&stroke);
    let ((), lift) = cpu_time_of(|| session.pen_samples(&record(&session, at, 0.0, 20.0)));
    eprintln!("hover frame {hover:?}, lift {lift:?}");
    let document = unpack(2, &session.pack("test").unwrap()).unwrap();
    assert_eq!(
        document.object_ids().len(),
        101,
        "one line became two pieces"
    );
    assert!(hover <= budget(3000), "hover {hover:?}");
    assert!(lift <= budget(200_000), "lift {lift:?}");
}
