//! `specs/cb8k` slice 3 in the session: each step field's range for its Value field's bar
//! (criterion 29) and the canvas look queued by the next drawn frame (criterion 30).

use super::tests::{drawn_pictures, place_on_page};
use crate::session::Session;

/// Criterion 29: every number field carries the range its Value field's bar spans, in the shown
/// unit, and the range text keeps saying the same numbers.
#[test]
fn c29_every_step_field_carries_its_range() {
    let mut s = Session::new(290_301);
    let image = place_on_page(&s);
    s.selection.set(&[image]);
    for kind in [
        "laser_grey",
        "levels",
        "local_contrast",
        "contours",
        "sharpen",
        "denoise",
        "channel_mix",
        "crop",
        "resize",
    ] {
        assert!(s.add_adjust_step(kind), "{kind}");
    }
    let view = s.adjustments_view().unwrap();
    let field = |kind: &str, key: &str| {
        let row = view.steps.iter().find(|r| r.kind == kind).unwrap();
        let field = row.fields.iter().find(|f| f.key == key).unwrap().clone();
        (field.min, field.max, field.range)
    };
    let range = |kind: &str, key: &str| {
        let (min, max, _) = field(kind, key);
        (min, max)
    };
    assert_eq!(range("laser_grey", "radius_um"), (0.05, 20.0));
    assert_eq!(range("laser_grey", "contrast_pct"), (0.0, 100.0));
    assert_eq!(range("levels", "black_pct"), (0.0, 98.0));
    assert_eq!(range("levels", "white_pct"), (2.0, 100.0));
    assert_eq!(range("levels", "gamma_centi"), (0.1, 4.0));
    assert_eq!(range("local_contrast", "radius_um"), (0.2, 20.0));
    assert_eq!(range("contours", "width_um"), (0.05, 2.0));
    assert_eq!(range("sharpen", "amount_pct"), (0.0, 500.0));
    assert_eq!(range("channel_mix", "red_pct"), (-200.0, 200.0));
    // Resize: up to the working image's width (40 px), as its range text says.
    let (min, max, text) = field("resize", "width_px");
    assert_eq!((min, max), (16.0, 40.0));
    assert_eq!(text, "Width is 16 to 40 px.");
    // Crop: the range as the crop stands, the same numbers as its text.
    assert!(
        s.edit_adjust_field(
            view.steps.iter().position(|r| r.kind == "crop").unwrap(),
            "width_pct",
            60.0
        )
        .unwrap()
    );
    let view = s.adjustments_view().unwrap();
    let crop = view.steps.iter().find(|r| r.kind == "crop").unwrap();
    let left = crop.fields.iter().find(|f| f.key == "left_pct").unwrap();
    assert_eq!((left.min, left.max), (0.0, 40.0));
    assert_eq!(left.range, "Left is 0 to 40 %.");
}

/// Criterion 30, the cause of the missing live picture: an edit queues its look only when a
/// frame draws, so a host that asks for pending ticks right after the edit, before the next
/// frame, sees none; after the draw it does, and the ticks make the look.
#[test]
fn c30_an_edit_queues_its_look_only_when_a_frame_draws() {
    let mut s = Session::new(290_302);
    let image = place_on_page(&s);
    s.selection.set(&[image]);
    assert!(s.add_adjust_step("levels"));
    drawn_pictures(&mut s);
    while s.ticks_pending() {
        s.advance_tick();
    }
    assert!(s.edit_adjust_field(0, "black_pct", 30.0).unwrap());
    assert!(!s.ticks_pending(), "nothing waits before the frame draws");
    let before = drawn_pictures(&mut s);
    assert!(s.ticks_pending(), "the drawn frame queued the look");
    let mut ticks = 0;
    while s.ticks_pending() {
        s.advance_tick();
        ticks += 1;
        assert!(ticks < 100);
    }
    let after = drawn_pictures(&mut s);
    assert_ne!(before[0].0, after[0].0, "the made look is drawn");
}

/// Criterion 30: after three changes and the wait's ticks, the canvas shows the picture a fresh
/// session with the same values shows (no value in between is left on the canvas).
#[test]
fn c30_the_picture_after_the_wait_is_the_fresh_open_picture() {
    let made = |values: &[f64]| {
        let mut s = Session::new(290_303);
        let image = place_on_page(&s);
        s.selection.set(&[image]);
        assert!(s.add_adjust_step("levels"));
        for black in values {
            assert!(s.edit_adjust_field(0, "black_pct", *black).unwrap());
            drawn_pictures(&mut s);
        }
        let mut ticks = 0;
        while s.ticks_pending() {
            s.advance_tick();
            ticks += 1;
            assert!(ticks < 100);
        }
        drawn_pictures(&mut s)
    };
    let edited = made(&[10.0, 20.0, 30.0]);
    let fresh = made(&[30.0]);
    assert_eq!(edited.len(), 1);
    assert_eq!(edited[0].0, fresh[0].0, "the same look");
    assert_eq!(edited[0].1.pixels, fresh[0].1.pixels, "the same pixels");
}
