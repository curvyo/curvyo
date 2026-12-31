//! "Use as reference point" on a pin or grid row at session level (`specs/0140-laser-positioning`
//! criterion 14, `ux-notes.md` LP25, LP26).
#![allow(clippy::float_cmp)]

use curvyo_document_core::{NodeId, Point};

use super::super::Session;
use super::tests::{laser, last_label, place, view};

/// The button offered to the fixture `id`.
fn offer(s: &Session, id: NodeId) -> Option<super::reference_point::UseAsPointView> {
    s.fixture_point_offers().remove(&id.full_id())
}

/// A job pin dropped at the page-local `(x, y)`.
fn job_pin(s: &mut Session, x: f64, y: f64) -> NodeId {
    let o = s.active_page().origin;
    assert!(s.arm_job_fixture("pin"));
    s.pointer_down(Point::new(o.x + x, o.y + y), false);
    s.pointer_up(Point::new(o.x + x, o.y + y), false, false);
    s.end_fixture_placement();
    let pin = s.selected_fixture().unwrap();
    let _ = place(s, pin, x, y); // false when the click already put it there
    pin
}

/// The page's points as `(name, x, y)` in mm, read from the output group's view.
fn page_points(s: &Session) -> Vec<(String, f64, f64)> {
    let v: serde_json::Value = serde_json::from_str(&s.output_group_json()).unwrap();
    v["pagePoints"]["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["name"].as_str().unwrap().to_owned(),
                p["x"].as_f64().unwrap(),
                p["y"].as_f64().unwrap(),
            )
        })
        .collect()
}

/// The page's height in mm: the default origin corner is the bottom left, so work Y is height - y.
fn height(s: &Session) -> f64 {
    s.active_page().size.height.as_mm()
}

#[test]
fn c14_a_job_pin_adds_a_copy_of_its_first_centre_to_the_page_list_in_one_step() {
    let mut s = laser();
    let pin = job_pin(&mut s, 50.0, 60.0);
    let row = view(&s).job_fixtures[0].clone();
    let offer = offer(&s, pin).expect("a pin offers the button");
    assert_eq!((offer.list, offer.full), ("page", false));
    let steps = s.undo_len();
    let said = s.use_fixture_as_reference_point(pin, 1);
    assert_eq!(said, format!("{} added to the page points", row.name));
    assert_eq!(s.undo_len(), steps + 1, "one undo step");
    assert_eq!(last_label(&s), "use_fixture_point");
    let points = page_points(&s);
    assert_eq!(points.len(), 1);
    assert_eq!(points[0].0, row.name);
    assert!((points[0].1 - 50.0).abs() < 1e-6, "{points:?}");
    assert!(
        (points[0].2 - (height(&s) - 60.0)).abs() < 1e-6,
        "{points:?}"
    );
    // A copy, not a link: moving the pin leaves the point where it was.
    assert!(place(&mut s, pin, 10.0, 10.0));
    assert!((page_points(&s)[0].1 - 50.0).abs() < 1e-6);
    let _ = s.undo();
    let _ = s.undo();
    assert!(page_points(&s).is_empty(), "undo takes the point back");
}

#[test]
fn c14_a_set_pin_and_grid_add_to_the_profile_list_through_the_work_offset_without_a_step() {
    let mut s = laser();
    let set = s.add_fixture_set().unwrap();
    let pin = s.add_set_fixture(set, "pin").unwrap();
    let grid = s.add_set_fixture(set, "grid").unwrap();
    assert!(place(&mut s, pin, 100.0, 40.0));
    let profile = s.active_profile_id().unwrap();
    assert!(s.set_work_offset(-5.0, 12.0));
    assert_eq!(offer(&s, pin).unwrap().list, "profile");
    assert_eq!(offer(&s, grid).unwrap().list, "profile");
    let steps = s.undo_len();
    assert!(
        s.use_fixture_as_reference_point(pin, 5)
            .ends_with("added to the profile points")
    );
    assert_eq!(s.undo_len(), steps, "a profile write is no history step");
    assert!(page_points(&s).is_empty(), "the page list is untouched");
    let list = s.own_points(&profile).unwrap();
    let p = &list.all()[0];
    assert!((p.x.0 - (100.0 - 5.0)).abs() < 1e-6, "work x + offset");
    assert!(
        (p.y.0 - ((height(&s) - 40.0) + 12.0)).abs() < 1e-6,
        "work y + offset"
    );
    // The grid's origin: the page grid's corner (top left), offset 0 0, no padding, so the page's
    // top left, which is work y = height on a machine that homes at the bottom left.
    assert!(
        s.use_fixture_as_reference_point(grid, 6)
            .ends_with("profile points")
    );
    let list = s.own_points(&profile).unwrap();
    assert_eq!(list.all().len(), 2);
    assert!(
        (list.all()[1].x.0 - -5.0).abs() < 1e-6,
        "{:?}",
        list.all()[1]
    );
    assert!(
        (list.all()[1].y.0 - (height(&s) + 12.0)).abs() < 1e-6,
        "{:?}",
        list.all()[1]
    );
    // Unknown offset: taken as 0.
    let mut t = laser();
    let set = t.add_fixture_set().unwrap();
    let pin = t.add_set_fixture(set, "pin").unwrap();
    assert!(place(&mut t, pin, 100.0, 40.0));
    t.use_fixture_as_reference_point(pin, 5);
    let id = t.active_profile_id().unwrap();
    assert!((t.own_points(&id).unwrap().all()[0].x.0 - 100.0).abs() < 1e-6);
}

#[test]
fn c14_the_button_is_offered_for_pins_and_grids_only_and_not_in_a_read_only_set() {
    let mut s = laser();
    let set = s.add_fixture_set().unwrap();
    let holder = s.add_set_fixture(set, "holder").unwrap();
    let screw = s.add_set_fixture(set, "screw").unwrap();
    let pin = s.add_set_fixture(set, "pin").unwrap();
    let offered = [holder, screw, pin].map(|id| offer(&s, id).is_some());
    assert_eq!(offered, [false, false, true]);
    assert_eq!(s.use_fixture_as_reference_point(holder, 1), "");
    assert_eq!(s.use_fixture_as_reference_point(screw, 1), "");
    assert!(
        s.own_points(&s.active_profile_id().unwrap())
            .unwrap()
            .is_empty()
    );
}

#[test]
fn c14_a_full_list_greys_the_button_and_refuses_with_its_cause() {
    let mut s = laser();
    let pin = job_pin(&mut s, 50.0, 60.0);
    for _ in 0..100 {
        s.use_fixture_as_reference_point(pin, 1);
    }
    assert_eq!(page_points(&s).len(), 100);
    assert!(offer(&s, pin).unwrap().full);
    let steps = s.undo_len();
    assert_eq!(
        s.use_fixture_as_reference_point(pin, 1),
        "100 points at most."
    );
    assert_eq!(s.undo_len(), steps);
}

#[test]
fn c14_a_locked_pin_still_offers_the_button_and_the_start_pick_can_use_the_copy() {
    let mut s = laser();
    let pin = job_pin(&mut s, 50.0, 60.0);
    assert!(s.set_fixture_locked(pin, true));
    assert!(offer(&s, pin).is_some());
    assert!(
        s.use_fixture_as_reference_point(pin, 1)
            .ends_with("added to the page points")
    );
    assert!(s.set_start_point(0));
}
