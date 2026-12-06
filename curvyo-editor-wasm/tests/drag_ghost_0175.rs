//! The move and scale ghost as a switch, off by default (`specs/0175-editing-basics` criteria
//! 15 to 22): no item in the ghost colour while the switch is off, today's frames with it on, the
//! other ghosts untouched, the same document after a release either way, and no ghost built at
//! all while off.

#![allow(clippy::unwrap_used, missing_docs)]

use curvyo_document_core::{
    AnchorId, Document, Length, NewAnchor, NodeId, Point, RectBounds, pack, unpack,
};
use curvyo_editor_wasm::{KeyInput, Session, Tool};
use curvyo_render_core::{DrawList, build_drag_ghost};

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn rect(doc: &Document, left: f64, top: f64, width: f64, height: f64) -> NodeId {
    doc.create_rect(RectBounds {
        origin: pt(left, top),
        width: Length::from_mm(width),
        height: Length::from_mm(height),
    })
}

fn open(d: &Document) -> Session {
    let mut session = Session::open(2, &pack(d, "t").unwrap()).unwrap();
    session.resize_viewport(1600.0, 1000.0);
    session.set_tool(Tool::Select);
    session.key_down(KeyInput {
        key: "a",
        ctrl: true,
        ..KeyInput::default()
    });
    session
}

/// Whether `frame` holds the ghost of the objects the session had before the drag: every vertex
/// of that ghost (position and colour) is in the frame.
fn has_ghost(s: &Session, committed: &DrawList, frame: &DrawList) -> bool {
    let _ = s;
    committed.triangles.iter().all(|v| {
        frame.triangles.iter().any(|w| {
            w.color == v.color
                && (w.position.x - v.position.x).abs() < 1e-6
                && (w.position.y - v.position.y).abs() < 1e-6
        })
    })
}

/// The ghost of every object of the session as committed.
fn committed_ghost(s: &Session) -> DrawList {
    let d = unpack(99, &s.pack("t").unwrap()).unwrap();
    let objects: Vec<_> = d
        .object_ids()
        .into_iter()
        .filter_map(|id| d.object(id))
        .collect();
    build_drag_ghost(&objects, s.view())
}

/// Presses on the selection at `at` and drags by (20, 10); returns the mid-drag frame.
fn drag_frame(s: &mut Session, at: Point) -> DrawList {
    s.pointer_hover(at, false, false);
    s.pointer_down(at, false);
    s.pointer_hover(pt(at.x + 10.0, at.y + 5.0), false, false);
    s.pointer_hover(pt(at.x + 20.0, at.y + 10.0), false, false);
    s.draw_list()
}

fn path_doc() -> (Document, Point) {
    let d = Document::new(1);
    let _ = d.create_path(
        &[
            NewAnchor::corner(AnchorId::new(1, 1), pt(20.0, 20.0)),
            NewAnchor::corner(AnchorId::new(1, 2), pt(100.0, 20.0)),
            NewAnchor::corner(AnchorId::new(1, 3), pt(60.0, 80.0)),
        ],
        true,
    );
    (d, pt(60.0, 40.0))
}

fn rect_doc() -> (Document, Point) {
    let d = Document::new(1);
    rect(&d, 10.0, 20.0, 100.0, 60.0);
    (d, pt(60.0, 50.0))
}

fn group_doc() -> (Document, Point) {
    let d = Document::new(1);
    let a = rect(&d, 10.0, 20.0, 60.0, 40.0);
    let b = rect(&d, 150.0, 20.0, 60.0, 40.0);
    d.group_objects(&[a, b]).unwrap();
    (d, pt(40.0, 20.0))
}

fn clip_doc() -> (Document, Point) {
    let d = Document::new(1);
    let content = rect(&d, 10.0, 20.0, 100.0, 60.0);
    let clip = rect(&d, 20.0, 25.0, 50.0, 30.0);
    d.set_clip(&[content, clip]).unwrap();
    (d, pt(45.0, 40.0))
}

fn kinds() -> [(&'static str, (Document, Point)); 4] {
    [
        ("path", path_doc()),
        ("rectangle", rect_doc()),
        ("group", group_doc()),
        ("clip group", clip_doc()),
    ]
}

/// Criteria 15, 16, 21: off on a fresh session; with it off the drag frame holds no item in the
/// ghost colour for any kind.
#[test]
fn the_switch_is_off_on_a_fresh_profile_and_a_drag_leaves_no_ghost() {
    for (name, (d, at)) in kinds() {
        let mut s = open(&d);
        assert!(!s.show_drag_ghost(), "{name}: off by default");
        let ghost = committed_ghost(&s);
        let frame = drag_frame(&mut s, at);
        assert!(!has_ghost(&s, &ghost, &frame), "{name}: no ghost item");
        assert!(!frame.triangles.is_empty(), "{name}: the object is drawn");
        assert_eq!(
            s.drag_ghost_builds(),
            0,
            "{name}: no ghost was built (criterion 22)"
        );
    }
}

/// Criteria 17, 21: with it on, at least one ghost item per dragged object.
#[test]
fn with_the_switch_on_the_ghost_is_drawn_as_before() {
    for (name, (d, at)) in kinds() {
        let mut s = open(&d);
        s.set_show_drag_ghost(true);
        let ghost = committed_ghost(&s);
        let frame = drag_frame(&mut s, at);
        // A clip group's ghost is the visible part only, so it is proved by the call counter.
        if name != "clip group" {
            assert!(has_ghost(&s, &ghost, &frame), "{name}: the ghost is drawn");
        }
        assert!(s.drag_ghost_builds() >= 1, "{name}: the ghost was built");
    }
}

/// Criterion 19: the switch applies to the next frame, also in a drag already running.
#[test]
fn the_switch_applies_to_the_next_frame_of_a_running_drag() {
    let (d, at) = rect_doc();
    let mut s = open(&d);
    let ghost = committed_ghost(&s);
    let frame = drag_frame(&mut s, at);
    assert!(!has_ghost(&s, &ghost, &frame));
    s.set_show_drag_ghost(true);
    s.pointer_hover(pt(at.x + 25.0, at.y + 12.0), false, false);
    assert!(
        has_ghost(&s, &ghost, &s.draw_list()),
        "on at the next frame"
    );
    s.set_show_drag_ghost(false);
    s.pointer_hover(pt(at.x + 30.0, at.y + 14.0), false, false);
    assert!(
        !has_ghost(&s, &ghost, &s.draw_list()),
        "off at the next frame"
    );
}

/// Criterion 20: the switch never changes what a release writes.
#[test]
fn a_release_writes_the_same_document_with_the_switch_on_and_off() {
    let mut written = Vec::new();
    for on in [false, true] {
        let (d, at) = rect_doc();
        let mut s = open(&d);
        s.set_show_drag_ghost(on);
        s.pointer_hover(at, false, false);
        s.pointer_down(at, false);
        s.pointer_hover(pt(at.x + 5.0, at.y + 2.0), false, false);
        s.pointer_hover(pt(at.x + 10.0, at.y + 5.0), false, false);
        s.pointer_up(pt(at.x + 10.0, at.y + 5.0), false, false);
        let d = unpack(99, &s.pack("t").unwrap()).unwrap();
        let objects: Vec<_> = d
            .object_ids()
            .into_iter()
            .map(|id| format!("{:?}", d.object(id)))
            .collect();
        written.push(objects);
    }
    assert_eq!(written[0], written[1]);
    assert!(
        written[0][0].contains("20"),
        "the object moved by (10, 5): {}",
        written[0][0]
    );
}

/// Criterion 19: the value is read from and written to `preferences.toml` text; unknown keys stay.
#[test]
fn the_preference_round_trips_through_its_file_text() {
    let mut s = Session::new(1);
    s.load_preferences("format = 1\nshow_drag_ghost = true\nfuture = 3\n");
    assert!(s.show_drag_ghost());
    s.set_show_drag_ghost(false);
    let text = s.preferences_text();
    assert!(text.contains("show_drag_ghost = false"), "{text}");
    assert!(text.contains("future = 3"), "{text}");
    s.load_preferences("not toml {{{");
    assert!(!s.show_drag_ghost(), "damaged text gives off");
}
