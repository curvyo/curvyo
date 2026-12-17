//! `specs/7v46-add-page-plus` criteria 1 to 3: the slot getter of the plus names the place
//! where Add page puts the next page, in mm and on screen, and costs next to nothing.
#![allow(clippy::unwrap_used, clippy::float_cmp, missing_docs)]

use curvyo_editor_wasm::Session;
use serde_json::Value;

fn slot(s: &Session) -> Value {
    serde_json::from_str(&s.add_page_slot_json()).unwrap()
}

fn page(s: &Session, id: &str) -> Value {
    let rows: Vec<Value> = serde_json::from_str(&s.pages_json()).unwrap();
    rows.into_iter().find(|r| r["id"] == id).unwrap()
}

#[test]
fn criteria_2_and_3_the_slot_is_where_add_page_puts_the_next_page() {
    let mut s = Session::new(7_046);
    // 1, 2, 8 pages and past a wrapped row: every step names the place of the page it then adds.
    for count in 1..=14 {
        let before = slot(&s);
        let id = s.add_page();
        let added = page(&s, &id);
        assert_eq!(before["x"], added["x"], "{count} pages");
        assert_eq!(before["y"], added["y"], "{count} pages");
    }
}

#[test]
fn criterion_3_the_slot_follows_a_delete() {
    let mut s = Session::new(7_047);
    let first = slot(&s);
    let id = s.add_page();
    assert_ne!(slot(&s), first, "the plus moved to the next slot");
    assert!(s.delete_page(&id));
    let back = slot(&s);
    assert_eq!(
        (&back["x"], &back["y"]),
        (&first["x"], &first["y"]),
        "and back after the delete"
    );
}

/// Criteria 5 and 36: a press on the plus while the list is hidden shows the slot whole, as a
/// view change only (no history step, no page added), so the list can show.
#[test]
fn criteria_5_and_36_show_add_page_slot_is_a_view_change_only() {
    let mut s = Session::new(7_048);
    s.resize_viewport(1000.0, 800.0);
    s.add_page();
    // Zoomed far out: the slot is small on screen.
    for _ in 0..6 {
        s.zoom_step(false, 500.0, 400.0);
    }
    let small = slot(&s);
    let (pages, undo) = (s.pages_json().matches("\"id\"").count(), s.undo_len());
    assert!(small["screenWidth"].as_f64().unwrap() < 176.0);
    s.show_add_page_slot(192.0, 306.0, 24.0, 64.0);
    let big = slot(&s);
    assert!(big["screenWidth"].as_f64().unwrap() >= 192.0, "{big}");
    assert!(big["screenHeight"].as_f64().unwrap() >= 306.0, "{big}");
    // The slot lies inside the view with its 24 px margin and below the toolbar.
    let (x, y) = (
        big["screenX"].as_f64().unwrap(),
        big["screenY"].as_f64().unwrap(),
    );
    // The top toolbar's room (`free_top` 64 px) is kept free too.
    assert!(x >= 23.9 && y >= 63.9, "{big}");
    assert!(x + big["screenWidth"].as_f64().unwrap() <= 1000.0 - 23.9);
    assert!(y + big["screenHeight"].as_f64().unwrap() <= 800.0 - 23.9);
    assert_eq!(s.undo_len(), undo, "no history step");
    assert_eq!(
        s.pages_json().matches("\"id\"").count(),
        pages,
        "no page added"
    );
    assert_eq!(
        slot(&s)["x"],
        small["x"],
        "the slot's place in the document is unchanged"
    );
}

/// A slot that is large enough and partly outside the view is shown by moving the view only: the
/// zoom stays (never zooms in while the room is there).
#[test]
fn criterion_5_a_large_slot_past_the_edge_pans_without_zoom() {
    let mut s = Session::new(7_049);
    s.resize_viewport(1000.0, 800.0);
    s.add_page();
    let before = slot(&s);
    let scale = before["screenWidth"].as_f64().unwrap() / before["width"].as_f64().unwrap();
    s.show_add_page_slot(10.0, 10.0, 24.0, 64.0);
    let after = slot(&s);
    let after_scale = after["screenWidth"].as_f64().unwrap() / after["width"].as_f64().unwrap();
    assert!(
        after_scale <= scale + 1e-9,
        "it never zooms in when the room is there"
    );
}
