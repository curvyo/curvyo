//! Canvas work never moves the view when it activates another page (test session 2026-12-07).
#![allow(clippy::unwrap_used)]

use curvyo_document_core::{FIRST_PAGE_ID, Point};

use crate::session::align_test_support::draw_rect;
use crate::session::{Session, Tool};

/// A laser page holding a linked clone, the drawing page active, the laser page's centre off
/// screen while the clone is on screen.
fn laser_setup(peer: u64) -> (Session, String, Point) {
    let mut s = Session::new(peer);
    s.resize_viewport(800.0, 600.0);
    let a = draw_rect(&mut s, (10.0, 10.0), (30.0, 30.0));
    let laser = s.add_page_of_kind("curvyo.laser", None).unwrap();
    s.activate_page(FIRST_PAGE_ID);
    s.set_tool(Tool::Select);
    s.selection.set(&[a]);
    let page = s
        .document
        .pages()
        .into_iter()
        .find(|p| p.id == laser)
        .unwrap();
    let at = Point::new(page.origin.x + 20.0, page.origin.y + 20.0);
    s.pointer_down(Point::new(20.0, 20.0), false);
    s.modifiers_changed(false, true, false);
    s.pointer_hover(at, false, true);
    s.pointer_up(at, false, true);
    s.activate_page(FIRST_PAGE_ID);
    let (x, y) = s.view().document_to_screen(page.origin);
    s.begin_pan(x, y);
    s.pan_to(700.0, 100.0);
    s.end_pan();
    s.selection.set(&[]);
    (s, laser, at)
}

#[test]
fn pressing_an_object_on_a_laser_page_keeps_the_view() {
    let (mut s, laser, at) = laser_setup(100_042);
    let (sx, sy) = s.view().document_to_screen(at);
    assert!((0.0..800.0).contains(&sx) && (0.0..600.0).contains(&sy));
    let view = s.view();
    s.pointer_down(at, false);
    s.pointer_up(at, false, false);
    assert_eq!(s.active_page().id, laser, "the press activates the page");
    assert_eq!(s.view(), view, "the view stays");
}
