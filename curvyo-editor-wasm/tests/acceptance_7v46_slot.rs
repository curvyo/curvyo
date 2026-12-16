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
