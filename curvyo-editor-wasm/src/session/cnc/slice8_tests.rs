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
    assert!(s.set_entry_ring(50.0, 100.0, false));
    assert!(s.frame_head_shown());
    assert!(s.clear_entry_ring());
    assert!(!s.clear_entry_ring());
    assert!(!s.frame_head_shown());
}

#[test]
fn x0k2_slice5_the_entry_ring_is_its_own_and_the_focus_ring_leaves_it_alone() {
    let (mut s, _) = own_page();
    let view = curvyo_document_core::ViewTransform::identity();
    assert!(s.set_entry_ring(50.0, 100.0, false));
    assert!(s.set_focus_ring(20.0, 30.0));
    let both = s.frame_head_overlay(view).unwrap().triangles.len();
    assert!(s.clear_focus_ring());
    let ring_only = s.frame_head_overlay(view).unwrap().triangles.len();
    assert!(ring_only > 0 && both > ring_only, "{both} {ring_only}");
    assert!(s.frame_head_shown(), "the entry ring stays");
    assert!(s.clear_entry_ring());
    assert!(s.frame_head_overlay(view).is_none());
}

#[test]
fn x0k2_slice5_place_job_points_is_the_placement_of_the_rings() {
    let (mut s, _) = own_page();
    let placed = s.place_job_points(&[[50.0, 100.0], [10.0, 20.0]]);
    let one = s.job_point_place(50.0, 100.0).unwrap();
    assert_eq!(placed[0], Some([one.x, one.y]));
    assert!(placed[1].is_some());
    // The ring stands at the first point, and its screen centre is the view's image of it.
    assert!(s.set_entry_ring(50.0, 100.0, true));
    let (sx, sy) = s.view().document_to_screen(one);
    assert_eq!(s.entry_ring_screen(), Some([sx, sy]));
    assert!(s.clear_entry_ring());
    assert_eq!(s.entry_ring_screen(), None);
}

#[test]
fn x0k2_slice5_a_page_that_cannot_place_shows_no_ring_and_no_point() {
    // No page placement off a mapped page: an empty session has neither.
    let mut s = Session::new(161_802);
    assert!(!s.set_entry_ring(1.0, 2.0, false));
    assert_eq!(s.place_job_points(&[[1.0, 2.0]]), vec![None]);
    assert!(!s.frame_head_shown());
}

#[test]
fn x0k2_slice5_the_hot_entry_ring_is_drawn_in_the_accent() {
    let (mut s, _) = own_page();
    let view = curvyo_document_core::ViewTransform::identity();
    let colours = |s: &Session| {
        let mut all: Vec<_> = s
            .frame_head_overlay(view)
            .unwrap()
            .triangles
            .iter()
            .map(|v| v.color)
            .collect();
        all.dedup();
        all
    };
    assert!(s.set_entry_ring(50.0, 100.0, false));
    let ink = colours(&s);
    assert!(s.set_entry_ring(50.0, 100.0, true));
    let hot = colours(&s);
    assert_ne!(ink, hot, "the accent replaces the ink");
    assert_eq!(ink.len(), hot.len());
}

#[test]
fn x0k2_a_reference_marker_stands_at_the_work_position_of_a_cnc_page() {
    let (mut s, _) = own_page();
    assert!(s.set_job_reference_markers(&[[50.0, 100.0]], None));
    let place = s.cnc_frame_head_place(50.0, 100.0).unwrap();
    assert_eq!(s.job_point_place(50.0, 100.0), Some(place));
    let view = curvyo_document_core::ViewTransform::identity();
    assert!(s.frame_head_overlay(view).is_some());
    assert!(s.clear_job_reference_markers());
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
    assert_eq!(group(&s)["send"]["text"], "This connector runs a laser");
    // A mill's connector, the fake one too, tells the spindle mode: Send goes.
    s.set_send_controller("gcode", "spindle");
    assert_eq!(group(&s)["send"]["enabled"], true);
    assert!(s.cnc_send_job().is_some());
}

/// `specs/bkdk` S1-C29, UX 1.3: the connector's dialect keys decide whether a page's dialect goes.
#[test]
fn bkdk_s1_c29_send_is_greyed_when_the_connectors_dialect_keys_do_not_name_the_pages() {
    let (mut s, id) = own_page();
    s.set_send_link("paired");
    // Unknown keys (an older connector) grey nothing.
    assert_eq!(group(&s)["send"]["enabled"], true);
    // A LinuxCNC connector does not take this GRBL page's G-code.
    s.set_send_dialect_keys("mill-linuxcnc");
    let send = &group(&s)["send"];
    assert_eq!(send["enabled"], false);
    assert_eq!(send["cause"], "format_not_spoken");
    assert_eq!(send["text"], "This connector drives a LinuxCNC machine");
    assert!(s.cnc_send_job().is_none());
    // A GRBL connector that names this page's key takes it, once its config answer is read.
    s.set_send_dialect_keys("mill-grbl,mill-grblm3,mill-grblstm,mill-grblhal,laser-grbl");
    assert_eq!(
        group(&s)["send"]["text"],
        "Reading the connector's setup",
        "the keys come with the config the connector holds"
    );
    s.connector_config_take(&id, "unsupported", true, "workshop-pi", 5);
    assert_eq!(group(&s)["send"]["enabled"], true);
    assert!(s.cnc_send_job().is_some());
    // A laser job never goes to LinuxCNC.
    s.set_send_dialect_keys("mill-linuxcnc");
    assert_eq!(
        s.send_shape_cause(crate::session::output::SendShape::LASER),
        Some("LinuxCNC takes spindle jobs only for now")
    );
}

/// UX 1.3: a connector whose controller takes no job (no adapter) and a grblHAL page on a GRBL 1.1
/// connector (Frage vd22 A) say why Send is greyed.
#[test]
fn bkdk_s1_c29_a_connector_without_the_adapter_and_a_dialect_the_controller_lacks_grey_send() {
    let (mut s, _) = own_page();
    s.set_send_link("paired");
    s.set_send_dialect_keys("none");
    let send = &group(&s)["send"];
    assert_eq!(send["enabled"], false);
    assert_eq!(send["cause"], "format_not_spoken");
    assert_eq!(
        send["text"],
        "Jobs need the Curvyo adapter on the LinuxCNC host"
    );
    assert!(s.cnc_send_job().is_none());
    // GRBL 1.1 names four keys: a grblHAL page's key is not among them.
    s.set_send_dialect_keys("mill-grbl,mill-grblm3,mill-grblstm,laser-grbl");
    assert_eq!(
        s.send_key_cause("mill-grblhal"),
        Some("This connector's controller does not take this dialect")
    );
    assert_eq!(s.send_key_cause("mill-grbl"), None);
    assert_eq!(
        s.send_key_cause("mill-duet"),
        Some("This connector drives a GRBL machine")
    );
}

#[test]
fn x0k2_slice5_set_entry_ring_says_whether_what_shows_changed_and_clears_on_an_unplaceable_page() {
    let (mut s, _) = own_page();
    assert!(s.set_entry_ring(50.0, 100.0, false), "a ring appears");
    assert!(
        !s.set_entry_ring(50.0, 100.0, false),
        "the same ring is no change"
    );
    assert!(s.set_entry_ring(50.0, 100.0, true), "hot is a change");
    let other = s.add_page();
    assert!(s.activate_page(&other));
    assert!(
        s.set_entry_ring(50.0, 100.0, true),
        "the page cannot place it: the ring that showed leaves, which is a change"
    );
    assert_eq!(s.entry_ring_screen(), None);
    assert!(
        !s.set_entry_ring(50.0, 100.0, true),
        "nothing left to clear"
    );
}

/// `specs/bkdk` ux-notes 2.1 "after the causes of 1.3": a controller that does not take the
/// page's key is said before "Reading the connector's setup" and before "Saving ...".
#[test]
fn bkdk_s1b_the_slice_1_causes_come_before_the_setup_causes_on_a_cnc_page() {
    let (mut s, id) = own_page();
    s.set_send_link("paired");
    s.set_send_dialect_keys("mill-linuxcnc");
    assert_eq!(
        group(&s)["send"]["text"],
        "This connector drives a LinuxCNC machine"
    );
    // the keys come with the config: once it is read, only the setup causes of the section follow
    s.set_send_dialect_keys("mill-grbl,mill-grblm3,mill-grblstm,mill-grblhal,laser-grbl");
    assert_eq!(group(&s)["send"]["text"], "Reading the connector's setup");
    s.connector_config_take(&id, "unsupported", true, "workshop-pi", 5);
    assert_eq!(group(&s)["send"]["enabled"], true);
}

/// `specs/bkdk` S3j-C14, UX 8.3: the key cause names what is at the other end, per controller.
#[test]
fn bkdk_s3j_c14_the_key_cause_names_the_controller_at_the_other_end() {
    let (mut s, _) = own_page();
    let drives = |n: &str| format!("This connector drives a {n} machine");
    // (page's key, connector's keys, cause)
    let table = [
        ("mill-grbl", "mill-smoothie", Some(drives("Smoothieware"))),
        ("mill-grbl", "mill-duet", Some(drives("Duet"))),
        (
            "mill-linuxcnc",
            "mill-smoothie",
            Some(drives("Smoothieware")),
        ),
        ("mill-linuxcnc", "mill-duet", Some(drives("Duet"))),
        ("mill-smoothie", "mill-smoothie", None),
        ("mill-smoothie", "mill-duet", Some(drives("Duet"))),
        ("mill-smoothie", "mill-linuxcnc", Some(drives("LinuxCNC"))),
        (
            "mill-smoothie",
            "mill-grbl,mill-grblm3,laser-grbl",
            Some(drives("GRBL")),
        ),
        ("mill-duet", "mill-duet", None),
        ("mill-duet", "mill-smoothie", Some(drives("Smoothieware"))),
        ("mill-duet", "mill-linuxcnc", Some(drives("LinuxCNC"))),
        (
            "mill-duet",
            "mill-grbl,mill-grblm3,laser-grbl",
            Some(drives("GRBL")),
        ),
    ];
    for (page, keys, cause) in table {
        s.set_send_dialect_keys(keys);
        assert_eq!(
            s.send_key_cause(page).map(str::to_owned),
            cause,
            "{page} on {keys}"
        );
    }
}

/// S3j-C14, UX 8.3: a laser job on these controllers, and a connector that names the controller
/// and sends no keys (older than slice 3).
#[test]
fn bkdk_s3j_c14_spindle_only_words_and_the_older_connector_cause() {
    let (mut s, _) = own_page();
    for (key, name) in [("mill-smoothie", "Smoothieware"), ("mill-duet", "Duet")] {
        s.set_send_dialect_keys(key);
        assert_eq!(
            s.send_shape_cause(crate::session::output::SendShape::LASER),
            Some(format!("{name} takes spindle jobs only for now").as_str()),
        );
        assert_eq!(
            s.send_shape_cause(crate::session::output::SendShape::SPINDLE),
            None
        );
        // No keys, the name only: "This machine needs a newer connector".
        s.set_send_dialect_keys("");
        s.set_send_controller_name(name);
        assert_eq!(
            s.send_shape_cause(crate::session::output::SendShape::SPINDLE),
            Some("This machine needs a newer connector")
        );
        // a laser job is refused by a newer connector too: the cause is the spindle-only one
        assert_eq!(
            s.send_shape_cause(crate::session::output::SendShape::LASER),
            Some(format!("{name} takes spindle jobs only for now").as_str()),
        );
    }
    s.set_send_controller_name("GRBL");
    assert_eq!(
        s.send_shape_cause(crate::session::output::SendShape::SPINDLE),
        None
    );
}
