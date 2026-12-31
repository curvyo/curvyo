//! The frame budgets of `specs/bn46-cnc-flat-and-round-operations` criteria 15, 32 and 41 (`adrs.md`
//! FR9; the builds are in `cnc_flat_budget.rs`), in thread CPU time through
//! `Session::frame_draw_list` with the Operations view on: a frame without an edit within 16 ms on
//! each kind's page, a Step-over or Angle change of a Face and a Width change of a Chamfer within
//! 100 ms, and one move-drag step of one Dogbone slot or Bore item within 16 ms. Asserted in
//! release builds, printed in debug.
#![allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::many_single_char_names,
    missing_docs
)]

mod cpu_time;

use std::time::Duration;

use curvyo_document_core::{
    AnchorId, Document, EllipseFrame, Length, NewAnchor, NewOperation, NodeId, Page, Point, Style,
    pack, unpack,
};
use curvyo_editor_wasm::{Session, Tool};

const TIMED: bool = !cfg!(debug_assertions);
const FRAME: Duration = Duration::from_millis(16);
const REBUILD: Duration = Duration::from_millis(100);

fn check(name: &str, took: Duration, budget: Duration) {
    eprintln!("{name}: {took:?} (thread CPU, budget {budget:?})");
    if TIMED {
        assert!(took <= budget, "{name}: {took:?} > {budget:?}");
    }
}

/// A document with one CNC page (from Add page) and that page.
fn cnc_document() -> (Document, Page) {
    let mut s = Session::new(1);
    s.add_page_of_kind("curvyo.cnc", None).unwrap();
    let d = unpack(2, &s.pack("budget").unwrap()).unwrap();
    let page = d
        .manufacturings()
        .into_iter()
        .find(|m| m.process == "curvyo.cnc")
        .and_then(|m| m.page)
        .unwrap();
    (d, page)
}

fn path(d: &Document, points: &[Point], first: u64) -> NodeId {
    d.create_path(&anchors(points, first), true)
}

fn anchors(points: &[Point], first: u64) -> Vec<NewAnchor> {
    points
        .iter()
        .zip(first..)
        .map(|(&p, k)| NewAnchor::corner(AnchorId::new(1, k), p))
        .collect()
}

/// A compound shape of 20 nodes about `c`: a 20-gon of 12 mm with a hole of 4 mm.
fn ring(d: &Document, c: Point, first: u64) -> NodeId {
    d.create_outlines(
        &[
            (anchors(&gon(c, 12.0, 20), first), true),
            (anchors(&gon(c, 4.0, 20), first + 20), true),
        ],
        &Style::default(),
    )
    .unwrap()
}

fn gon(c: Point, r: f64, n: usize) -> Vec<Point> {
    (0..n)
        .map(|k| {
            let a = k as f64 * std::f64::consts::TAU / n as f64;
            Point::new(c.x + r * libm::cos(a), c.y + r * libm::sin(a))
        })
        .collect()
}

fn operation(d: &Document, page: &Page, kind: &str, members: &[Vec<NodeId>]) -> NodeId {
    d.add_operation(
        page.kind.manufacturing().unwrap(),
        &NewOperation {
            kind,
            name: &format!("{kind} 1"),
            settings: None,
        },
        0,
        members,
    )
    .unwrap()
}

fn session_of(d: &Document, page: &Page) -> Session {
    let mut s = Session::open(3, &pack(d, "budget").unwrap()).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    s.set_tool(Tool::Select);
    assert!(s.activate_page(&page.id));
    s
}

/// The first frame drawn, then a frame without an edit timed.
fn still_frame(s: &mut Session, name: &str) {
    let _ = s.frame_draw_list();
    let ((), still) = cpu_time::cpu_time_of(|| {
        let _ = s.frame_draw_list();
    });
    check(&format!("{name}: a frame without an edit"), still, FRAME);
}

/// The frame after `edit` of operation `op`'s `field`, timed.
fn change(s: &mut Session, op: NodeId, field: &str, text: &str, name: &str) {
    let _ = s.frame_draw_list();
    assert_eq!(s.edit_cnc_setting(op, field, text), Ok(true), "{field}");
    let ((), took) = cpu_time::cpu_time_of(|| {
        let _ = s.frame_draw_list();
    });
    check(name, took, REBUILD);
}

/// One Select move-drag step of the item under `at`, then its frame.
fn move_step(s: &mut Session, at: Point) -> Duration {
    s.pointer_hover(at, false, false);
    s.pointer_down(at, false);
    let _ = s.frame_draw_list();
    let to = Point::new(at.x + 1.0, at.y + 0.5);
    let ((), took) = cpu_time::cpu_time_of(|| {
        s.pointer_hover(to, false, false);
        let _ = s.frame_draw_list();
    });
    s.pointer_up(to, false, false);
    took
}

/// Centres of `count` cells `step` mm apart, 40 to a row, from the page's corner.
fn grid(page: &Page, count: usize, (dx, dy): (f64, f64)) -> Vec<Point> {
    let o = page.origin;
    (0..count)
        .map(|i| {
            Point::new(
                o.x + 10.0 + dx * ((i % 40) as f64 + 0.5),
                o.y + 10.0 + dy * ((i / 40) as f64 + 0.5),
            )
        })
        .collect()
}

#[test]
fn c15_a_face_frame_without_an_edit_and_a_step_over_or_angle_change() {
    let (d, page) = cnc_document();
    let items: Vec<Vec<NodeId>> = grid(&page, 100, (28.0, 28.0))
        .into_iter()
        .enumerate()
        .map(|(i, c)| {
            let k = i as u64 * 40 + 10;
            vec![ring(&d, c, k)]
        })
        .collect();
    let _ = operation(&d, &page, "face", &items);
    let mut s = session_of(&d, &page);
    still_frame(&mut s, "bn46 15: a Face of 100 compound shapes");
    // A rebuild is timed on one Face of a 200 x 200 mm square (Proposal: the criterion names no
    // area; 300 mm does not fit the default page).
    let (d, page) = cnc_document();
    let o = page.origin;
    let side = 200.0_f64
        .min(page.size.width.as_mm() - 20.0)
        .min(page.size.height.as_mm() - 20.0);
    let square = [
        Point::new(o.x + 10.0, o.y + 10.0),
        Point::new(o.x + 10.0 + side, o.y + 10.0),
        Point::new(o.x + 10.0 + side, o.y + 10.0 + side),
        Point::new(o.x + 10.0, o.y + 10.0 + side),
    ];
    let item = path(&d, &square, 10);
    let face = operation(&d, &page, "face", &[vec![item]]);
    let mut s = session_of(&d, &page);
    change(
        &mut s,
        face,
        "step_over_pct",
        "30",
        "bn46 15: a Step-over change",
    );
    change(&mut s, face, "angle_deg", "45", "bn46 15: an Angle change");
}

#[test]
fn c32_a_thousand_chamfer_items_frame_without_an_edit_and_a_width_change() {
    let (d, page) = cnc_document();
    let (w, h) = (page.size.width.as_mm(), page.size.height.as_mm());
    let step = ((w - 20.0) / 40.0, (h - 20.0) / 25.0);
    let r = step.0.min(step.1) * 0.35;
    let items: Vec<Vec<NodeId>> = grid(&page, 1_000, step)
        .into_iter()
        .enumerate()
        .map(|(i, c)| vec![path(&d, &gon(c, r, 20), i as u64 * 20 + 10)])
        .collect();
    let op = operation(&d, &page, "chamfer", &items);
    let mut s = session_of(&d, &page);
    still_frame(&mut s, "bn46 32: 1,000 Chamfer items");
    change(&mut s, op, "width_mm", "0.5", "bn46 32: a Width change");
}

#[test]
fn c41_dogbone_slots_and_bore_circles_frames_and_one_item_edit() {
    let (d, page) = cnc_document();
    let (w, h) = (page.size.width.as_mm(), page.size.height.as_mm());
    let step = ((w - 20.0) / 40.0, (h - 20.0) / 25.0);
    let (sw, sh) = (step.0 * 0.7, (step.0 * 0.7).min(step.1 * 0.7).max(3.5));
    let centres = grid(&page, 1_000, step);
    let slots: Vec<Vec<NodeId>> = centres
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let p = [
                Point::new(c.x - sw / 2.0, c.y - sh / 2.0),
                Point::new(c.x + sw / 2.0, c.y - sh / 2.0),
                Point::new(c.x + sw / 2.0, c.y + sh / 2.0),
                Point::new(c.x - sw / 2.0, c.y + sh / 2.0),
            ];
            vec![path(&d, &p, i as u64 * 4 + 10)]
        })
        .collect();
    let _ = operation(&d, &page, "dogbone", &slots);
    let mut s = session_of(&d, &page);
    still_frame(&mut s, "bn46 41: 1,000 Dogbone slots");
    let at = Point::new(centres[0].x + sw / 2.0, centres[0].y);
    check(
        "bn46 41: one move-drag step of a Dogbone slot",
        move_step(&mut s, at),
        FRAME,
    );
    let (d, page) = cnc_document();
    let r = step.0.min(step.1) * 0.35;
    let circles: Vec<Vec<NodeId>> = grid(&page, 1_000, step)
        .iter()
        .map(|&center| {
            vec![d.create_ellipse(EllipseFrame {
                center,
                rx: Length::from_mm(r),
                ry: Length::from_mm(r),
            })]
        })
        .collect();
    let _ = operation(&d, &page, "bore", &circles);
    let mut s = session_of(&d, &page);
    still_frame(&mut s, "bn46 41: 1,000 Bore circles");
    let c = grid(&page, 1, step)[0];
    check(
        "bn46 41: one move-drag step of a Bore circle",
        move_step(&mut s, Point::new(c.x + r, c.y)),
        FRAME,
    );
}
