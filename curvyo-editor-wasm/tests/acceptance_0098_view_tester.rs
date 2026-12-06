//! Independent acceptance tests for `specs/0098-page-kinds` criteria 23 and 24 (bug 2026-12-07):
//! working on a page that is not the active one (a press on an object, a press on empty area of
//! its frame, a drag of an object from or onto it, a rubber band reaching it) never moves the
//! view; only an explicit page pick may. Covers the paths the customer did not name: same-kind
//! and other-kind drop targets, empty-area presses, and rubber bands.
//!
//! Written from the specification before the implementation was read. The view is compared at
//! four screen points and the scale, with tolerance 0.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::needless_pass_by_value,
    missing_docs
)]

use curvyo_document_core::{
    Document, DocumentSize, NewOutputPage, Page, PageKind, Point, RectBounds, pack,
};
use curvyo_editor_wasm::{Session, Tool};

const LASER: &str = "curvyo.laser";

/// The pages of one scene: the first drawing page, a second drawing page, a laser page and a
/// sketch page, each with one rectangle inside its frame (the sketch page stays empty).
struct Scene {
    session: Session,
    first: Page,
    drawing: Page,
    laser: Page,
    sketch: Page,
}

fn scene(peer: u64) -> Scene {
    let doc = Document::new(peer);
    let first = doc.pages()[0].clone();
    let drawing = doc.add_page_of(&PageKind::Drawing).unwrap();
    let laser = doc
        .add_output_page(NewOutputPage {
            process: LASER,
            label: "Laser",
            profile: None,
            work_area: DocumentSize::from_mm(400.0, 300.0),
        })
        .unwrap();
    let sketch = doc.add_page_of(&PageKind::Sketch).unwrap();
    let pages = doc.pages();
    let at = |id: &str| pages.iter().find(|p| p.id == id).unwrap().origin;
    let (o1, o2, o3) = (at(&first.id), at(&drawing.id), at(&laser.id));
    doc.batch("scene", |d| {
        for (o, x, y) in [(o1, 20.0, 20.0), (o2, 20.0, 20.0), (o3, 20.0, 20.0)] {
            let _ = d.create_rect(RectBounds::from_corners(
                Point::new(o.x + x, o.y + y),
                Point::new(o.x + x + 40.0, o.y + y + 20.0),
            ));
        }
    });
    let bytes = pack(&doc, "test").unwrap();
    let mut session = Session::open(peer, &bytes).unwrap();
    session.resize_viewport(1200.0, 800.0);
    // A view that is neither the default nor centred on any page.
    session.zoom_step(true, 600.0, 400.0);
    session.zoom_step(true, 100.0, 120.0);
    assert!(session.activate_page(&first.id));
    session.set_tool(Tool::Select);
    Scene {
        session,
        first,
        drawing,
        laser,
        sketch,
    }
}

/// The view transform: its scale and four screen points mapped to the document.
fn sample(s: &Session) -> (f64, [Point; 4]) {
    let v = s.view();
    (
        v.scale(),
        [
            v.screen_to_document(0.0, 0.0),
            v.screen_to_document(1200.0, 0.0),
            v.screen_to_document(0.0, 800.0),
            v.screen_to_document(600.0, 400.0),
        ],
    )
}

fn at(page: &Page, dx: f64, dy: f64) -> Point {
    Point::new(page.origin.x + dx, page.origin.y + dy)
}

/// Pointer gesture as the host sends it: hover, press, hover to the target, release.
fn drag(s: &mut Session, from: Point, to: Point) {
    s.pointer_hover(from, false, false);
    s.pointer_down(from, false);
    s.pointer_hover(to, false, false);
    s.pointer_up(to, false, false);
}

fn click(s: &mut Session, at: Point) {
    drag(s, at, at);
}

/// Left edge of the rectangle that `scene` puts at (20, 20) to (60, 40) on every page: an
/// unfilled rectangle is hit on its outline, not in its interior.
const EDGE: (f64, f64) = (20.0, 30.0);

/// Criterion 23, press and drag on an object of another page, same kind and other kind.
#[test]
fn ac23_press_and_drag_an_object_of_another_drawing_page_keeps_the_view() {
    let mut sc = scene(51);
    let before = sample(&sc.session);
    let object = at(&sc.drawing, EDGE.0, EDGE.1);
    sc.session.pointer_hover(object, false, false);
    sc.session.pointer_down(object, false);
    assert_eq!(
        sc.session.selected_object_count(),
        1,
        "the press hits the object"
    );
    sc.session
        .pointer_hover(Point::new(object.x + 30.0, object.y + 10.0), false, false);
    sc.session
        .pointer_up(Point::new(object.x + 30.0, object.y + 10.0), false, false);
    assert_eq!(
        sample(&sc.session),
        before,
        "view moved on a drag of a drawing-page object"
    );
    assert_eq!(
        sc.session.active_page().id,
        sc.first.id,
        "a press on an object of another page selects it and keeps the active page (0106 criterion 2)"
    );
    let _ = sc.session.undo();
    assert_eq!(sample(&sc.session), before, "view moved on undo");
}

#[test]
fn ac23_press_and_drag_an_object_of_a_laser_page_keeps_the_view() {
    let mut sc = scene(52);
    let before = sample(&sc.session);
    let object = at(&sc.laser, EDGE.0, EDGE.1);
    drag(
        &mut sc.session,
        object,
        Point::new(object.x + 30.0, object.y + 10.0),
    );
    assert_eq!(
        sample(&sc.session),
        before,
        "view moved on a press on a laser-page object"
    );
    assert_eq!(
        sc.session.active_page().id,
        sc.first.id,
        "a press on an object of another page selects it and keeps the active page (0106 criterion 2)"
    );
}

#[test]
fn ac23_drag_an_object_from_page_a_onto_drawing_page_b_keeps_the_view() {
    let mut sc = scene(53);
    let before = sample(&sc.session);
    let from = at(&sc.first, EDGE.0, EDGE.1);
    let onto = at(&sc.drawing, 150.0, 150.0);
    drag(&mut sc.session, from, onto);
    assert_eq!(
        sample(&sc.session),
        before,
        "view moved on a drop onto a drawing page"
    );
}

#[test]
fn ac23_drag_an_object_from_page_a_onto_laser_page_keeps_the_view() {
    let mut sc = scene(54);
    let before = sample(&sc.session);
    let from = at(&sc.first, EDGE.0, EDGE.1);
    let onto = at(&sc.laser, 150.0, 150.0);
    drag(&mut sc.session, from, onto);
    assert_eq!(
        sample(&sc.session),
        before,
        "view moved on a drop onto a laser page"
    );
}

/// A press on the empty area of another page's frame activates it (criterion 8) and keeps the view,
/// for each of the other kinds.
#[test]
fn ac23_press_on_empty_area_of_other_pages_keeps_the_view() {
    for (peer, pick) in [(55, 0), (56, 1), (57, 2)] {
        let mut sc = scene(peer);
        let target = match pick {
            0 => sc.drawing.clone(),
            1 => sc.laser.clone(),
            _ => sc.sketch.clone(),
        };
        let before = sample(&sc.session);
        click(&mut sc.session, at(&target, 150.0, 150.0));
        assert_eq!(
            sample(&sc.session),
            before,
            "view moved on an empty-area press (kind {pick})"
        );
        assert_eq!(
            sc.session.active_page().id,
            target.id,
            "press in the frame activates the page"
        );
    }
}

/// A rubber band that starts on the empty area of page A and reaches page B over its object.
#[test]
fn ac23_rubber_band_reaching_another_drawing_page_keeps_the_view() {
    let mut sc = scene(58);
    let before = sample(&sc.session);
    let start = at(&sc.first, 150.0, 150.0);
    let end = at(&sc.drawing, 80.0, 60.0);
    drag(&mut sc.session, start, end);
    assert_eq!(
        sample(&sc.session),
        before,
        "view moved on a rubber band reaching page B"
    );
}

#[test]
fn ac23_rubber_band_reaching_a_laser_page_keeps_the_view() {
    let mut sc = scene(59);
    let before = sample(&sc.session);
    let start = at(&sc.first, 150.0, 150.0);
    let end = at(&sc.laser, 80.0, 60.0);
    drag(&mut sc.session, start, end);
    assert_eq!(
        sample(&sc.session),
        before,
        "view moved on a rubber band reaching a laser page"
    );
}

/// Criterion 24: an explicit page pick activates the page (the view may move; not asserted here).
#[test]
fn ac24_an_explicit_page_pick_activates_the_page() {
    let mut sc = scene(60);
    assert!(sc.session.activate_page(&sc.drawing.id));
    assert_eq!(sc.session.active_page().id, sc.drawing.id);
}
