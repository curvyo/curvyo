//! Scribble delete at session level (`specs/0158-pen-display` slice 5 part 5c, criteria 25 to
//! 31): a zigzag with Shape mode on, fed as flat `PenSample` batches.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::many_single_char_names,
    clippy::assert_is_empty,
    missing_docs
)]

use curvyo_document_core::{
    AnchorId, Direction, Document, NewAnchor, NodeId, ObjectSnapshot, Point, pack, unpack,
};
use curvyo_editor_wasm::{Session, Tool};
use curvyo_ui_core::PEN_SAMPLE_STRIDE;

fn mm_per_px(s: &Session) -> f64 {
    s.screen_to_document(1.0, 0.0).x - s.screen_to_document(0.0, 0.0).x
}

fn record(s: &Session, at: (f64, f64), phase: f64, time: f64) -> Vec<f64> {
    let o = s.screen_to_document(0.0, 0.0);
    let k = mm_per_px(s);
    vec![
        (at.0 - o.x) / k,
        (at.1 - o.y) / k,
        0.5,
        f64::NAN,
        f64::NAN,
        0.0,
        phase,
        0.0,
        time,
    ]
}

/// A zigzag of `legs` horizontal legs from x0 to x1, starting at y and 2 mm lower each leg,
/// one sample per mm.
fn zigzag(legs: usize, x0: f64, x1: f64, y: f64) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for leg in 0..legs {
        let (a, b) = if leg % 2 == 0 { (x0, x1) } else { (x1, x0) };
        let n = (b - a).abs().ceil() as usize;
        for k in 0..n {
            let t = k as f64 / n as f64;
            out.push((a + t * (b - a), y + 2.0 * (leg as f64 + t)));
        }
    }
    out
}

fn contact(s: &Session, pts: &[(f64, f64)]) -> Vec<f64> {
    pts.iter()
        .enumerate()
        .flat_map(|(i, &at)| record(s, at, 1.0, 1000.0 + 4.0 * i as f64))
        .collect()
}

fn lift_record(s: &Session, pts: &[(f64, f64)]) -> Vec<f64> {
    record(
        s,
        *pts.last().unwrap(),
        0.0,
        1000.0 + 4.0 * pts.len() as f64 + 5.0,
    )
}

fn draw(s: &mut Session, pts: &[(f64, f64)]) {
    let mut flat = contact(s, pts);
    flat.extend(lift_record(s, pts));
    for part in flat.chunks(32 * PEN_SAMPLE_STRIDE) {
        s.pen_samples(part);
    }
}

fn rect(d: &Document, (x, y): (f64, f64), (w, h): (f64, f64), tag: u64) -> NodeId {
    let a = |k: u64, px: f64, py: f64| {
        NewAnchor::corner(AnchorId::new(70, tag + k), Point::new(px, py))
    };
    d.create_path(
        &[
            a(0, x, y),
            a(1, x + w, y),
            a(2, x + w, y + h),
            a(3, x, y + h),
        ],
        true,
    )
}

fn square(d: &Document, x: f64, y: f64, side: f64, tag: u64) -> NodeId {
    rect(d, (x, y), (side, side), tag)
}

/// Three 20 mm squares side by side at y 20 to 40: x 10, 40, 70.
fn three_squares() -> (Document, [NodeId; 3]) {
    let d = Document::new(70);
    let ids = [
        square(&d, 10.0, 20.0, 20.0, 1),
        square(&d, 40.0, 20.0, 20.0, 11),
        square(&d, 70.0, 20.0, 20.0, 21),
    ];
    (d, ids)
}

fn session_of(d: &Document, shape: bool) -> Session {
    let mut s = Session::open(71, &pack(d, "t").unwrap()).unwrap();
    let _ = s.draw_list();
    s.set_tool(Tool::Pencil);
    s.set_pencil_shape(shape);
    s
}

fn ids(s: &Session) -> Vec<NodeId> {
    unpack(7, &s.pack("t").unwrap()).unwrap().object_ids()
}

#[test]
fn c25_c27_a_zigzag_over_two_squares_deletes_them_in_one_step_and_writes_no_stroke() {
    let (d, [a, b, c]) = three_squares();
    let mut s = session_of(&d, true);
    // Over the first two squares only: x 5 to 65.
    let pts = zigzag(8, 5.0, 65.0, 25.0);
    let mut flat = contact(&s, &pts);
    s.pen_samples(&flat);
    assert_eq!(
        s.pencil_scribble_hits().len(),
        2,
        "highlighted before the lift"
    );
    flat = lift_record(&s, &pts);
    s.pen_samples(&flat);
    assert_eq!(
        ids(&s),
        vec![c],
        "both squares went and no stroke was written"
    );
    assert_eq!(s.undo_len(), 1);
    assert_eq!(
        s.history_target_name(Direction::Undo).as_deref(),
        Some("Scribble delete")
    );
    assert_eq!(s.selected_object_count(), 0);
    let _ = s.undo();
    assert_eq!(ids(&s), vec![a, b, c], "Undo restores them");
    assert!(s.pencil_scribble_hits().is_empty());
}

#[test]
fn c27_a_scribble_over_nothing_is_an_ordinary_stroke() {
    let (d, _) = three_squares();
    let mut s = session_of(&d, true);
    draw(&mut s, &zigzag(8, 10.0, 80.0, 100.0));
    assert_eq!(ids(&s).len(), 4);
    assert_eq!(
        s.history_target_name(Direction::Undo).as_deref(),
        Some("Pencil stroke")
    );
}

#[test]
fn c27_more_than_20_objects_change_nothing_and_say_so() {
    let d = Document::new(70);
    for k in 0..25 {
        let _ = rect(
            &d,
            (5.0 + 4.0 * f64::from(k), 18.0),
            (2.0, 16.0),
            1 + 10 * u64::from(k as u16),
        );
    }
    let mut s = session_of(&d, true);
    let pts = zigzag(8, 0.0, 110.0, 19.0);
    s.pen_samples(&contact(&s, &pts));
    assert!(s.pencil_scribble_hits().len() > 20);
    s.pen_samples(&lift_record(&s, &pts));
    assert_eq!(ids(&s).len(), 25, "nothing deleted, no stroke");
    assert_eq!(s.undo_len(), 0);
    assert_eq!(
        s.take_unsupported_width_notice(),
        "The scribble touches 25 objects, more than 20. Nothing was changed."
    );
}

#[test]
fn c28_escape_deletes_nothing() {
    let (d, _) = three_squares();
    let mut s = session_of(&d, true);
    let pts = zigzag(8, 5.0, 65.0, 25.0);
    s.pen_samples(&contact(&s, &pts));
    assert_eq!(s.pencil_scribble_hits().len(), 2);
    let _ = s.escape();
    assert!(s.pencil_scribble_hits().is_empty());
    s.pen_samples(&lift_record(&s, &pts));
    assert_eq!(ids(&s).len(), 3);
    assert_eq!(s.undo_len(), 0);
}

#[test]
fn c29_with_shape_off_a_zigzag_is_an_ordinary_stroke() {
    let (d, _) = three_squares();
    let mut s = session_of(&d, false);
    let pts = zigzag(8, 5.0, 65.0, 25.0);
    s.pen_samples(&contact(&s, &pts));
    assert!(s.pencil_scribble_hits().is_empty());
    s.pen_samples(&lift_record(&s, &pts));
    assert_eq!(ids(&s).len(), 4);
}

#[test]
fn c26_two_legs_are_not_enough_and_a_locked_object_is_never_hit() {
    let (d, [a, b, _]) = three_squares();
    d.set_node_locked(&[b], true).unwrap();
    let mut s = session_of(&d, true);
    // Legs from x 5 to 65 cross the first square on every leg, the locked second too.
    draw(&mut s, &zigzag(8, 5.0, 65.0, 25.0));
    let left = ids(&s);
    assert!(!left.contains(&a), "the first went");
    assert!(left.contains(&b), "the locked one stays");
}

#[test]
fn c30_a_selected_object_is_hit_like_any_other() {
    let (d, [a, _, c]) = three_squares();
    let mut s = session_of(&d, true);
    s.set_tool(Tool::Select);
    let p = Point::new(10.0, 30.0);
    s.pointer_hover(p, false, false);
    s.pointer_down(p, false);
    s.pointer_up(p, false, false);
    assert_eq!(s.selected_object_count(), 1);
    s.set_tool(Tool::Pencil);
    draw(&mut s, &zigzag(8, 5.0, 65.0, 25.0));
    assert_eq!(ids(&s), vec![c]);
    assert_eq!(s.selected_object_count(), 0);
    let _ = s.undo();
    assert!(ids(&s).contains(&a));
    assert_eq!(
        s.selected_object_count(),
        1,
        "Undo restores the previous selection"
    );
}

#[test]
fn c25_a_circle_drawn_in_shape_mode_is_a_shape_not_a_scribble() {
    let (d, _) = three_squares();
    let mut s = session_of(&d, true);
    let pts: Vec<(f64, f64)> = (0..=360)
        .map(|i| {
            let t = std::f64::consts::TAU * f64::from(i) / 360.0;
            (40.0 + 25.0 * libm::cos(t), 30.0 + 25.0 * libm::sin(t))
        })
        .collect();
    draw(&mut s, &pts);
    let doc = unpack(7, &s.pack("t").unwrap()).unwrap();
    let all = doc.object_ids();
    assert_eq!(all.len(), 4);
    assert!(matches!(
        doc.object(all[3]),
        Some(ObjectSnapshot::Primitive(_))
    ));
}

#[test]
fn c26_a_group_is_hit_as_a_whole_when_a_member_is_hit() {
    let (d, [a, b, c]) = three_squares();
    // The third square, far from the scribble, is grouped with the first.
    let _group = d.group_objects(&[a, c]).unwrap();
    let mut s = session_of(&d, true);
    // Over the first square only: x 5 to 35.
    let pts = zigzag(8, 5.0, 35.0, 25.0);
    s.pen_samples(&contact(&s, &pts));
    let lit = s.pencil_scribble_hits().to_vec();
    assert!(
        lit.len() == 2 && lit.contains(&a) && lit.contains(&c),
        "both members are highlighted: {lit:?}"
    );
    s.pen_samples(&lift_record(&s, &pts));
    assert_eq!(ids(&s), vec![b], "the whole group went");
    let _ = s.undo();
    assert_eq!(ids(&s).len(), 3, "Undo restores the group");
}

#[test]
fn c26_a_nested_group_goes_with_its_outermost_group() {
    let (d, [a, b, c]) = three_squares();
    let inner = d.group_objects(&[b, c]).unwrap();
    let _outer = d.group_objects(&[a, inner]).unwrap();
    let lone = square(&d, 10.0, 120.0, 20.0, 31);
    let mut s = session_of(&d, true);
    // Over the first square only, a member of the outer group.
    draw(&mut s, &zigzag(8, 5.0, 35.0, 25.0));
    assert_eq!(
        ids(&s),
        vec![lone],
        "the outer group with the inner one went"
    );
}
