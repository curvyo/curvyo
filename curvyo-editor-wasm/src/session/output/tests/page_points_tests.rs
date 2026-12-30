//! The page's reference points of `specs/0140-laser-positioning` slice 1 in the session (criteria
//! 9, 10, 13, 15, 16; `adrs.md` P3, P4; UX notes LP11 to LP17): the commands and their steps, the
//! block of the Output group, the eye and the crosses, save and reopen.

use super::{laser_with_square, undo_label, view};

fn points(s: &crate::session::Session) -> Vec<serde_json::Value> {
    view(s)["pagePoints"]["points"].as_array().unwrap().clone()
}

#[test]
fn c9_add_store_rename_set_and_delete_are_one_step_each() {
    let (mut s, _) = laser_with_square();
    assert_eq!(points(&s), Vec::<serde_json::Value>::new());
    assert_eq!(s.add_page_point("Corner jig", 12.5, 30.0), "");
    assert_eq!(undo_label(&mut s), "Add point");
    assert!(s.store_page_point(100.0, 50.0));
    assert_eq!(undo_label(&mut s), "Store position");
    let list = points(&s);
    assert_eq!(list[0]["name"], "Corner jig");
    assert_eq!(list[0]["x"], 12.5);
    assert_eq!(list[1]["name"], "Point 2", "n is the count plus one");
    assert_eq!(s.rename_page_point(1, "Zero"), "");
    assert_eq!(undo_label(&mut s), "Rename point");
    assert!(s.set_page_point_here(1, 101.0, 51.0));
    assert_eq!(undo_label(&mut s), "Set point here");
    assert_eq!(points(&s)[1]["x"], 101.0);
    assert!(s.delete_page_point(0));
    assert_eq!(undo_label(&mut s), "Delete point");
    assert_eq!(points(&s).len(), 1);
    assert_eq!(points(&s)[0]["name"], "Zero");
}

#[test]
fn c9_a_bad_name_or_position_is_refused_with_its_cause_and_writes_no_step() {
    let (mut s, _) = laser_with_square();
    assert_eq!(
        s.add_page_point("  ", 1.0, 1.0),
        "A name has 1 to 64 characters."
    );
    assert_ne!(s.add_page_point("far", 10_000.1, 0.0), "");
    assert_ne!(s.add_page_point("nan", f64::NAN, 0.0), "");
    assert!(!s.store_page_point(f64::NAN, 0.0));
    assert!(!s.rename_page_point(0, "x").is_empty(), "no such point");
    assert!(!s.delete_page_point(0));
    assert_eq!(points(&s), Vec::<serde_json::Value>::new());
    assert_eq!(s.add_page_point("A", 1.0, 1.0), "");
    assert_eq!(s.rename_page_point(0, ""), "A name has 1 to 64 characters.");
    assert_eq!(s.rename_page_point(0, "A"), "");
    assert_eq!(
        undo_label(&mut s),
        "Add point",
        "the same name writes no step"
    );
}

#[test]
fn c9_the_list_holds_a_hundred_points() {
    let (mut s, _) = laser_with_square();
    for n in 0..100 {
        assert_eq!(s.add_page_point(&format!("P{n}"), f64::from(n), 0.0), "");
    }
    assert_eq!(view(&s)["pagePoints"]["full"], true);
    assert_eq!(
        s.add_page_point("one more", 0.0, 0.0),
        "100 points at most."
    );
    assert!(!s.store_page_point(1.0, 1.0));
}

#[test]
fn lp16_the_user_origin_is_the_first_fixed_row_once_stored() {
    let (mut s, _) = laser_with_square();
    assert!(view(&s)["pagePoints"].get("userOrigin").is_none());
    assert!(s.set_user_origin(120.0, 85.5));
    assert_eq!(view(&s)["pagePoints"]["userOrigin"][0], 120.0);
    assert_eq!(view(&s)["pagePoints"]["userOrigin"][1], 85.5);
    assert!(points(&s).is_empty(), "it is no entry of the list");
}

#[test]
fn c13_the_eye_shows_a_cross_with_the_name_and_a_delete_moves_the_eyes_up() {
    let (mut s, _) = laser_with_square();
    for (name, x) in [("A", 10.0), ("B", 20.0), ("C", 30.0)] {
        assert_eq!(s.add_page_point(name, x, 5.0), "");
    }
    assert!(s.page_point_marks().is_empty(), "hidden by default");
    assert!(s.set_page_point_shown(1, true));
    assert!(s.set_page_point_shown(2, true));
    assert!(!s.set_page_point_shown(2, true), "already on");
    assert_eq!(view(&s)["pagePoints"]["points"][1]["shown"], true);
    let marks = s.page_point_marks();
    assert_eq!(
        marks.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(),
        ["B", "C"]
    );
    assert!(marks[1].at.0 > marks[0].at.0, "C is right of B");
    assert!(s.delete_page_point(0));
    let after: Vec<_> = s
        .page_point_marks()
        .iter()
        .map(|m| m.name.clone())
        .collect();
    assert_eq!(after, ["B", "C"], "the eyes follow their points");
    assert!(s.delete_page_point(0));
    assert_eq!(
        s.page_point_marks()
            .iter()
            .map(|m| m.name.clone())
            .collect::<Vec<_>>(),
        ["C"],
        "the deleted point's eye is gone"
    );
    assert!(!s.set_page_point_shown(7, true), "no such point");
    assert!(!s.set_profile_point_shown("no-such-profile", 0, true));
}

#[test]
fn c13_a_long_name_is_cut_after_24_characters() {
    let (mut s, _) = laser_with_square();
    assert_eq!(s.add_page_point(&"n".repeat(40), 10.0, 10.0), "");
    assert!(s.set_page_point_shown(0, true));
    assert_eq!(
        s.page_point_marks()[0].name,
        format!("{}\u{2026}", "n".repeat(24))
    );
}

#[test]
fn c15_the_points_survive_save_and_reopen_and_an_emptied_list_lists_no_feature() {
    let (mut s, _) = laser_with_square();
    assert_eq!(s.add_page_point("Corner jig", 12.5, 30.0), "");
    let bytes = curvyo_document_core::pack(&s.document, "0.1.0").unwrap();
    let reopened = curvyo_document_core::unpack(9, &bytes).unwrap();
    let register = &reopened.manufacturings()[0].process_values
        [curvyo_document_core::LASER_REFERENCE_POINTS_KEY];
    assert_eq!(register[0]["name"], "Corner jig");
    assert_eq!(register[0]["at_um"], serde_json::json!([12_500, 30_000]));
    assert!(s.delete_page_point(0));
    let empty = curvyo_document_core::pack(&s.document, "0.1.0").unwrap();
    assert!(
        !String::from_utf8_lossy(&empty).contains("laser.stored_points"),
        "the emptied page lists no feature"
    );
}
