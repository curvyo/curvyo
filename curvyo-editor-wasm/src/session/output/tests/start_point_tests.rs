//! Start's stored point and anchor of `specs/0140-laser-positioning` slice 2 in the session
//! (criteria 11, 12; `adrs.md` P3, P4; UX notes LP18 to LP24): the offer, the point pick, the
//! missing point, the link that follows Rename and Set here, the anchor, the work offset and the
//! eye that survives an undone delete.

use super::{laser_with_square, undo_label, view};
use crate::session::Session;

fn start(s: &Session) -> serde_json::Value {
    view(s)["start"].clone()
}

fn values(s: &Session) -> Vec<String> {
    start(s)["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["value"].as_str().unwrap().to_owned())
        .collect()
}

/// Where the canvas puts the cross of the point the job is placed on, as JSON.
fn job_bytes(s: &mut Session) -> String {
    s.user_origin_marks_json()
}

fn check_texts(s: &Session) -> Vec<String> {
    view(s)["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["text"].as_str().unwrap_or_default().to_owned())
        .collect()
}

#[test]
fn lp18_stored_point_is_offered_only_while_a_point_exists_and_picks_the_first() {
    let (mut s, _) = laser_with_square();
    assert!(!values(&s).contains(&"stored_point".to_owned()));
    assert!(!s.set_start("stored_point"), "no point to take");
    assert_eq!(s.add_page_point("Jig", 50.0, 40.0), "");
    assert_eq!(
        values(&s),
        [
            "machine_origin",
            "head_position",
            "home_then_origin",
            "stored_point"
        ]
    );
    assert!(s.set_start("stored_point"));
    assert_eq!(undo_label(&mut s), "Start: Stored point");
    let point = start(&s)["point"].clone();
    assert_eq!(point["options"][0]["name"], "Jig");
    assert_eq!(point["options"][0]["note"], "Page");
    assert_eq!(point["selected"], 0);
    assert_eq!(point["missing"], false);
    assert_eq!(start(&s)["value"], "stored_point");
}

#[test]
fn lp20_the_point_pick_is_one_step_and_the_job_follows_it() {
    let (mut s, _) = laser_with_square();
    assert_eq!(s.add_page_point("A", 50.0, 40.0), "");
    assert_eq!(s.add_page_point("B", 100.0, 80.0), "");
    assert!(s.set_start("stored_point"));
    let first = job_bytes(&mut s);
    assert!(s.set_start_point(1));
    assert_eq!(undo_label(&mut s), "Start point");
    assert_eq!(start(&s)["point"]["selected"], 1);
    assert_ne!(job_bytes(&mut s), first, "the job moved to the other point");
    assert!(!s.set_start_point(1), "already there");
    assert!(!s.set_start_point(9), "no such option");
}

#[test]
fn lp20_a_deleted_point_reads_missing_and_blocks_and_undo_brings_it_back() {
    let (mut s, _) = laser_with_square();
    assert_eq!(s.add_page_point("Jig", 50.0, 40.0), "");
    assert!(s.set_start("stored_point"));
    assert!(s.delete_page_point(0));
    assert_eq!(start(&s)["point"]["missing"], true);
    assert!(start(&s)["point"]["selected"].is_null());
    assert!(
        check_texts(&s).contains(&"Start point is missing. Pick one above.".to_owned()),
        "{:?}",
        check_texts(&s)
    );
    assert_eq!(view(&s)["export"]["enabled"], false);
    assert!(s.undo().changed);
    assert_eq!(start(&s)["point"]["missing"], false);
}

#[test]
fn p4_rename_and_set_here_keep_the_link_in_the_same_step() {
    let (mut s, _) = laser_with_square();
    assert_eq!(s.add_page_point("Jig", 50.0, 40.0), "");
    assert!(s.set_start("stored_point"));
    let steps = s.undo_len();
    assert_eq!(s.rename_page_point(0, "Zero"), "");
    assert_eq!(s.undo_len(), steps + 1, "one step");
    assert_eq!(start(&s)["point"]["missing"], false);
    assert!(s.set_page_point_here(0, 60.0, 45.0));
    assert_eq!(s.undo_len(), steps + 2);
    assert_eq!(start(&s)["point"]["missing"], false);
    assert_eq!(start(&s)["point"]["options"][0]["name"], "Zero");
    assert!(s.undo().changed);
    assert_eq!(
        start(&s)["point"]["missing"],
        false,
        "undo takes both back together"
    );
    assert!(s.undo().changed);
    assert_eq!(start(&s)["point"]["options"][0]["name"], "Jig");
    assert_eq!(start(&s)["point"]["missing"], false);
}

#[test]
fn lp21_the_anchor_shows_for_three_values_one_step_each_and_none_by_default() {
    let (mut s, _) = laser_with_square();
    assert!(start(&s)["anchor"].is_null(), "Machine origin takes none");
    assert!(s.set_start("head_position"));
    assert!(start(&s)["anchor"]["pressed"].is_null());
    assert!(s.set_anchor("bottom_left"));
    assert_eq!(undo_label(&mut s), "Anchor: Bottom left");
    assert_eq!(start(&s)["anchor"]["pressed"], "bottom_left");
    assert!(!s.set_anchor("bottom_left"));
    assert!(s.set_anchor("centre"), "pressing another one moves it");
    assert!(s.set_anchor(""));
    assert_eq!(undo_label(&mut s), "Anchor: none");
    assert!(!s.set_anchor("middle"), "no such point");
    assert!(s.set_start("home_then_origin"));
    assert!(start(&s)["anchor"].is_null());
}

#[test]
fn lp23_no_anchor_and_no_point_keep_todays_register_bytes() {
    let (mut s, _) = laser_with_square();
    assert!(s.set_user_origin(120.0, 85.5));
    assert!(s.set_start("head_position"));
    let register = &s.active_manufacturing().unwrap().process_values["x.curvyo.laser.start"];
    assert_eq!(register, "head_position");
}

#[test]
fn lp23_set_origin_here_and_the_typed_pair_keep_the_anchor() {
    let (mut s, _) = laser_with_square();
    assert!(s.set_user_origin(10.0, 20.0));
    assert!(s.set_start("head_position"));
    assert!(s.set_anchor("bottom_left"));
    assert!(s.set_user_origin(120.0, 85.5));
    assert_eq!(undo_label(&mut s), "Set origin here");
    assert_eq!(start(&s)["value"], "user_origin");
    assert_eq!(start(&s)["anchor"]["pressed"], "bottom_left");
    assert!(s.type_user_origin(130.0, 90.0));
    assert_eq!(undo_label(&mut s), "User origin");
    assert_eq!(start(&s)["anchor"]["pressed"], "bottom_left");
    assert_eq!(start(&s)["user_origin"]["x"], 130.0);
    assert!(s.undo().changed);
    assert_eq!(
        start(&s)["anchor"]["pressed"],
        "bottom_left",
        "undo keeps it too"
    );
}

#[test]
fn lp16_the_eye_follows_a_point_through_an_undone_delete() {
    let (mut s, _) = laser_with_square();
    for (name, x) in [("A", 10.0), ("B", 20.0)] {
        assert_eq!(s.add_page_point(name, x, 5.0), "");
    }
    assert!(s.set_page_point_shown(1, true));
    assert!(s.delete_page_point(0));
    assert!(s.undo().changed);
    let shown: Vec<_> = view(&s)["pagePoints"]["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["shown"].as_bool().unwrap())
        .collect();
    assert_eq!(shown, [false, true], "B keeps its eye, A has none");
}

#[test]
fn p3_a_work_offset_change_is_reported_once_and_a_non_number_is_refused() {
    let (mut s, _) = laser_with_square();
    let moved = s.set_work_offset(10.0, 5.0);
    assert!(moved || s.active_profile_id().is_none());
    assert!(!s.set_work_offset(f64::NAN, 0.0));
    assert!(!s.set_work_offset(10.0, 5.0), "unchanged");
}
