//! Session tests of `specs/0161-cnc-output` slice 8 (criteria 95, 98, 100, 102, `ux-notes.md`
//! 23): the footer's control set and the Frame button on a CNC page, the frame text the
//! connector takes, the head ring, the Connection group, and Send greyed for the pairing.

use curvyo_laser_core::job::FrameShape;
use serde_json::Value;

use super::super::Session;
use super::slice7_tests::{machine_row, own_page};

fn group(s: &Session) -> Value {
    serde_json::to_value(s.output_group_view().unwrap()).unwrap()
}

#[test]
fn c95_c98_a_cnc_page_has_the_cnc_controls_and_frames_its_toolpath() {
    let (s, _) = own_page();
    let v = group(&s);
    assert_eq!(v["controls"], "cnc");
    assert_eq!(v["frame"]["enabled"], true, "{v}");
    for shape in [FrameShape::Rectangle, FrameShape::RubberBand] {
        let text = String::from_utf8(s.frame_bytes(shape).unwrap()).unwrap();
        assert!(text.starts_with("(Curvyo CNC frame: "), "{text}");
        assert!(text.contains("\nM5\nG0 Z5\n"), "{text}");
        let moves = curvyo_connector_core::check_spindle(&text).unwrap();
        assert!(moves.len() >= 4, "{shape:?}");
        assert!(
            curvyo_connector_core::check_frame(&text).is_err(),
            "not a laser frame"
        );
    }
    let mut empty = Session::new(161_801);
    empty.add_page_of_kind("curvyo.cnc", None).unwrap();
    let v = group(&empty);
    assert_eq!(v["frame"]["cause"], "Nothing to frame");
    assert!(empty.frame_bytes(FrameShape::Rectangle).is_none());
}

#[test]
fn c98_the_head_ring_stands_at_the_work_position() {
    let (mut s, _) = own_page();
    let page = s.active_cnc().unwrap().page;
    assert!(s.set_frame_head(50.0, 100.0, false));
    let place = s.cnc_frame_head_place(50.0, 100.0).unwrap();
    assert!((place.x - (page.origin.x + 50.0)).abs() < 1e-9);
    let height = page.size.height.as_mm();
    assert!((place.y - (page.origin.y + height - 100.0)).abs() < 1e-9);
    assert!(s.clear_frame_head());
}

#[test]
fn x0k2_the_entry_ring_shows_on_a_cnc_page_and_hides_the_play_head() {
    let (mut s, _) = own_page();
    assert!(!s.frame_head_shown());
    assert!(s.set_focus_ring(50.0, 100.0));
    assert!(s.frame_head_shown());
    assert!(s.clear_focus_ring());
    assert!(!s.frame_head_shown());
}

#[test]
fn c100_the_connection_group_replaces_the_connector_field() {
    let (mut s, id) = own_page();
    let row = machine_row(&s, &id);
    assert_eq!(row["connection"]["connector_address"], "127.0.0.1:7447");
    let keys: Vec<&str> = row["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["key"].as_str().unwrap())
        .collect();
    assert!(!keys.contains(&"connector"), "{keys:?}");
    s.set_machine_connection_of(&id, "lab:7447", "/dev/ttyUSB0", 115_200.0, 3);
    let connection = s.cnc_record().unwrap().values.connection;
    assert_eq!(connection.connector_address, "lab:7447");
    assert_eq!(connection.controller_port, "/dev/ttyUSB0");
    let builtin = machine_row(&s, curvyo_cnc_core::GENERIC_GRBL_ROUTER.id);
    assert_eq!(builtin["connection"], Value::Null);
}

/// The P9 follow-up: Send on a CNC page is greyed for the pairing causes, as on a laser page.
#[test]
fn c102_send_is_greyed_by_the_pairing_as_on_a_laser_page() {
    let (mut s, _) = own_page();
    for (link, cause) in [
        ("not_paired", "not_paired"),
        ("no_longer_paired", "no_longer_paired"),
        ("key_changed", "key_changed"),
        ("browser", "browser"),
    ] {
        s.set_send_link(link);
        let send = &group(&s)["send"];
        assert_eq!(send["enabled"], false, "{link}");
        assert_eq!(send["cause"], cause, "{link}");
        assert!(s.cnc_send_job().is_none(), "{link}");
    }
    s.set_send_link("paired");
    assert_eq!(group(&s)["send"]["enabled"], true);
    assert!(s.cnc_send_job().is_some());
    // The connector's mode stays the cause before the pairing's.
    s.set_send_controller("gcode", "laser");
    assert_eq!(group(&s)["send"]["cause"], "format_not_spoken");
}
