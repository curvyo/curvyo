//! Tester acceptance cases of `specs/x0k2-continue-job` criterion 23 at the editor session (slice 5:
//! the entry ring is its own field, it has a screen place for the 16 px hit test, and a point the
//! page cannot place gives no place), written from `specification.md`, `ux-notes.md` section 6 and
//! `adrs.md` X18 before the implementation was read. The wasm wrapper forwards these to `Session`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    dead_code,
    missing_docs
)]

use curvyo_editor_wasm::Session;

#[test]
fn c23_a_page_that_cannot_place_the_entry_ring_shows_none() {
    // A fresh session has no machine page with a job: the ring is not placed (adrs X18, ux-notes 6).
    let mut s = Session::new(1);
    assert!(
        !s.set_entry_ring(12.0, 34.0, false),
        "not placed on a page without a job"
    );
    assert!(
        s.entry_ring_screen().is_none(),
        "no screen place for an unplaced ring"
    );
    assert!(!s.clear_entry_ring(), "nothing was shown to clear");
}

#[test]
fn c23_a_hot_or_plain_request_on_an_unplaceable_page_is_refused_the_same_way() {
    let mut s = Session::new(1);
    assert!(
        !s.set_entry_ring(12.0, 34.0, true),
        "hot is refused the same way"
    );
    assert!(
        !s.set_entry_ring(12.0, 34.0, false),
        "plain is refused the same way"
    );
    assert!(s.entry_ring_screen().is_none());
}

#[test]
fn c23_a_point_the_page_cannot_place_gives_no_place_without_a_held_job() {
    let s = Session::new(1);
    let placed = s.place_job_points(&[[1.0, 2.0], [30.0, 40.0]]);
    assert_eq!(placed.len(), 2, "one answer per point");
    assert!(
        placed.iter().all(Option::is_none),
        "no point is placed with no job: {placed:?}"
    );
}

#[test]
fn c23_no_work_points_gives_no_places_and_no_panic() {
    let s = Session::new(1);
    assert_eq!(s.place_job_points(&[]), Vec::<Option<[f64; 2]>>::new());
}
