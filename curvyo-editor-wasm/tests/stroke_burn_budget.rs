//! `specs/0166-stroke-burn` criterion 22 (b), `adrs.md` B9, in thread CPU time: the session's
//! page job of 200 stroked items of 20 nodes with Burns Stroke, cold (every stroke area made)
//! within 400 ms, and after a power edit (memo warm, plans cached) within 16 ms; and the
//! Operations view of 200 such items in a Cut-out with Both redrawn after a pan within 16 ms (the
//! union of each leaf memoised, `cut_out_unions.rs`). Asserted in release builds, printed in
//! debug.
#![allow(clippy::unwrap_used, clippy::cast_precision_loss, missing_docs)]

mod cpu_time;

use std::time::Duration;

use curvyo_document_core::{
    AnchorId, Document, DocumentSize, Length, NewAnchor, NewOperation, NewOutputPage, NodeId,
    Point, StyleEdit, pack,
};
use curvyo_editor_wasm::{Session, Tool};
use serde_json::{Value, json};

const TIMED: bool = !cfg!(debug_assertions);

fn check(name: &str, took: Duration, budget: Duration) {
    eprintln!("{name}: {took:?} (thread CPU, budget {budget:?})");
    if TIMED {
        assert!(took <= budget, "{name}: {took:?} > {budget:?}");
    }
}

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

fn stroked_session(kind: &str, burn: &str) -> (Session, NodeId) {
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
    let items: Vec<NodeId> = (0..200_u64)
        .map(|i| {
            polygon(
                &d,
                o.x + 10.0 + (i % 20) as f64 * 12.0,
                o.y + 10.0 + (i / 20) as f64 * 12.0,
                i * 20 + 10,
            )
        })
        .collect();
    d.edit_style(&items, &StyleEdit::StrokeWidth(Length::from_mm(2.0)))
        .unwrap();
    let m = laser.kind.manufacturing().unwrap();
    let members: Vec<Vec<NodeId>> = items.iter().map(|&id| vec![id]).collect();
    let op = d
        .add_operation(
            m,
            &NewOperation {
                kind,
                name: "Op 1",
                settings: None,
            },
            0,
            &members,
        )
        .unwrap();
    let Value::Object(options) = json!({"burn": burn, "z_offset_mm": 0.0}) else {
        unreachable!()
    };
    d.write_operation_options(op, &options).unwrap();
    let mut s = Session::open(4, &pack(&d, "budget").unwrap()).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    s.set_tool(Tool::Select);
    s.load_machine_profiles_json("[]");
    s.load_materials(&[], None);
    assert!(s.activate_page(&laser.id));
    (s, op)
}

#[test]
fn the_page_job_of_200_stroked_items_builds_cold_within_400_ms_and_warm_within_16_ms() {
    let (mut s, op) = stroked_session("cut", "stroke");
    let (json, took) = cpu_time::cpu_time_of(|| s.output_group_json());
    assert!(json.contains("Burn 8.7"), "the stroke loops burn: {json}");
    check("0166 22 (b) cold", took, Duration::from_millis(400));
    assert_eq!(
        s.edit_operation_setting(op, "main", "power", 70.0),
        Ok(true)
    );
    let (_, took) = cpu_time::cpu_time_of(|| s.output_group_json());
    check(
        "0166 22 (b) after a power edit",
        took,
        Duration::from_millis(16),
    );
}

#[test]
fn the_operations_view_of_200_cut_out_both_items_redraws_after_a_pan_within_16_ms() {
    let (mut s, _) = stroked_session("cut_out", "both");
    assert_ne!(s.draw_list().triangle_count(), 0);
    s.begin_pan(400.0, 300.0);
    s.pan_to(430.0, 320.0);
    s.end_pan();
    let (list, took) = cpu_time::cpu_time_of(|| s.draw_list());
    assert_ne!(list.triangle_count(), 0);
    check(
        "0166 Cut-out Both redraw after a pan",
        took,
        Duration::from_millis(16),
    );
}
