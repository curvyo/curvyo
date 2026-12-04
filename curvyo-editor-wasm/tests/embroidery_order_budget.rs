//! The budgets of `specs/0160-embroidery` criterion 117 not timed by
//! `embroidery_travel_budget.rs`: the order of 1,000 items within 50 ms, a Start marker drag on a
//! 50 x 50 mm Tatami with Travel off within 16 ms per pointer move (the move and its frame), and
//! with the sewing marks of a selected item a frame without an edit and a hover move on the 20
//! Tatamis of criterion 33 (a) within 16 ms, in thread CPU time, median of the runs. Asserted in
//! release builds (`--release`), printed in debug.
#![allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    missing_docs
)]

mod cpu_time;

use std::time::Duration;

use curvyo_document_core::{
    AnchorId, Document, NewAnchor, NewOperation, NodeId, Page, Point, SettingsStep, SettingsWrite,
    Vec2, pack, unpack,
};
use curvyo_editor_wasm::{Session, Tool};
use curvyo_embroidery_core::{
    EmbroiderySettings, ItemOutline, ItemSewing, ItemStitches, Mm, OpKind, OperationStitches,
    Order, PlanItem, SewingOrder, TenthMm, ThreadColour, assemble_plan, item_stitches,
};
use serde_json::{Value, json};

const TIMED: bool = !cfg!(debug_assertions);

fn check(name: &str, took: Duration, budget: Duration) {
    eprintln!("{name}: {took:?} (thread CPU, median, budget {budget:?})");
    if TIMED {
        assert!(took <= budget, "{name}: {took:?} > {budget:?}");
    }
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

/// A 6 mm running line, item `k` of a 40 x 25 grid at 7 mm pitch.
fn line_item(k: usize) -> PlanItem {
    let (x, y) = ((k % 40) as f64 * 7.0, (k / 40) as f64 * 7.0);
    let corner = |p: Point| (p, Vec2::ZERO, Vec2::ZERO);
    PlanItem {
        outlines: vec![ItemOutline {
            anchors: vec![
                corner(Point::new(x, y)),
                corner(Point::new(x + 6.0, y + 0.5)),
            ],
            closed: false,
        }],
        stroke_width: Mm::saturating(0.0),
        width_points: Vec::new(),
        stacking: k as u32,
        guide: None,
        centre: None,
        sewing: ItemSewing::default(),
        lettering: None,
    }
}

#[test]
fn e117_the_order_of_a_thousand_items_within_50_ms() {
    let centre = Point::new(140.0, 90.0);
    for order in [
        Order::Nearest,
        Order::Drawing,
        Order::RightToLeft,
        Order::LeftToRight,
    ] {
        let sewing = SewingOrder {
            order,
            ..SewingOrder::default()
        };
        let stitched: Vec<(u32, ItemStitches)> = (0..1_000)
            .map(|k| {
                let item = line_item(k);
                let s = item_stitches(
                    (
                        OpKind::Running,
                        EmbroiderySettings::default(),
                        &curvyo_embroidery_core::PatternInput::default(),
                    ),
                    sewing,
                    &item,
                    centre,
                    TenthMm::new(121),
                );
                (item.stacking, s)
            })
            .collect();
        let items: Vec<(u32, &ItemStitches)> = stitched.iter().map(|(k, s)| (*k, s)).collect();
        let ops = [OperationStitches {
            thread: ThreadColour::rgb(0x1E, 0x50, 0xA0),
            items: &items,
            sewing,
        }];
        let times = (0..9)
            .map(|_| {
                let (plan, took) = cpu_time::cpu_time_of(|| assemble_plan(&ops, TenthMm::new(50)));
                assert_eq!(plan.blocks.len(), 1_000);
                took
            })
            .collect();
        check(
            &format!("0160 117: the order of 1,000 items ({order:?})"),
            median(times),
            Duration::from_millis(50),
        );
    }
}

/// A document with one embroidery page holding a 50 x 50 mm Tatami with Travel off, the page and
/// the square's corner points.
fn tatami_document() -> (Document, Page, NodeId, [Point; 4]) {
    let mut s = Session::new(1);
    s.add_page_of_kind("curvyo.embroidery", None).unwrap();
    let d = unpack(2, &s.pack("budget").unwrap()).unwrap();
    let page = d
        .manufacturings()
        .into_iter()
        .find(|m| m.process == "curvyo.embroidery")
        .and_then(|m| m.page)
        .unwrap();
    let o = Point::new(page.origin.x + 40.0, page.origin.y + 40.0);
    let corners = [
        o,
        Point::new(o.x + 50.0, o.y),
        Point::new(o.x + 50.0, o.y + 50.0),
        Point::new(o.x, o.y + 50.0),
    ];
    let anchors: Vec<NewAnchor> = corners
        .iter()
        .zip(1..)
        .map(|(&p, k)| NewAnchor::corner(AnchorId::new(1, k), p))
        .collect();
    let id = d.create_path(&anchors, true);
    let op = d
        .add_operation(
            page.kind.manufacturing().unwrap(),
            &NewOperation {
                kind: "tatami",
                name: "Tatami 1",
                settings: None,
            },
            0,
            &[vec![id]],
        )
        .unwrap();
    let Value::Object(value) = json!({
        "angle_deg": 0, "row_spacing_mm": 0.25, "thread_colour": "#C8102E", "travel": false
    }) else {
        unreachable!()
    };
    d.write_operation_settings(
        SettingsStep::EditSettings,
        &[SettingsWrite {
            operation: op,
            value: Some(value),
        }],
    )
    .unwrap();
    (d, page, op, corners)
}

#[test]
fn e117_a_start_marker_drag_on_a_50_mm_tatami_within_16_ms_per_move() {
    let (d, page, op, corners) = tatami_document();
    let mut s = Session::open(3, &pack(&d, "budget").unwrap()).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    s.set_tool(Tool::Select);
    assert!(s.activate_page(&page.id));
    // Select the square by its edge and set its Start at the bottom-left corner.
    let edge = Point::new(corners[0].x + 25.0, corners[0].y);
    s.pointer_down(edge, false);
    s.pointer_up(edge, false, false);
    let start = corners[3];
    assert_eq!(
        s.edit_operation_field(op, "item_fill_start", &format!("{},{}", start.x, start.y)),
        Ok(true)
    );
    let _ = s.frame_draw_list();
    let steps = s.undo_len();
    s.pointer_hover(start, false, false);
    s.pointer_down(start, false);
    let _ = s.frame_draw_list();
    let _ = s.stitch_regenerations_for_tests();
    let times: Vec<Duration> = (1..=20)
        .map(|k| {
            let to = Point::new(start.x + f64::from(k), start.y - f64::from(k) * 0.8);
            let ((), took) = cpu_time::cpu_time_of(|| {
                s.pointer_hover(to, false, false);
                let _ = s.frame_draw_list();
            });
            took
        })
        .collect();
    assert!(
        s.stitch_regenerations_for_tests() >= 19,
        "the item redraws on every move"
    );
    let to = Point::new(start.x + 20.0, start.y - 16.0);
    s.pointer_up(to, false, false);
    assert_eq!(s.undo_len(), steps + 1, "one step on release");
    assert_eq!(
        s.history_target_name(curvyo_document_core::Direction::Undo)
            .as_deref(),
        Some("Move start point")
    );
    check(
        "0160 117: a Start marker drag on a 50 x 50 mm Tatami, Travel off, per move",
        median(times),
        Duration::from_millis(16),
    );
}

#[test]
fn e117_a_still_frame_and_a_hover_with_a_selected_tatami_among_twenty() {
    let mut s = Session::new(1);
    s.add_page_of_kind("curvyo.embroidery", None).unwrap();
    let d = unpack(2, &s.pack("budget").unwrap()).unwrap();
    let page = d
        .manufacturings()
        .into_iter()
        .find(|m| m.process == "curvyo.embroidery")
        .and_then(|m| m.page)
        .unwrap();
    let o = page.origin;
    let mut items = Vec::new();
    for i in 0..20_u64 {
        let at = Point::new(
            o.x + 5.0 + (i % 4) as f64 * 35.0,
            o.y + 5.0 + (i / 4) as f64 * 35.0,
        );
        let corners = [
            at,
            Point::new(at.x + 30.0, at.y),
            Point::new(at.x + 30.0, at.y + 30.0),
            Point::new(at.x, at.y + 30.0),
        ];
        let anchors: Vec<NewAnchor> = corners
            .iter()
            .zip(i * 10 + 10..)
            .map(|(&p, k)| NewAnchor::corner(AnchorId::new(1, k), p))
            .collect();
        items.push(vec![d.create_path(&anchors, true)]);
    }
    let op = d
        .add_operation(
            page.kind.manufacturing().unwrap(),
            &NewOperation {
                kind: "tatami",
                name: "Tatami 1",
                settings: None,
            },
            0,
            &items,
        )
        .unwrap();
    let Value::Object(value) = json!({
        "angle_deg": 0, "row_spacing_mm": 0.25, "thread_colour": "#C8102E"
    }) else {
        unreachable!()
    };
    d.write_operation_settings(
        SettingsStep::EditSettings,
        &[SettingsWrite {
            operation: op,
            value: Some(value),
        }],
    )
    .unwrap();
    let mut s = Session::open(3, &pack(&d, "budget").unwrap()).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    s.set_tool(Tool::Select);
    assert!(s.activate_page(&page.id));
    let edge = Point::new(o.x + 20.0, o.y + 5.0);
    s.pointer_down(edge, false);
    s.pointer_up(edge, false, false);
    let first = s.frame_draw_list();
    assert!(first.triangles.len() / 12 >= 20_000, "every stitch drawn");
    let still = median(
        (0..9)
            .map(|_| cpu_time::cpu_time_of(|| s.frame_draw_list()).1)
            .collect(),
    );
    check(
        "0160 117: a frame without an edit, one Tatami of 20 selected",
        still,
        Duration::from_millis(16),
    );
    let hover = median(
        (1..=9)
            .map(|k| {
                let to = Point::new(o.x + 60.0 + f64::from(k), o.y + 2.0);
                cpu_time::cpu_time_of(|| {
                    s.pointer_hover(to, false, false);
                    let _ = s.frame_draw_list();
                })
                .1
            })
            .collect(),
    );
    check(
        "0160 117: a hover move and its frame, one Tatami of 20 selected",
        hover,
        Duration::from_millis(16),
    );
}
