//! `specs/cb8k` slice 6 in the session: a picture entering an Image operation starts on Laser
//! (auto) (criterion 48), Restore original goes back to it (criterion 49), "default adjustments"
//! (criterion 50), the changed marker (criterion 43) and the busy AI rows (criterion 46).

use std::sync::Arc;

use curvyo_document_core::{AdjustOwner, Affine, ImageAdjustments, NewImage, NodeId};

use super::tests::{dots, image_op, laser_page, place, undo_label};
use crate::session::Session;

const PHOTO: &[u8] =
    include_bytes!("../../../../curvyo-image-core/tests/fixtures/adjust/photo.png");

/// The photo golden placed on the active laser page as an untouched original (no import rule).
fn place_photo(s: &Session) -> NodeId {
    let origin = s
        .active_manufacturing()
        .unwrap()
        .page
        .clone()
        .unwrap()
        .origin;
    s.document
        .add_images(&[NewImage {
            bytes: Arc::from(PHOTO),
            placement: Affine::new(20.0, 0.0, 0.0, 15.0, origin.x + 10.0, origin.y + 10.0),
            name: "Photo 1".to_owned(),
        }])
        .unwrap()[0]
}

fn shown(s: &Session, id: NodeId) -> ImageAdjustments {
    s.document.shown_adjustments(id).unwrap().adjustments
}

fn preset(s: &Session, id: NodeId) -> Option<String> {
    shown(s, id).preset
}

/// The registers a Laser (auto) pick writes on an untouched copy of picture `id`'s session.
fn picked_dither(s: &mut Session, id: NodeId) -> Option<curvyo_document_core::StoredDither> {
    s.selection.set(&[id]);
    assert!(s.pick_adjust_preset("laser_auto"));
    let dither = shown(s, id).dither;
    let _ = s.undo();
    assert_eq!(preset(s, id), None);
    dither
}

/// Criterion 48: the Select bar's Image button (a new operation) moves an untouched picture onto
/// Laser (auto), Strength 50, the kind's dither as by a pick, in the assignment's one step; one
/// undo takes both back.
#[test]
fn c48_the_image_button_starts_an_untouched_picture_on_laser_auto() {
    let mut s = laser_page();
    let image = place_photo(&s);
    let kind_dither = picked_dither(&mut s, image);
    assert_eq!(
        kind_dither.as_ref().map(|d| d.mode.as_str()),
        Some("atkinson")
    );
    let steps = s.undo_len();
    s.selection.set(&[image]);
    assert!(s.press_operation_kind("image", false).is_some());
    assert_eq!(s.undo_len(), steps + 1, "one step");
    assert_eq!(undo_label(&mut s), "Assign to Image 1");
    let after = shown(&s, image);
    assert_eq!(after.preset.as_deref(), Some("laser_auto"));
    assert_eq!(after.strength, 50);
    assert_eq!(after.dither, kind_dither);
    assert_eq!(after.steps, []);
    let _ = s.undo();
    assert!(
        s.picture_operations(image).is_empty(),
        "the assignment undone"
    );
    let back = shown(&s, image);
    assert_eq!((back.preset, back.dither), (None, None));
}

/// Criterion 48: a reused operation, a tick and a number key do the same; a second picture into
/// the same operation too.
#[test]
fn c48_reuse_tick_and_number_key_start_on_laser_auto() {
    let mut s = laser_page();
    let first = place(&s, 8.0, 4.0);
    let second = place(&s, 8.0, 4.0);
    let third = place(&s, 8.0, 4.0);
    s.selection.set(&[first]);
    let op = s.press_operation_kind("image", false).unwrap();
    assert_eq!(preset(&s, first).as_deref(), Some("laser_auto"));
    s.selection.set(&[second]);
    assert_eq!(s.press_operation_kind("image", false), Some(op), "reused");
    assert_eq!(preset(&s, second).as_deref(), Some("laser_auto"));
    s.selection.set(&[third]);
    assert!(s.set_selection_in_operation(op, true), "a tick or a drag");
    assert_eq!(preset(&s, third).as_deref(), Some("laser_auto"));
    let fourth = place(&s, 8.0, 4.0);
    s.selection.set(&[fourth]);
    assert!(s.toggle_selection_by_number(1));
    assert_eq!(preset(&s, fourth).as_deref(), Some("laser_auto"));
}

/// Criterion 48: a picture not at default adjustments, a second assignment and another kind of
/// operation write no register; a clone of an untouched original gets the start as its own set
/// and the original keeps its registers (criterion 48 amendment, customer 2026-12-16).
#[test]
fn c48_what_does_not_start_on_laser_auto() {
    let mut s = laser_page();
    let levels = place(&s, 8.0, 4.0);
    s.selection.set(&[levels]);
    assert!(s.add_adjust_step("levels"));
    let dithered = place(&s, 8.0, 4.0);
    s.selection.set(&[dithered]);
    assert!(s.set_picture_dither("jarvis"));
    let cropped = place(&s, 8.0, 4.0);
    s.selection.set(&[cropped]);
    assert!(s.add_adjust_step("crop"));
    let kept: Vec<_> = [levels, dithered, cropped]
        .iter()
        .map(|&id| shown(&s, id))
        .collect();
    s.selection.set(&[levels, dithered, cropped]);
    assert!(s.press_operation_kind("image", false).is_some());
    for (id, before) in [levels, dithered, cropped].iter().zip(&kept) {
        assert_eq!(&shown(&s, *id), before, "adjusted pictures keep everything");
    }
    // A second assignment: in an Image operation already.
    let twice = place(&s, 8.0, 4.0);
    s.selection.set(&[twice]);
    assert!(s.press_operation_kind("image", false).is_some());
    assert!(s.document.restore_original(twice).unwrap());
    let untouched = shown(&s, twice);
    s.selection.set(&[twice]);
    assert!(s.press_operation_kind("image", true).is_some());
    assert_eq!(
        shown(&s, twice),
        untouched,
        "a second assignment writes nothing"
    );
    // A clone of an untouched original starts on Laser (auto) as its own set; an Engrave
    // operation is no Image operation.
    let original = place(&s, 8.0, 4.0);
    s.selection.set(&[original]);
    s.linked_clone();
    let clone = s.selection.ids()[0];
    assert!(s.press_operation_kind("image", true).is_some());
    assert_eq!(preset(&s, original), None);
    let clone_shown = s.document.shown_adjustments(clone).unwrap();
    assert_eq!(clone_shown.owner, AdjustOwner::CloneOwn);
    assert_eq!(
        clone_shown.adjustments.preset.as_deref(),
        Some("laser_auto")
    );
    let engraved = place(&s, 8.0, 4.0);
    s.selection.set(&[engraved]);
    assert!(s.press_operation_kind("engrave", true).is_some());
    assert_eq!(preset(&s, engraved), None);
}

/// Criterion 49: Restore original sets Laser (auto), Strength 50, the kind's dither and no steps
/// in one step "Restore original"; the dots equal a Laser (auto) pick's; greyed while so; undo
/// brings everything back.
#[test]
fn c49_restore_original_goes_back_to_laser_auto() {
    let mut s = laser_page();
    let image = place_photo(&s);
    image_op(&mut s, &[image], 0.1);
    s.selection.set(&[image]);
    assert!(s.pick_adjust_preset("laser_auto"));
    let auto_dots = dots(&s);
    let auto = shown(&s, image);
    assert!(
        !s.adjustments_view().unwrap().restore_enabled,
        "a pick at Strength 50 is the start"
    );
    assert!(s.pick_adjust_preset("photo"));
    assert!(s.set_adjust_strength(70.0).is_ok());
    assert!(s.add_adjust_step("crop"));
    assert!(s.make_adjust_editable());
    assert!(s.set_picture_dither("jarvis"));
    let adjusted = shown(&s, image);
    assert!(adjusted.steps.len() >= 3);
    assert!(s.adjustments_view().unwrap().restore_enabled);
    assert!(s.restore_original_adjustments());
    assert_eq!(undo_label(&mut s), "Restore original");
    let restored = shown(&s, image);
    assert_eq!(restored.preset.as_deref(), Some("laser_auto"));
    assert_eq!(restored.strength, 50);
    assert!(restored.steps.is_empty(), "Crop and the steps gone");
    assert_eq!(restored.dither, auto.dither);
    assert!(dots(&s) == auto_dots, "the dots of criterion 19");
    assert!(!s.adjustments_view().unwrap().restore_enabled, "greyed");
    assert!(!s.restore_original_adjustments());
    let _ = s.undo();
    assert_eq!(shown(&s, image), adjusted, "undo brings everything back");
}

/// Criterion 49: on a clone Restore sets the clone's own set and keeps the original.
#[test]
fn c49_restore_on_a_clone_keeps_its_original() {
    let mut s = laser_page();
    let image = place(&s, 8.0, 4.0);
    s.selection.set(&[image]);
    s.linked_clone();
    let clone = s.selection.ids()[0];
    s.selection.set(&[image]);
    assert!(s.pick_adjust_preset("photo"));
    let original = shown(&s, image);
    s.selection.set(&[clone]);
    assert!(s.restore_original_adjustments());
    let own = s.document.shown_adjustments(clone).unwrap();
    assert_eq!(own.owner, AdjustOwner::CloneOwn);
    assert_eq!(own.adjustments.preset.as_deref(), Some("laser_auto"));
    assert_eq!(shown(&s, image), original, "the original unchanged");
}

/// Criterion 50: a fresh picture is at default adjustments, a restored one is not, so a document
/// without a laser page shows the pointer for it; Expert + Floyd-Steinberg + no steps burns the
/// untouched dots.
#[test]
fn c50_default_adjustments_and_the_untouched_dots() {
    let mut s = laser_page();
    let image = place(&s, 8.0, 4.0);
    image_op(&mut s, &[image], 0.1);
    s.selection.set(&[image]);
    let plain = dots(&s);
    assert!(curvyo_ui_core::is_default_adjustments(&shown(&s, image)));
    assert!(s.restore_original_adjustments());
    assert!(!curvyo_ui_core::is_default_adjustments(&shown(&s, image)));
    assert!(s.pick_adjust_preset("expert"));
    let _ = s.set_picture_dither("floyd_steinberg");
    assert!(
        dots(&s) == plain,
        "Expert, Floyd-Steinberg, no steps: the 0123 dots"
    );

    let mut drawing = Session::new(290_650);
    let picture = super::tests::place_on_page(&drawing);
    drawing.selection.set(&[picture]);
    assert!(
        drawing.adjust_pointer_view().is_none(),
        "default: no pointer"
    );
    assert!(drawing.restore_original_adjustments());
    assert!(
        drawing.adjust_pointer_view().is_some(),
        "restored: the pointer"
    );
}

/// Criterion 43: the changed marker's description per picture.
#[test]
fn c43_the_changed_marker_names_what_differs_from_laser_auto() {
    let mut s = laser_page();
    let image = place(&s, 8.0, 4.0);
    image_op(&mut s, &[image], 0.1);
    s.selection.set(&[image]);
    let changed = |s: &Session| s.adjustments_view().unwrap().changed;
    assert!(s.pick_adjust_preset("laser_auto"));
    assert_eq!(changed(&s), None, "Laser (auto) at its kind's dither");
    assert!(s.set_background_toggle(true).is_some());
    assert_eq!(changed(&s), None, "the toggle's step is in view");
    assert!(s.set_background_toggle(false).is_some());
    assert!(s.set_picture_dither("jarvis"));
    assert_eq!(changed(&s).as_deref(), Some("Changed: Dither"));
    assert!(s.restore_original_adjustments());
    assert!(s.add_adjust_step("crop"));
    assert!(s.add_adjust_step("resize"));
    assert_eq!(
        changed(&s).as_deref(),
        Some("Changed: 2 steps"),
        "Crop counts"
    );
    assert!(s.restore_original_adjustments());
    assert!(s.pick_adjust_preset("photo"));
    assert_eq!(changed(&s).as_deref(), Some("Changed: Preset"));
    assert!(s.pick_adjust_preset("expert"));
    assert!(s.set_picture_dither("jarvis"));
    for kind in ["levels", "sharpen", "crop"] {
        assert!(s.add_adjust_step(kind));
    }
    assert_eq!(
        changed(&s).as_deref(),
        Some("Changed: Preset, Dither, 3 steps")
    );
}

/// Criterion 46: an AI step row downloading, or whose host failed, is a busy row the folded view
/// shows and the marker does not count; ready, it is not.
#[test]
fn c46_busy_ai_rows_are_named_for_the_folded_view() {
    let mut s = laser_page();
    let image = place(&s, 8.0, 4.0);
    image_op(&mut s, &[image], 0.1);
    s.selection.set(&[image]);
    assert!(s.add_adjust_step("levels"));
    assert!(s.add_adjust_step("ai_denoise"));
    let view = s.adjustments_view().unwrap();
    let row = view
        .steps
        .iter()
        .find(|r| r.kind == "ai_denoise")
        .and_then(|r| r.index)
        .unwrap();
    assert_eq!(view.busy_rows, [0usize; 0]);
    // Expert at Floyd-Steinberg: the photo-like ramp's kind dithers with Atkinson.
    assert_eq!(
        view.changed.as_deref(),
        Some("Changed: Preset, Dither, 2 steps")
    );
    for state in ["downloading", "unreachable", "checksum"] {
        assert!(s.set_ai_model_state("denoise", state, 1_000));
        let view = s.adjustments_view().unwrap();
        assert_eq!(view.busy_rows, [row], "{state}");
        assert_eq!(
            view.changed.as_deref(),
            Some("Changed: Preset, Dither, 1 step")
        );
    }
    assert!(s.set_ai_model_state("denoise", "ready", 0));
    assert_eq!(s.adjustments_view().unwrap().busy_rows, [0usize; 0]);
}
