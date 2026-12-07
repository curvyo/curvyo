//! An object that lands on another page never changes the active page or the view
//! (`specs/rdah-page-drop-keeps-active` criteria 1 to 13): one table walks every landing path.
#![allow(clippy::unwrap_used, clippy::float_cmp)]

use curvyo_document_core::{FIRST_PAGE_ID, NodeId, Point, RectBounds, ViewTransform};
use curvyo_laser_core::FitMode;
use curvyo_ui_core::{AlignCommand, MoveEntryMode};

use super::align_test_support::draw_rect;
use super::fixtures::tests_into_slot::{laser_with_slots, page_source, source};
use super::sketch_use::tests::{centre_of, page, setup};
use super::{KeyInput, Session, Tool};

/// What a landing has to leave as it was: the active page and the view matrix.
struct Before {
    active: String,
    view: ViewTransform,
}

impl Before {
    fn of(s: &Session) -> Self {
        Self {
            active: s.active_page().id,
            view: s.view(),
        }
    }

    /// Criteria 1 to 11 in one line: the same active page, the same view, tolerance 0.
    fn holds(&self, s: &Session, what: &str) {
        assert_eq!(s.active_page().id, self.active, "{what}: active page");
        assert_eq!(s.view(), self.view, "{what}: view");
    }
}

fn centre(s: &Session, id: &str) -> Point {
    let p = page(s, id);
    Point::new(
        p.origin.x + p.size.width.as_mm() / 2.0,
        p.origin.y + p.size.height.as_mm() / 2.0,
    )
}

/// Pans so that the page `id` lies at the right of the canvas with its centre off screen, as a
/// page the maker has not looked at (an activation with a pan would move the view).
fn look_away_from(s: &mut Session, id: &str) {
    s.resize_viewport(800.0, 600.0);
    let (x, y) = s.view().document_to_screen(page(s, id).origin);
    s.begin_pan(x, y);
    s.pan_to(700.0, 100.0);
    s.end_pan();
}

/// Two rectangles on the first page, selected, and a laser page; the first page is active.
fn with_laser(peer: u64) -> (Session, String) {
    let mut s = Session::new(peer);
    let a = draw_rect(&mut s, (10.0, 10.0), (30.0, 30.0));
    let b = draw_rect(&mut s, (40.0, 10.0), (60.0, 30.0));
    let laser = s.add_page_of_kind("curvyo.laser", None).unwrap();
    assert!(s.activate_page(FIRST_PAGE_ID));
    s.set_tool(Tool::Select);
    s.selection.set(&[a, b]);
    look_away_from(&mut s, &laser);
    (s, laser)
}

/// A drag of the selection from the first rectangle's right edge to the document point `to`,
/// with the modifiers `alt` and `ctrl` held, released there.
fn drag_selection(s: &mut Session, to: Point, alt: bool, ctrl: bool) {
    s.pointer_down(Point::new(30.0, 20.0), false);
    s.modifiers_changed(false, ctrl, alt);
    s.pointer_hover(to, false, ctrl);
    s.pointer_up(to, false, ctrl);
}

fn key(s: &mut Session, key: &str, shift: bool, ctrl: bool) {
    s.key_down(KeyInput {
        key,
        shift,
        ctrl,
        ..KeyInput::default()
    });
}

/// A rectangle written directly on the page `id` (a press inside a frame would activate it).
fn rect_on(s: &mut Session, id: &str, dx: f64, dy: f64) -> NodeId {
    let o = page(s, id).origin;
    s.document.create_rect(RectBounds::from_corners(
        Point::new(o.x + dx, o.y + dy),
        Point::new(o.x + dx + 20.0, o.y + dy + 20.0),
    ))
}

/// Criterion 1: an ordinary object dragged over another page of another kind and released.
fn ordinary_drag() {
    let mut s = Session::new(9_201);
    let sketch = s.add_page_of_kind("sketch", None).unwrap();
    assert!(s.activate_page(FIRST_PAGE_ID));
    draw_rect(&mut s, (10.0, 10.0), (30.0, 30.0));
    s.set_tool(Tool::Select);
    s.resize_viewport(1600.0, 900.0);
    let before = Before::of(&s);
    let to = centre(&s, &sketch);
    s.pointer_down(Point::new(20.0, 20.0), false);
    s.pointer_hover(to, false, false);
    s.pointer_up(to, false, false);
    before.holds(&s, "ordinary drag");
}

/// Criterion 2: a linked clone dropped in move, copy and clone mode.
fn clone_drops() {
    for (name, alt, ctrl) in [
        ("clone", false, false),
        ("move", true, false),
        ("copy", false, true),
    ] {
        let (mut s, laser) = with_laser(9_202);
        let before = Before::of(&s);
        let at = Point::new(
            page(&s, &laser).origin.x + 5.0,
            page(&s, &laser).origin.y + 5.0,
        );
        drag_selection(&mut s, at, alt, ctrl);
        before.holds(&s, name);
    }
}

/// Criterion 3: a sketch row dropped on a page.
fn sketch_row_drop() {
    let (mut s, sketch_page, _) = setup(9_203);
    assert!(s.activate_page(&sketch_page));
    s.resize_viewport(1600.0, 900.0);
    let before = Before::of(&s);
    assert!(s.row_drag_begin(&sketch_page));
    s.row_drag_move(Some(centre(&s, FIRST_PAGE_ID)));
    assert!(s.row_drag_drop());
    assert_eq!(s.selection.ids().len(), 1, "the clone is selected");
    before.holds(&s, "sketch row");
}

/// Criterion 3: a page row (Place page) dropped on a laser page.
fn page_row_drop() {
    let mut s = Session::new(9_204);
    draw_rect(&mut s, (10.0, 10.0), (30.0, 30.0));
    let laser = s.add_page_of_kind("curvyo.laser", None).unwrap();
    assert!(s.activate_page(FIRST_PAGE_ID));
    look_away_from(&mut s, &laser);
    let before = Before::of(&s);
    assert!(s.row_drag_begin(FIRST_PAGE_ID));
    s.row_drag_move(Some(centre(&s, &laser)));
    assert!(s.row_drag_drop());
    before.holds(&s, "page row");
}

/// Criterion 4: Place on laser and Place clone on.
fn place_on() {
    let (mut s, laser) = with_laser(9_205);
    let before = Before::of(&s);
    assert!(s.place_on(&laser));
    before.holds(&s, "place on");
    let (mut s, sketch_page, _) = setup(9_206);
    let laser = s.add_page_of_kind("curvyo.laser", None).unwrap();
    assert!(s.activate_page(&sketch_page));
    look_away_from(&mut s, &laser);
    let before = Before::of(&s);
    assert!(s.place_sketch_clone_on(&laser));
    before.holds(&s, "place clone on");
}

/// Criteria 6 to 9: nudges, paste, align and the numeric position that put objects on another
/// page keep the active page (as they always did).
fn nudge_paste_align_numeric() {
    let (mut s, laser) = with_laser(9_207);
    let before = Before::of(&s);
    let frame = page(&s, &laser).origin.x;
    for _ in 0..400 {
        key(&mut s, "ArrowRight", true, false);
    }
    let first = s.selection.ids()[0];
    assert!(
        centre_of(&s, first).x > frame,
        "crossed into the laser page"
    );
    before.holds(&s, "nudge");
    key(&mut s, "c", false, true);
    key(&mut s, "v", false, true);
    assert!(s.paste_held());
    before.holds(&s, "paste");

    let (mut s, laser) = with_laser(9_208);
    let on_laser = rect_on(&mut s, &laser, 20.0, 20.0);
    s.selection.set(&[on_laser]);
    let before = Before::of(&s);
    let _ = s.align_selection(AlignCommand::Left);
    before.holds(&s, "align");

    let (mut s, _) = with_laser(9_209);
    let before = Before::of(&s);
    let _ = s.commit_move_entry(
        "600",
        "0",
        MoveEntryMode {
            absolute: false,
            copy: false,
        },
    );
    before.holds(&s, "numeric position");
}

/// Criterion 10: undo and redo of a clone drop leave the active page and the view alone.
fn undo_and_redo() {
    let (mut s, laser) = with_laser(9_210);
    let at = Point::new(
        page(&s, &laser).origin.x + 5.0,
        page(&s, &laser).origin.y + 5.0,
    );
    drag_selection(&mut s, at, false, false);
    let before = Before::of(&s);
    s.undo();
    before.holds(&s, "undo");
    s.redo();
    before.holds(&s, "redo");
}

/// Criterion 5: a library drop into a slot of another laser page.
fn library_slot_drop() {
    let (mut s, _, slots) = laser_with_slots();
    let first = s.active_page().id;
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    assert_ne!(s.active_page().id, first);
    look_away_from(&mut s, &first);
    let before = Before::of(&s);
    let library = source();
    s.set_slot_landing_page(Some(&first));
    let done = s.landing_on_slot_page(|s| {
        s.put_into_slot(&page_source(&library), slots[0], FitMode::Fit, false)
    });
    assert!(done.unwrap().refused.is_none());
    // The copies landed on the page of the slot, not on the page that is active.
    let landed = {
        let id = s.selection.ids()[0];
        let id = if s.document.is_group(id) {
            s.document.leaves_of(id)[0]
        } else {
            id
        };
        let object = s.document.object(id).unwrap();
        let (min, max) = curvyo_ui_core::object_bounds(&object);
        Point::new(f64::midpoint(min.x, max.x), f64::midpoint(min.y, max.y))
    };
    let frame = page(&s, &first);
    assert!(
        landed.x > frame.origin.x && landed.x < frame.origin.x + frame.size.width.as_mm(),
        "the copies lie on the slot's page: {landed:?}"
    );
    before.holds(&s, "library drop");
}

#[test]
fn criterion_1_an_ordinary_drag_over_another_page_keeps_the_active_page() {
    ordinary_drag();
}

#[test]
fn criterion_2_a_linked_clone_drop_keeps_the_active_page_in_every_mode() {
    clone_drops();
}

#[test]
fn criterion_3_a_sketch_row_or_page_row_drop_keeps_the_active_page() {
    sketch_row_drop();
    page_row_drop();
}

#[test]
fn criterion_4_place_on_keeps_the_active_page_and_the_view() {
    place_on();
}

#[test]
fn criterion_5_a_library_drop_into_another_pages_slot_keeps_the_active_page() {
    library_slot_drop();
}

#[test]
fn criteria_6_to_9_nudge_paste_align_and_numeric_position_keep_the_active_page() {
    nudge_paste_align_numeric();
}

#[test]
fn criterion_10_undo_and_redo_of_a_drop_do_not_move_the_active_page() {
    undo_and_redo();
}

/// Criterion 13: every landing path in one table.
#[test]
fn criterion_13_every_landing_path_leaves_the_active_page_and_the_view() {
    let paths: [(&str, fn()); 8] = [
        ("ordinary drag", ordinary_drag),
        ("clone drops", clone_drops),
        ("sketch row", sketch_row_drop),
        ("page row", page_row_drop),
        ("place on", place_on),
        ("library slot drop", library_slot_drop),
        ("nudge, paste, align, numeric", nudge_paste_align_numeric),
        ("undo and redo", undo_and_redo),
    ];
    for (name, path) in paths {
        eprintln!("{name}");
        path();
    }
}
