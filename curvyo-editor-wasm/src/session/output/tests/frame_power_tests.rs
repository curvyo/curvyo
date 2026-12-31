//! The Frame power of `specs/0140` slice 3b in the session (criterion 2; adrs P1; ux-notes LP8 to
//! LP10): edited on the machine record in the Machines tab after Pulse length, never on the page,
//! and the frame bytes at it only when the connector takes power and the page's Laser mode is on.

use curvyo_laser_core::GENERIC_LASER_ID;
use curvyo_laser_core::job::FrameShape;

use super::{cut, laser_with_square, undo_label};
use crate::session::Session;

/// A laser page framing a square on the maker's own copy of the generic laser.
fn page_on_own_machine() -> (Session, String) {
    let (mut s, square) = laser_with_square();
    cut(&mut s, &[square]);
    let id = s.duplicate_machine(GENERIC_LASER_ID, [3; 16], 1).unwrap();
    assert!(s.pick_machine_profile(&id));
    (s, id)
}

fn text(s: &Session, powered: bool) -> String {
    String::from_utf8(s.frame_bytes_at(FrameShape::Rectangle, powered).unwrap()).unwrap()
}

#[test]
fn lp8_frame_power_is_a_record_field_after_pulse_length_with_its_notices() {
    let (mut s, id) = page_on_own_machine();
    let keys: Vec<&str> = s
        .machines_view()
        .sections
        .iter()
        .flat_map(|section| section.rows.iter())
        .filter(|row| row.id == id)
        .flat_map(|row| row.fields.iter().map(|f| f.key))
        .collect();
    let at = keys.iter().position(|k| *k == "pulse_length").unwrap();
    assert_eq!(keys.get(at + 1), Some(&"frame_power"), "{keys:?}");
    assert_eq!(
        s.set_machine_value(&id, "frame_power", "7", 2),
        Ok(Some("Frame power limited to 5 %.".to_owned()))
    );
    assert_eq!(undo_label(&mut s), "Edit frame power");
    assert_eq!(
        s.set_machine_value(&id, "frame_power", "1.26", 3),
        Ok(Some("Frame power rounded to 1.3 %.".to_owned()))
    );
    assert_eq!(s.frame_power().get(), 13);
}

#[test]
fn c2_at_zero_percent_and_without_a_taking_connector_the_frame_is_dark() {
    let (mut s, id) = page_on_own_machine();
    let dark = text(&s, false);
    assert_eq!(text(&s, true), dark, "0 % is today's frame");
    assert_eq!(s.set_machine_value(&id, "frame_power", "1", 2), Ok(None));
    assert_eq!(
        text(&s, false),
        dark,
        "an older connector gets the dark frame"
    );
    let lit = text(&s, true);
    assert!(lit.lines().any(|l| l == "M4"), "{lit}");
    assert!(
        lit.lines().any(|l| l.ends_with(" S10")),
        "1 % of 1000: {lit}"
    );
}

#[test]
fn lp9_laser_mode_off_on_the_page_runs_the_frame_at_zero() {
    let (mut s, id) = page_on_own_machine();
    assert_eq!(s.set_machine_value(&id, "frame_power", "1", 2), Ok(None));
    let field = |s: &Session| {
        s.machines_view()
            .sections
            .iter()
            .flat_map(|section| section.rows.iter())
            .filter(|row| row.id == id)
            .flat_map(|row| row.fields.iter())
            .find(|f| f.key == "frame_power")
            .map(|f| f.greyed)
            .unwrap()
    };
    assert_eq!(field(&s), None);
    s.set_machine_laser_mode(false);
    assert_eq!(s.frame_power().get(), 0, "the page's Laser mode is off");
    assert!(!text(&s, true).contains("M4"));
    assert_eq!(s.set_machine_value(&id, "laser_mode", "off", 3), Ok(None));
    assert_eq!(field(&s), Some("Laser mode is off"));
}

#[test]
fn p1_the_page_copy_never_carries_the_frame_power_nor_differs_for_it() {
    let (mut s, id) = page_on_own_machine();
    let machine = |s: &Session| {
        let view: serde_json::Value = serde_json::from_str(&s.manufacturing_view_json()).unwrap();
        view["machine"].clone()
    };
    let before = machine(&s);
    assert_eq!(s.set_machine_value(&id, "frame_power", "2", 2), Ok(None));
    assert_eq!(
        machine(&s),
        before,
        "the Machine block is unchanged: no row, no difference"
    );
    assert!(!before.to_string().contains("frame_power"));
}
