//! The budget of `specs/0159-cutting-plotter` criterion 113 (`adrs.md` PL34), in thread CPU time:
//! on a page of 200 designs of 20 nodes each in one Cut with Box and weed lines Both, a move-drag
//! step of one design rebuilds the weeding and draws its frame within 16 ms, and a Spacing change
//! that affects all 200 within 50 ms, each through `Session::frame_draw_list` in the Operations
//! view. Asserted in release builds (`--release`), printed in debug.
#![allow(
    clippy::unwrap_used,
    clippy::many_single_char_names,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    missing_docs
)]

mod cpu_time;

use std::time::Duration;

use curvyo_document_core::{AnchorId, NewAnchor, NewOperation, NodeId, Point, pack, unpack};
use curvyo_editor_wasm::{Session, Tool};

const TIMED: bool = !cfg!(debug_assertions);

fn check(name: &str, took: Duration, budget: Duration) {
    eprintln!("{name}: {took:?} (thread CPU, budget {budget:?})");
    if TIMED {
        assert!(took <= budget, "{name}: {took:?} > {budget:?}");
    }
}

#[test]
fn p113_two_hundred_designs_with_box_and_weed_lines() {
    let mut s = Session::new(1);
    s.add_page_of_kind("curvyo.cutter", None).unwrap();
    let d = unpack(2, &s.pack("budget").unwrap()).unwrap();
    let page = d
        .manufacturings()
        .into_iter()
        .find(|m| m.process == "curvyo.cutter")
        .and_then(|m| m.page)
        .unwrap();
    let o = page.origin;
    let (w, h) = (page.size.width.as_mm(), page.size.height.as_mm());
    let (dx, dy) = ((w - 10.0) / 20.0, (h - 10.0) / 10.0);
    let r = dx.min(dy) * 0.25;
    let centre = |i: u64| {
        Point::new(
            o.x + 5.0 + dx * ((i % 20) as f64 + 0.5),
            o.y + 5.0 + dy * ((i / 20) as f64 + 0.5),
        )
    };
    let items: Vec<NodeId> = (0..200_u64)
        .map(|i| {
            let anchors: Vec<NewAnchor> = (0..20_u64)
                .map(|k| {
                    let a = k as f64 * std::f64::consts::TAU / 20.0;
                    let c = centre(i);
                    let p = Point::new(c.x + r * libm::cos(a), c.y + r * libm::sin(a));
                    NewAnchor::corner(AnchorId::new(1, i * 20 + k + 10), p)
                })
                .collect();
            d.create_path(&anchors, true)
        })
        .collect();
    let members: Vec<Vec<NodeId>> = items.iter().map(|&id| vec![id]).collect();
    let cut = d
        .add_operation(
            page.kind.manufacturing().unwrap(),
            &NewOperation {
                kind: "cut",
                name: "Cut 1",
                settings: None,
            },
            0,
            &members,
        )
        .unwrap();
    let mut s = Session::open(3, &pack(&d, "budget").unwrap()).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    s.set_tool(Tool::Select);
    assert!(s.activate_page(&page.id));
    for (field, text) in [("weeding_box", "true"), ("weeding_lines", "true")] {
        assert_eq!(s.edit_plotter_setting(cut, field, text), Ok(true));
    }
    let plain = s.frame_draw_list().triangles.len();
    assert!(plain > 0);
    // One move-drag step of one design.
    let c = centre(0);
    let at = Point::new(c.x + r, c.y);
    s.pointer_hover(at, false, false);
    s.pointer_down(at, false);
    let _ = s.frame_draw_list();
    let to = Point::new(at.x + 1.0, at.y + 0.5);
    let ((), step) = cpu_time::cpu_time_of(|| {
        s.pointer_hover(to, false, false);
        let _ = s.frame_draw_list();
    });
    s.pointer_up(to, false, false);
    check(
        "0159 113: one move-drag step with weeding",
        step,
        Duration::from_millis(16),
    );
    let _ = s.frame_draw_list();
    // A Spacing change: every design's weed lines again.
    let ((), spacing) = cpu_time::cpu_time_of(|| {
        assert_eq!(
            s.edit_plotter_setting(cut, "weeding_spacing_mm", "5"),
            Ok(true)
        );
        let _ = s.frame_draw_list();
    });
    check(
        "0159 113: a Spacing change",
        spacing,
        Duration::from_millis(50),
    );
}
