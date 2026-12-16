//! `specs/cb8k` slice 2 in the session: Laser (auto) and its derived line (criteria 19, 20),
//! the Remove background toggle as a view of the stack (21 to 23), the Expert row (24) and a new
//! picture on a laser page starting on Laser (auto) (27).

use curvyo_document_core::ObjectSnapshot;

use super::tests::{dots, engraved, laser_page, undo_label, untouched_image_op};
use crate::session::Session;

const GOLDENS: [(&str, &[u8], &str, &str); 4] = [
    (
        "photo",
        include_bytes!("../../../../curvyo-image-core/tests/fixtures/adjust/photo.png"),
        "Photo",
        "atkinson",
    ),
    (
        "graphic",
        include_bytes!("../../../../curvyo-image-core/tests/fixtures/adjust/graphic.png"),
        "Graphics",
        "ordered",
    ),
    (
        "pen",
        include_bytes!("../../../../curvyo-image-core/tests/fixtures/adjust/pen.png"),
        "Line art",
        "threshold",
    ),
    (
        "kind_stamp",
        include_bytes!("../../../../curvyo-image-core/tests/fixtures/adjust/kind_stamp.png"),
        "Black and white",
        "threshold",
    ),
];

fn keys(s: &Session) -> Vec<&'static str> {
    s.adjustments_view()
        .unwrap()
        .presets
        .iter()
        .map(|p| p.key)
        .collect()
}

/// Imports `bytes` as a file from outside, at the active page.
fn import(s: &mut Session, bytes: &[u8]) -> curvyo_document_core::NodeId {
    s.import_begin(None);
    s.import_add(bytes, "picture.png");
    assert_eq!(s.import_finish(false).imported, 1);
    s.objects()
        .iter()
        .rev()
        .find_map(|o| match o {
            ObjectSnapshot::Image(image) => Some(image.id),
            _ => None,
        })
        .unwrap()
}

/// Criterion 24: Dot raster and Newspaper are behind Expert: not offered with Photo, offered
/// after a press of Expert, and a pick of Dot raster keeps the row with Expert as the open group.
#[test]
fn c24_dot_raster_and_newspaper_are_behind_expert() {
    let (mut s, _, _) = engraved();
    assert!(s.pick_adjust_preset("photo"));
    assert_eq!(
        keys(&s),
        [
            "laser_auto",
            "photo",
            "graphics",
            "black_white",
            "line_art",
            "expert"
        ]
    );
    assert!(s.pick_adjust_preset("expert"));
    assert_eq!(&keys(&s)[6..], ["dot_raster", "newspaper"]);
    assert!(s.pick_adjust_preset("dot_raster"));
    let view = s.adjustments_view().unwrap();
    assert_eq!(view.presets.len(), 8, "the row stays");
    let expert = view.presets.iter().find(|p| p.key == "expert").unwrap();
    assert!(!expert.pressed && expert.open_group);
    assert!(
        view.presets
            .iter()
            .any(|p| p.key == "dot_raster" && p.pressed)
    );
}

/// Criteria 19, 20: a pick of Laser (auto) is one step that writes the dither of the detected
/// kind, the line names the kind without the Strength, and Make editable keeps the dots, the
/// dither and the toggle's step.
#[test]
fn c19_c20_laser_auto_picks_its_kind_and_make_editable_keeps_the_dots() {
    let (mut s, _, _) = engraved();
    assert!(s.pick_adjust_preset("laser_auto"));
    assert_eq!(undo_label(&mut s), "Edit adjustments");
    let view = s.adjustments_view().unwrap();
    assert_eq!(view.presets[0].key, "laser_auto");
    assert!(view.presets[0].pressed);
    assert_eq!(view.dither.dither, "atkinson", "a ramp is a photo");
    let derived = view.derived.unwrap();
    assert_eq!(derived.line, "From preset Laser (auto) \u{b7} Photo");
    assert!(view.background.is_some(), "the toggle under Laser (auto)");
    assert!(s.set_ai_model_state("background", "ready", 0));
    assert!(s.set_background_toggle(true).is_some());
    let with_preset = dots(&s);
    assert!(s.make_adjust_editable());
    let view = s.adjustments_view().unwrap();
    assert!(view.presets.iter().any(|p| p.key == "expert" && p.pressed));
    assert_eq!(view.dither.dither, "atkinson", "the dither is kept");
    assert_eq!(
        view.steps.last().map(|r| r.kind),
        Some("remove_background"),
        "the toggle's step stays, as a row now"
    );
    assert_eq!(dots(&s), with_preset);
}

/// Criteria 21, 23: the toggle adds the step in one step "Edit adjustments" and stands for it
/// (no row, no add button); off keeps it switched off; another preset shows it as a row.
#[test]
fn c21_c23_the_toggle_is_a_view_of_the_remove_background_step() {
    let (mut s, _, _) = engraved();
    assert!(s.pick_adjust_preset("laser_auto"));
    let view = s.adjustments_view().unwrap();
    let toggle = view.background.unwrap();
    assert!(
        !toggle.pressed && toggle.row.is_none(),
        "not pressed for a new picture"
    );
    assert!(
        view.add_geometry
            .iter()
            .all(|b| b.kind != "remove_background")
    );
    let before = s.document.own_step_count();
    assert_eq!(s.set_background_toggle(true), Some(0));
    assert_eq!(s.document.own_step_count(), before + 1);
    assert_eq!(undo_label(&mut s), "Edit adjustments");
    let view = s.adjustments_view().unwrap();
    assert!(view.background.as_ref().unwrap().pressed);
    assert!(view.steps.is_empty(), "not drawn as a row");
    assert_eq!(s.set_background_toggle(true), None, "already on");
    assert_eq!(s.set_background_toggle(false), Some(0));
    let toggle = s.adjustments_view().unwrap().background.unwrap();
    assert!(
        !toggle.pressed && toggle.row == Some(0),
        "kept, switched off"
    );
    assert!(s.pick_adjust_preset("graphics"));
    let view = s.adjustments_view().unwrap();
    assert!(view.background.is_none());
    assert_eq!(view.steps.len(), 1, "an ordinary row again");
    assert!(
        view.add_geometry
            .iter()
            .any(|b| b.kind == "remove_background")
    );
    s.undo();
    s.undo();
    s.undo();
    assert!(
        s.adjustments_view()
            .unwrap()
            .background
            .unwrap()
            .row
            .is_none(),
        "undo takes the step out again"
    );
}

/// Criterion 22: while the host asks for consent nothing is written: the toggle shows the
/// consent line, not pressed, and the stack is unchanged.
#[test]
fn c22_the_consent_comes_before_any_write() {
    let (mut s, _, _) = engraved();
    assert!(s.pick_adjust_preset("laser_auto"));
    let before = s.document.own_step_count();
    assert!(s.set_ai_model_state("background", "asking", 0));
    let toggle = s.adjustments_view().unwrap().background.unwrap();
    assert!(!toggle.pressed);
    assert!(
        toggle
            .consent
            .unwrap()
            .starts_with("Downloads the Remove background model")
    );
    assert!(s.set_ai_model_state("background", "absent", 0), "Cancel");
    assert_eq!(s.document.own_step_count(), before, "no undo step");
    assert!(
        s.adjustments_view()
            .unwrap()
            .background
            .unwrap()
            .consent
            .is_none()
    );
}

/// Criterion 27: a picture imported onto a laser page starts on Laser (auto), Strength 50, toggle
/// off, with the dither of its kind, in the import's one step; it burns the dots of the preset of
/// its kind; on a design page it starts on Expert.
#[test]
fn c27_a_new_picture_on_a_laser_page_starts_on_laser_auto() {
    for (name, bytes, kind, dither) in GOLDENS {
        let mut s = laser_page();
        let before = s.document.own_step_count();
        let image = import(&mut s, bytes);
        assert_eq!(s.document.own_step_count(), before + 1, "{name}: one step");
        assert_eq!(undo_label(&mut s), "Import image");
        s.selection.set(&[image]);
        let view = s.adjustments_view().unwrap();
        assert!(view.presets[0].pressed, "{name}: Laser (auto)");
        assert_eq!(view.strength.as_ref().unwrap().value, 50);
        assert_eq!(view.dither.dither, dither, "{name}");
        assert_eq!(
            view.derived.unwrap().line,
            format!("From preset Laser (auto) \u{b7} {kind}")
        );
        assert!(!view.background.unwrap().pressed, "{name}: toggle off");
        untouched_image_op(&mut s, &[image], 0.1);
        s.selection.set(&[image]);
        let auto = dots(&s);
        let key = match kind {
            "Photo" => "photo",
            "Graphics" => "graphics",
            "Line art" => "line_art",
            _ => "black_white",
        };
        assert!(s.pick_adjust_preset(key));
        assert_eq!(dots(&s), auto, "{name}: the dots of {kind}");
    }
    let mut s = Session::new(290_271);
    s.add_page_of_kind("drawing", None).unwrap();
    let image = import(&mut s, GOLDENS[0].1);
    s.selection.set(&[image]);
    let view = s.adjustments_view().unwrap();
    assert!(
        view.presets.iter().any(|p| p.key == "expert" && p.pressed),
        "a design page: Expert"
    );
    assert_eq!(view.dither.dither, "floyd_steinberg");
}
