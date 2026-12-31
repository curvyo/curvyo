//! Independent acceptance tests for `specs/0140-laser-positioning` through the public session
//! (criteria 4 to 6, 9 to 16): page points and Store position, the Start pick "Stored point" with
//! the nine-position anchor, the shifted output, the blocked start, the frame that follows, the
//! keys Alt+Arrow and Ctrl+Alt+Arrow only while this page's frame runs, the crosses, "Use as
//! reference point" on a fixture, save and reopen, and that no point name reaches the machine
//! text. Written from the specification and the UX notes before the implementation was read.
//! The job and the frame are compared as text, so no reader is needed here.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::missing_panics_doc,
    clippy::float_cmp,
    clippy::assert_is_empty,
    missing_docs
)]

use curvyo_document_core::{
    Affine, Document, DocumentSize, NewOperation, NewOutputPage, Point, RectBounds, Timestamp,
    Vec2, pack,
};
use curvyo_editor_wasm::{KeyInput, KeyOutcome, Session, Tool};
use curvyo_laser_core::job::FrameShape;
use serde_json::Value;

/// A 400 x 400 mm laser page with a 210 x 297 mm sheet placed at the origin and one Cut over it:
/// the job's box is X 0 to 210, Y 103 to 400 in work millimetres.
fn laser() -> (Session, String) {
    let d = Document::new(1);
    let drawing = d.pages()[0].clone();
    let _ = d.create_rect(RectBounds::from_corners(
        Point::new(10.0, 20.0),
        Point::new(110.0, 70.0),
    ));
    let made = d
        .add_output_page(NewOutputPage {
            process: "curvyo.laser",
            label: "Laser",
            profile: None,
            work_area: DocumentSize::from_mm(400.0, 400.0),
        })
        .unwrap();
    let page = d.pages().into_iter().find(|p| p.id == made.id).unwrap();
    let placement = d
        .place_page(
            &page.id,
            &drawing.id,
            Affine::translation(Vec2::new(0.0, 0.0)),
        )
        .unwrap();
    let m = page.kind.manufacturing().unwrap();
    let op = d
        .add_operation(
            m,
            &NewOperation {
                kind: "cut",
                name: "Cut 1",
                settings: None,
            },
            0,
            &[vec![placement]],
        )
        .unwrap();
    let mut s = Session::open(7, &pack(&d, "0140-tester").unwrap()).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    s.load_machine_profiles_json("[]");
    s.set_clock(|| Timestamp::from_secs(1_762_948_800));
    assert!(s.activate_page(&page.id));
    s.load_materials(&[], None);
    let _ = s.edit_operation_setting(op, "main", "power", 60.0);
    let _ = s.edit_operation_setting(op, "main", "speed", 600.0);
    s.wipe_history();
    s.set_tool(Tool::Select);
    (s, page.id)
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.output_group_json()).unwrap()
}

fn job(s: &mut Session) -> Option<String> {
    s.export_job("Untitled.curvyo")
        .map(|j| String::from_utf8(j.bytes).unwrap())
}

fn frame(s: &Session) -> Option<String> {
    s.frame_bytes(FrameShape::Rectangle)
        .map(|b| String::from_utf8(b).unwrap())
}

/// The numbers after `axis` (`'X'` or `'Y'`) on the motion lines of `text`.
fn coords(text: &str, axis: char) -> Vec<f64> {
    text.lines()
        .filter(|l| l.starts_with("G0 ") || l.starts_with("G1 "))
        .flat_map(|l| l.split_whitespace())
        .filter_map(|w| w.strip_prefix(axis))
        .filter_map(|n| n.parse::<f64>().ok())
        .collect()
}

/// `text` without a closing park move (`G0` as the last line), which is no part of the job's box.
fn without_park(text: &str) -> String {
    let t = text.trim_end();
    match t.rsplit_once('\n') {
        Some((rest, last)) if last.starts_with("G0 ") => rest.to_owned(),
        _ => t.to_owned(),
    }
}

fn min(v: &[f64]) -> f64 {
    v.iter().copied().fold(f64::INFINITY, f64::min)
}

fn key(
    s: &mut Session,
    name: &str,
    (ctrl, alt): (bool, bool),
    repeat: bool,
    at: f64,
) -> KeyOutcome {
    s.key_down(KeyInput {
        key: name,
        ctrl,
        alt,
        repeat,
        time_ms: at,
        ..KeyInput::default()
    })
}

/// Selects the page's work (Select tool, Ctrl+A).
fn select_all(s: &mut Session) {
    key(s, "a", (true, false), false, 0.0);
    s.wipe_history();
}

// ---- Criterion 9, 10: page points, Store position ----

#[test]
fn c9_a_laser_page_has_its_own_list_of_points_with_add_rename_delete_each_one_undo_step() {
    let (mut s, _) = laser();
    assert_eq!(view(&s)["pagePoints"]["points"], serde_json::json!([]));
    assert_eq!(s.add_page_point("Corner jig", 12.5, 30.0), "");
    let p = &view(&s)["pagePoints"]["points"][0];
    assert_eq!(
        (p["name"].as_str(), p["x"].as_f64(), p["y"].as_f64()),
        (Some("Corner jig"), Some(12.5), Some(30.0))
    );
    assert_eq!(s.undo_len(), 1, "Add is one step");
    assert_eq!(s.rename_page_point(0, "Zero"), "");
    assert_eq!(s.undo_len(), 2, "Rename is one step");
    assert_eq!(view(&s)["pagePoints"]["points"][0]["name"], "Zero");
    assert!(s.delete_page_point(0));
    assert_eq!(s.undo_len(), 3, "Delete is one step");
    assert!(
        view(&s)["pagePoints"]["points"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(s.undo().changed);
    assert_eq!(view(&s)["pagePoints"]["points"][0]["name"], "Zero");
}

#[test]
fn c9_at_most_100_points_and_the_101st_says_so() {
    let (mut s, _) = laser();
    for n in 0..100 {
        assert_eq!(s.add_page_point(&format!("P{n}"), f64::from(n), 5.0), "");
    }
    assert_eq!(
        s.add_page_point("one more", 1.0, 1.0),
        "100 points at most."
    );
    assert!(
        !s.store_page_point(1.0, 1.0),
        "Store position is refused too"
    );
    assert_eq!(
        view(&s)["pagePoints"]["points"].as_array().unwrap().len(),
        100
    );
}

#[test]
fn c9_a_name_has_one_to_64_characters() {
    let (mut s, _) = laser();
    assert_ne!(s.add_page_point("", 1.0, 1.0), "");
    assert_ne!(s.add_page_point(&"n".repeat(65), 1.0, 1.0), "");
    assert_eq!(s.add_page_point(&"n".repeat(64), 1.0, 1.0), "");
}

#[test]
fn c10_store_position_adds_the_head_position_as_point_n() {
    let (mut s, _) = laser();
    assert!(s.store_page_point(100.0, 50.0));
    assert!(s.store_page_point(101.0, 51.0));
    let list = view(&s)["pagePoints"]["points"].clone();
    assert_eq!(list[0]["name"], "Point 1");
    assert_eq!(list[1]["name"], "Point 2");
    assert_eq!(
        (list[1]["x"].as_f64(), list[1]["y"].as_f64()),
        (Some(101.0), Some(51.0))
    );
    assert!(!s.store_page_point(f64::NAN, 0.0), "no position, no point");
}

// ---- Criterion 11, 12: Start = Stored point with the anchor ----

#[test]
fn c11_stored_point_is_offered_with_the_four_old_values_and_the_picker_marks_page_points() {
    let (mut s, _) = laser();
    let values = |s: &Session| -> Vec<String> {
        view(s)["start"]["options"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o["value"].as_str().unwrap().to_owned())
            .collect()
    };
    assert!(
        !values(&s).contains(&"stored_point".to_owned()),
        "nothing to pick yet"
    );
    assert_eq!(s.add_page_point("Jig", 50.0, 40.0), "");
    assert!(values(&s).contains(&"stored_point".to_owned()));
    let labels: Vec<String> = view(&s)["start"]["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["label"].as_str().unwrap().to_owned())
        .collect();
    assert!(labels.contains(&"Stored point".to_owned()), "{labels:?}");
    assert!(s.set_start("stored_point"));
    let pick = &view(&s)["start"]["point"];
    assert_eq!(pick["options"][0]["name"], "Jig");
    assert_eq!(pick["options"][0]["note"], "Page", "marked Page");
}

#[test]
fn c11_the_anchor_row_is_hidden_for_machine_origin_and_home_then_origin_and_none_is_pressed_by_default()
 {
    let (mut s, _) = laser();
    assert_eq!(s.add_page_point("Jig", 50.0, 40.0), "");
    for (value, shown) in [
        ("machine_origin", false),
        ("head_position", true),
        ("home_then_origin", false),
        ("stored_point", true),
    ] {
        assert!(s.set_start(value) || view(&s)["start"]["value"] == value);
        let anchor = &view(&s)["start"]["anchor"];
        assert_eq!(!anchor.is_null(), shown, "{value}: {anchor}");
        if shown {
            assert!(anchor["pressed"].is_null(), "{value}: no anchor pressed");
        }
    }
}

#[test]
fn c11_the_nine_positions_are_all_accepted_one_pressed_at_a_time() {
    let (mut s, _) = laser();
    assert_eq!(s.add_page_point("Jig", 50.0, 40.0), "");
    assert!(s.set_start("stored_point"));
    for name in [
        "top_left",
        "top_centre",
        "top_right",
        "left_middle",
        "centre",
        "right_middle",
        "bottom_left",
        "bottom_centre",
        "bottom_right",
    ] {
        assert!(
            s.set_anchor(name) || view(&s)["start"]["anchor"]["pressed"] == name,
            "{name}"
        );
        assert_eq!(view(&s)["start"]["anchor"]["pressed"], name);
    }
}

#[test]
fn c11_without_an_anchor_every_start_keeps_todays_job() {
    let (mut s, _) = laser();
    let before = job(&mut s).unwrap();
    assert_eq!(s.add_page_point("Jig", 50.0, 40.0), "");
    assert_eq!(
        job(&mut s).unwrap(),
        before,
        "a point alone changes nothing"
    );
    assert!(s.set_start("head_position"));
    assert!(s.set_start("machine_origin"));
    assert_eq!(job(&mut s).unwrap(), before);
}

#[test]
fn c12_the_job_is_shifted_so_the_anchor_of_its_box_sits_on_the_point_and_no_zero_is_written() {
    let (mut s, _) = laser();
    let base = job(&mut s).unwrap();
    // The job ends with the move home, which is no part of the job's box.
    let base = without_park(&base);
    let (bx, by) = (min(&coords(&base, 'X')), min(&coords(&base, 'Y')));
    assert_eq!(s.add_page_point("Jig", 50.0, 40.0), "");
    assert!(s.set_start("stored_point"));
    assert!(s.set_anchor("bottom_left"));
    let text = without_park(&job(&mut s).expect("the shifted job is inside the bed"));
    assert!(
        (min(&coords(&text, 'X')) - 50.0).abs() < 0.01,
        "left edge on the point"
    );
    assert!(
        (min(&coords(&text, 'Y')) - 40.0).abs() < 0.01,
        "bottom edge on the point"
    );
    // The shift is exact: every X moved by 50 - bx and every Y by 40 - by.
    let (shift_x, shift_y) = (50.0 - bx, 40.0 - by);
    let (a, b) = (coords(&base, 'X'), coords(&text, 'X'));
    assert_eq!(a.len(), b.len());
    for (u, v) in a.iter().zip(&b) {
        assert!((u + shift_x - v).abs() < 0.01, "{u} -> {v}");
    }
    let (a, b) = (coords(&base, 'Y'), coords(&text, 'Y'));
    for (u, v) in a.iter().zip(&b) {
        assert!((u + shift_y - v).abs() < 0.01, "{u} -> {v}");
    }
    for word in ["G10", "G92", "G54"] {
        assert!(!text.contains(word), "{word} must not be written");
    }
}

#[test]
fn c12_another_anchor_moves_another_corner_onto_the_point() {
    let (mut s, _) = laser();
    assert_eq!(s.add_page_point("Jig", 300.0, 350.0), "");
    assert!(s.set_start("stored_point"));
    assert!(s.set_anchor("top_right"));
    let text = job(&mut s).expect("inside the bed");
    let xs = coords(&text, 'X');
    let ys = coords(&text, 'Y');
    let max = |v: &[f64]| v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    assert!((max(&xs) - 300.0).abs() < 0.01, "right edge on the point");
    assert!((max(&ys) - 350.0).abs() < 0.01, "top edge on the point");
}

#[test]
fn c12_a_start_that_leaves_the_bed_blocks_the_output_with_the_overflow_message() {
    let (mut s, _) = laser();
    assert_eq!(s.add_page_point("Far", 350.0, 280.0), "");
    assert!(s.set_start("stored_point"));
    assert!(s.set_anchor("bottom_left"));
    let v = view(&s);
    assert_eq!(v["export"]["enabled"], false);
    let tip = v["export"]["tooltip"].as_str().unwrap();
    assert!(
        tip.contains("lie outside the 400") && tip.contains("mm bed by"),
        "{tip}"
    );
    assert!(job(&mut s).is_none(), "no job is written");
    assert!(
        v["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["severity"] == "block"),
        "{v}"
    );
}

#[test]
fn c11_a_deleted_point_leaves_the_pick_on_point_missing_and_blocks_the_output() {
    let (mut s, _) = laser();
    assert_eq!(s.add_page_point("Jig", 50.0, 40.0), "");
    assert!(s.set_start("stored_point"));
    assert!(s.delete_page_point(0));
    let v = view(&s);
    assert_eq!(v["start"]["value"], "stored_point", "no guessing");
    assert_eq!(v["start"]["point"]["missing"], true);
    assert_eq!(v["export"]["enabled"], false);
    assert!(job(&mut s).is_none());
    assert!(
        v["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["severity"] == "block"
                && c["text"]
                    .as_str()
                    .unwrap()
                    .contains("Start point is missing")),
        "{v}"
    );
}

// ---- Criterion 4 (session part): the frame follows, and says when it cannot ----

#[test]
fn c4_the_frame_follows_the_start_pick_and_the_anchor() {
    let (mut s, _) = laser();
    let before = frame(&s).unwrap();
    assert_eq!(s.add_page_point("Jig", 10.0, 300.0), "");
    assert!(s.set_start("stored_point"));
    assert!(s.set_anchor("top_left"));
    let moved = frame(&s).expect("inside the bed");
    assert_ne!(moved, before);
    assert!((min(&coords(&moved, 'X')) - 10.0).abs() < 0.01);
    assert!(s.set_anchor("top_right"));
    assert_ne!(frame(&s), Some(moved), "the anchor moves the frame again");
}

#[test]
fn c4_a_frame_that_leaves_the_work_area_is_not_planned_and_the_row_says_outside_the_work_area() {
    let (mut s, _) = laser();
    assert_eq!(s.add_page_point("Far", 350.0, 280.0), "");
    assert!(s.set_start("stored_point"));
    assert!(s.set_anchor("bottom_left"));
    assert!(frame(&s).is_none(), "no frame is sent for it");
    assert_eq!(view(&s)["frame"]["cause"], "Outside the work area");
    assert_eq!(view(&s)["frame"]["enabled"], false);
}

#[test]
fn c1_c2_the_frame_is_dark_at_zero_percent_for_both_shapes() {
    let (s, _) = laser();
    for shape in [FrameShape::Rectangle, FrameShape::RubberBand] {
        for powered in [false, true] {
            let text = String::from_utf8(s.frame_bytes_at(shape, powered).unwrap()).unwrap();
            assert!(text.contains("M5"), "{shape:?}");
            assert!(
                !text.contains("M3") && !text.contains("M4"),
                "{shape:?}: {text}"
            );
            for l in text.lines().filter(|l| l.starts_with("G1 ")) {
                assert!(l.ends_with("S0"), "{l}");
            }
        }
    }
}

// ---- Criterion 5, 6: Alt+Arrow ----

fn x_of_frame(s: &Session) -> f64 {
    min(&coords(&frame(s).unwrap(), 'X'))
}

#[test]
fn c5_alt_arrow_nudges_one_millimetre_and_ctrl_alt_arrow_a_tenth_while_the_frame_runs() {
    let (mut s, _) = laser();
    select_all(&mut s);
    s.set_frame_running(true);
    let x0 = x_of_frame(&s);
    assert!(matches!(
        key(&mut s, "ArrowRight", (false, true), false, 1000.0),
        KeyOutcome::Nudged { .. }
    ));
    assert!(
        (x_of_frame(&s) - (x0 + 1.0)).abs() < 1e-6,
        "1 mm: {x0} -> {}",
        x_of_frame(&s)
    );
    assert!(matches!(
        key(&mut s, "ArrowRight", (true, true), false, 5000.0),
        KeyOutcome::Nudged { .. }
    ));
    assert!(
        (x_of_frame(&s) - (x0 + 1.1)).abs() < 1e-6,
        "0.1 mm: {}",
        x_of_frame(&s)
    );
    assert!(matches!(
        key(&mut s, "ArrowLeft", (false, true), false, 9000.0),
        KeyOutcome::Nudged { .. }
    ));
    assert!((x_of_frame(&s) - (x0 + 0.1)).abs() < 1e-6);
}

#[test]
fn c5_each_press_is_one_undo_step_and_undo_restores_the_frame() {
    let (mut s, _) = laser();
    select_all(&mut s);
    s.set_frame_running(true);
    let x0 = x_of_frame(&s);
    key(&mut s, "ArrowRight", (false, true), false, 1000.0);
    key(&mut s, "ArrowRight", (false, true), false, 5000.0);
    key(&mut s, "ArrowRight", (true, true), false, 9000.0);
    assert_eq!(s.undo_len(), 3, "one step per press");
    assert!(s.undo().changed);
    assert!((x_of_frame(&s) - (x0 + 2.0)).abs() < 1e-6);
    assert!(s.undo().changed && s.undo().changed);
    assert!((x_of_frame(&s) - x0).abs() < 1e-6);
}

#[test]
fn c5_a_held_key_within_600_ms_is_one_step_and_after_it_a_new_one() {
    let (mut s, _) = laser();
    select_all(&mut s);
    s.set_frame_running(true);
    key(&mut s, "ArrowRight", (false, true), false, 1000.0);
    key(&mut s, "ArrowRight", (false, true), true, 1500.0);
    key(&mut s, "ArrowRight", (false, true), true, 2000.0);
    assert_eq!(s.undo_len(), 1, "repeats inside the window coalesce");
    key(&mut s, "ArrowRight", (false, true), true, 2700.0);
    assert_eq!(s.undo_len(), 2, "a gap of 700 ms opens a new step");
    assert_eq!(s.nudge_readout().unwrap().text, "\u{394} 1.0, 0.0 mm");
}

#[test]
fn c5_the_plain_arrows_keep_the_steps_of_0044_while_a_frame_runs() {
    let (mut s, _) = laser();
    select_all(&mut s);
    s.set_frame_running(true);
    key(&mut s, "ArrowRight", (false, false), false, 1000.0);
    assert_eq!(s.nudge_readout().unwrap().text, "\u{394} 1.0, 0.0 mm");
    s.key_down(KeyInput {
        key: "ArrowRight",
        shift: true,
        time_ms: 5000.0,
        ..KeyInput::default()
    });
    assert_eq!(s.nudge_readout().unwrap().text, "\u{394} 10.0, 0.0 mm");
}

#[test]
fn c6_with_no_frame_running_alt_arrow_does_nothing_and_is_not_consumed() {
    let (mut s, _) = laser();
    select_all(&mut s);
    let f = frame(&s);
    let steps = s.undo_len();
    for (name, mods) in [
        ("ArrowRight", (false, true)),
        ("ArrowLeft", (true, true)),
        ("ArrowUp", (false, true)),
        ("ArrowDown", (true, true)),
    ] {
        assert_eq!(
            key(&mut s, name, mods, false, 1000.0),
            KeyOutcome::Ignored,
            "{name}"
        );
    }
    assert_eq!((s.undo_len(), frame(&s)), (steps, f));
    s.set_frame_running(true);
    s.set_frame_running(false);
    assert_eq!(
        key(&mut s, "ArrowRight", (false, true), false, 9000.0),
        KeyOutcome::Ignored
    );
}

#[test]
fn c6_a_text_field_or_other_focus_keeps_its_own_alt_arrow() {
    let (mut s, _) = laser();
    select_all(&mut s);
    s.set_frame_running(true);
    let steps = s.undo_len();
    let outcome = s.key_down(KeyInput {
        key: "ArrowRight",
        alt: true,
        dom_blocked: true,
        time_ms: 1000.0,
        ..KeyInput::default()
    });
    assert_eq!(outcome, KeyOutcome::Ignored, "focus is in a field");
    assert_eq!(s.undo_len(), steps);
}

#[test]
fn c6_a_page_that_is_not_a_laser_page_ignores_a_running_frame() {
    let mut s = Session::new(5);
    s.set_frame_running(true);
    assert_eq!(
        key(&mut s, "ArrowRight", (false, true), false, 0.0),
        KeyOutcome::Ignored
    );
}

// ---- Criterion 13: crosses ----

#[test]
fn c13_the_crosses_are_hidden_by_default_and_the_eye_shows_each_with_its_name() {
    let (mut s, _) = laser();
    assert_eq!(s.add_page_point("A", 10.0, 20.0), "");
    assert_eq!(s.add_page_point("B", 200.0, 100.0), "");
    assert!(s.page_point_marks().is_empty(), "hidden by default");
    assert!(s.set_page_point_shown(1, true));
    let marks = s.page_point_marks();
    assert_eq!(marks.len(), 1);
    assert_eq!(marks[0].name, "B");
    assert!(s.set_page_point_shown(0, true));
    let marks = s.page_point_marks();
    assert_eq!(marks.len(), 2);
    assert!(marks[1].at.0 > marks[0].at.0, "B is right of A");
    assert!(
        marks[1].at.1 < marks[0].at.1,
        "B (y 100) is above A (y 20) on screen"
    );
    assert!(s.set_page_point_shown(1, false));
    assert_eq!(s.page_point_marks().len(), 1);
}

// ---- Criterion 14: Use as reference point ----

fn job_pin(s: &mut Session, x: f64, y: f64) -> curvyo_document_core::NodeId {
    let o = s.active_page().origin;
    assert!(s.arm_job_fixture("pin"));
    s.pointer_down(Point::new(o.x + x, o.y + y), false);
    s.pointer_up(Point::new(o.x + x, o.y + y), false, false);
    s.end_fixture_placement();
    s.selected_fixture().expect("the pin is selected")
}

#[test]
fn c14_a_job_pin_offers_the_button_and_adds_a_plain_copy_to_the_page_list() {
    let mut s = Session::new(1);
    s.resize_viewport(1200.0, 800.0);
    s.show_default_view();
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    s.set_tool(Tool::Select);
    let pin = job_pin(&mut s, 50.0, 60.0);
    let offers: Value = serde_json::from_str(&s.fixture_point_offers_json()).unwrap();
    assert_eq!(offers[pin.full_id()]["list"], "page", "{offers}");
    let said = s.use_fixture_as_reference_point(pin, 1);
    assert!(said.ends_with("added to the page points"), "{said}");
    let list = view(&s)["pagePoints"]["points"].clone();
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert!((list[0]["x"].as_f64().unwrap() - 50.0).abs() < 1e-6);
    // One undo step takes the point back.
    assert!(s.undo().changed);
    assert!(
        view(&s)["pagePoints"]["points"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn c14_no_button_on_a_screw_a_holder_or_a_cnc_page() {
    let mut s = Session::new(1);
    s.resize_viewport(1200.0, 800.0);
    s.show_default_view();
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    s.set_tool(Tool::Select);
    let o = s.active_page().origin;
    for kind in ["screw", "holder"] {
        assert!(s.arm_job_fixture(kind));
        s.pointer_down(Point::new(o.x + 40.0, o.y + 40.0), false);
        s.pointer_up(Point::new(o.x + 40.0, o.y + 40.0), false, false);
        s.end_fixture_placement();
        let id = s.selected_fixture().unwrap();
        let offers: Value = serde_json::from_str(&s.fixture_point_offers_json()).unwrap();
        assert!(offers.get(id.full_id()).is_none(), "{kind}: {offers}");
        assert_eq!(s.use_fixture_as_reference_point(id, 1), "");
    }
    let mut cnc = Session::new(2);
    cnc.add_page_of_kind("curvyo.cnc", None).unwrap();
    let offers: Value = serde_json::from_str(&cnc.fixture_point_offers_json()).unwrap();
    assert!(
        offers.as_object().is_some_and(serde_json::Map::is_empty),
        "{offers}"
    );
}

// ---- Criterion 15: save and reopen ----

#[test]
fn c15_points_start_choice_point_and_anchor_survive_save_and_reopen() {
    let (mut s, id) = laser();
    assert_eq!(s.add_page_point("A", 10.0, 20.0), "");
    assert_eq!(s.add_page_point("Jig", 200.0, 200.0), "");
    assert!(s.set_start("stored_point"));
    assert!(s.set_start_point(1));
    assert!(s.set_anchor("centre"));
    let bytes = s.pack("0140-tester").unwrap();
    let mut t = Session::open(9, &bytes).unwrap();
    t.resize_viewport(1600.0, 1000.0);
    t.load_machine_profiles_json("[]");
    assert!(t.activate_page(&id));
    t.load_materials(&[], None);
    let v = view(&t);
    assert_eq!(v["pagePoints"]["points"].as_array().unwrap().len(), 2);
    assert_eq!(v["pagePoints"]["points"][1]["name"], "Jig");
    assert_eq!(v["start"]["value"], "stored_point");
    assert_eq!(v["start"]["point"]["selected"], 1);
    assert_eq!(v["start"]["anchor"]["pressed"], "centre");
    assert_eq!(v["start"]["point"]["missing"], false);
}

#[test]
fn c15_a_file_without_points_opens_on_machine_origin_with_none() {
    let (s, _) = laser();
    let v = view(&s);
    assert_eq!(v["start"]["value"], "machine_origin");
    assert!(v["pagePoints"]["points"].as_array().unwrap().is_empty());
}

// ---- Criterion 16: no names leave the machine ----

#[test]
fn c16_the_frame_and_the_job_carry_no_point_name() {
    let (mut s, _) = laser();
    assert_eq!(s.add_page_point("Secret jig", 50.0, 40.0), "");
    assert!(s.set_start("stored_point"));
    assert!(s.set_anchor("bottom_left"));
    let frame = frame(&s).unwrap();
    let job = job(&mut s).unwrap();
    for text in [&frame, &job] {
        assert!(!text.contains("Secret"), "{text}");
        assert!(!text.contains("jig"), "{text}");
    }
    let packed = s.pack_for_save().unwrap();
    assert!(!packed.is_empty());
}
