//! `specs/3q0n` slice 16 at the session (S16-C1, C6 to C11): the cycle through the host's
//! messages, the keep-out refusal, the failure words and the proposal with its one `SetPoint`.
#![allow(clippy::unwrap_used)]

use curvyo_document_core::Point;
use serde_json::{Value, json};

use super::super::Session;

const ID: &str = "mill";

fn request(cycle: &Value, tip: Option<f64>) -> String {
    json!({
        "cycle": cycle, "tip_diameter": tip, "feed": 100.0, "plate": 15.0,
        "head": [0.0, 0.0, -5.0], "work_offset": null, "state": "Idle",
    })
    .to_string()
}

fn edge(axis: &str, sign: &str) -> Value {
    json!({"kind": "edge", "axis": axis, "sign": sign})
}

fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn event(s: &mut Session, e: &Value) -> Value {
    parse(&s.machine_probe_event(ID, &e.to_string()))
}

/// Runs a double touch: press, fast contact, back off, slow contact, back off.
fn touch(s: &mut Session, first: [f64; 3], second: [f64; 3]) -> Value {
    let sent = parse(&s.machine_probe_press(ID));
    assert_eq!(sent["send"]["type"], "Probe");
    let back = event(s, &json!({"kind": "contact", "at": first}));
    assert!(back["move"].is_object());
    let slow = event(s, &json!({"kind": "moved", "at": first}));
    assert_eq!(slow["send"]["feed"], 20.0);
    let end = event(s, &json!({"kind": "contact", "at": second}));
    assert!(end["move"].is_object());
    end
}

#[test]
fn s16_c01_the_plan_lists_the_legs_and_a_cycle_without_its_tip_is_refused() {
    let mut s = Session::new(16_001);
    let plan = parse(&s.machine_probe_plan_json(&request(&edge("x", "plus"), None)));
    assert_eq!(plan["refusal"], "Type the tip diameter");
    assert_eq!(plan["legs"][0]["label"], "Probe toward X+, twice");
    let z = parse(&s.machine_probe_plan_json(&request(&json!({"kind": "z", "on": "plate"}), None)));
    assert!(z["refusal"].is_null());
    assert_eq!(z["legs"].as_array().unwrap().len(), 2);
    let started = parse(&s.machine_probe_start(ID, &request(&edge("x", "plus"), None)));
    assert_eq!(started["started"], false);
    assert_eq!(started["refusal"], "Type the tip diameter");
}

#[test]
fn s16_c06_an_edge_cycle_runs_leg_by_leg_and_offers_the_contact_plus_the_radius() {
    let mut s = Session::new(16_002);
    s.machine_probe_start(ID, &request(&edge("x", "plus"), Some(2.0)));
    let first = parse(&s.machine_probe_press(ID));
    assert_eq!(first["send"]["axis"], "X");
    assert_eq!(first["send"]["direction"], "plus");
    assert_eq!(first["send"]["max_travel"], 20.0);
    assert_eq!(first["send"]["feed"], 100.0);
    event(
        &mut s,
        &json!({"kind": "contact", "at": [12.51, 0.0, -5.0]}),
    );
    event(&mut s, &json!({"kind": "moved", "at": [11.51, 0.0, -5.0]}));
    let back = event(&mut s, &json!({"kind": "contact", "at": [12.5, 0.0, -5.0]}));
    assert_eq!(back["move"]["to"], json!([11.5, 0.0, -5.0]));
    let done = event(&mut s, &json!({"kind": "moved", "at": [11.5, 0.0, -5.0]}));
    let zero = &done["view"]["offer"]["zeros"][0];
    assert_eq!(zero["axis"], "X");
    assert!((zero["at"].as_f64().unwrap() - 13.5).abs() < 1e-9);
    assert_eq!(done["view"]["legs"][0]["state"], "done");
}

#[test]
fn s16_c06_two_contacts_that_disagree_discard_the_result_with_both_numbers() {
    let mut s = Session::new(16_003);
    s.machine_probe_start(ID, &request(&edge("x", "plus"), Some(2.0)));
    s.machine_probe_press(ID);
    event(
        &mut s,
        &json!({"kind": "contact", "at": [12.512, 0.0, -5.0]}),
    );
    event(&mut s, &json!({"kind": "moved", "at": [11.512, 0.0, -5.0]}));
    let out = event(
        &mut s,
        &json!({"kind": "contact", "at": [12.392, 0.0, -5.0]}),
    );
    let line = out["failure"]["line1"].as_str().unwrap();
    assert!(
        line.contains("0.120") && line.contains("12.512") && line.contains("12.392"),
        "{line}"
    );
    assert!(out["view"]["offer"].is_null());
    let ask = json!({"axis": "x", "key": "G54", "old": 0.0, "head": [0.0, 0.0, 0.0], "apply": true, "state": "Idle", "now_ms": 1.0});
    assert_eq!(s.machine_probe_proposal_json(ID, &ask.to_string()), "{}");
}

#[test]
fn s16_c08_apply_writes_one_set_point_whose_value_puts_the_zero_on_the_contact() {
    // (axis, sign, wall for the ball's centre, radius, head after the retract)
    let cases = [
        ("x", "plus", 12.5, [11.5, 0.0, -5.0], 13.5),
        ("x", "minus", 12.5, [13.5, 0.0, -5.0], 11.5),
        ("y", "plus", -3.0, [0.0, -4.0, -5.0], -2.0),
        ("y", "minus", -3.0, [0.0, -2.0, -5.0], -4.0),
    ];
    for (axis, sign, wall, head, zero) in cases {
        let mut s = Session::new(16_004);
        let i = usize::from(axis == "y");
        let mut at = [0.0, 0.0, -5.0];
        at[i] = wall;
        // The change is far above 2 mm: the cycle runs a second time and agrees (S14-C3).
        for _ in 0..2 {
            s.machine_probe_start(ID, &request(&edge(axis, sign), Some(2.0)));
            touch(&mut s, at, at);
            event(&mut s, &json!({"kind": "moved", "at": head}));
        }
        let ask = json!({"axis": axis, "key": "G55", "old": -257.4, "head": head, "apply": true, "state": "Idle", "now_ms": 1.0});
        let out = parse(&s.machine_probe_proposal_json(ID, &ask.to_string()));
        assert!((out["proposal"]["new"].as_f64().unwrap() - zero).abs() < 1e-9);
        assert!(
            (out["proposal"]["difference"].as_f64().unwrap() - (zero + 257.4)).abs() < 1e-9,
            "{out}"
        );
        assert_eq!(out["proposal"]["accuracy"], 0.05);
        let set = &out["set_point"];
        assert_eq!(set["type"], "SetPoint");
        assert_eq!(set["key"], "G55");
        assert_eq!(set["how"]["do"], "active_values");
        let value = set["how"][axis].as_f64().unwrap();
        assert!(
            (value - (head[i] - zero)).abs() < 1e-9,
            "{axis} {sign}: {out}"
        );
    }
}

#[test]
fn s16_c08_nothing_is_proposed_or_written_before_the_cycle_ends() {
    let mut s = Session::new(16_005);
    s.machine_probe_start(ID, &request(&edge("x", "plus"), Some(2.0)));
    s.machine_probe_press(ID);
    let ask = json!({"axis": "x", "key": "G54", "old": 0.0, "head": [0.0, 0.0, 0.0], "apply": true, "state": "Idle", "now_ms": 1.0});
    assert_eq!(s.machine_probe_proposal_json(ID, &ask.to_string()), "{}");
}

#[test]
fn s16_c04_every_end_from_outside_gives_the_failure_block_and_nothing_continues() {
    let ends = [
        (
            json!({"kind": "ended", "cause": "no_contact", "text": "Probe fail (alarm 5)"}),
            "Probe did not touch.",
        ),
        (
            json!({"kind": "ended", "cause": "closed"}),
            "Probe is already closed.",
        ),
        (json!({"kind": "ended", "cause": "stopped"}), "Stopped"),
        (
            json!({"kind": "ended", "cause": "alarm", "text": "Hard limit"}),
            "Alarm: Hard limit",
        ),
        (json!({"kind": "ended", "cause": "lost"}), "Connection lost"),
        (json!({"kind": "ended", "cause": "door"}), "Door open"),
    ];
    for (e, line1) in ends {
        let mut s = Session::new(16_006);
        s.machine_probe_start(ID, &request(&edge("x", "plus"), Some(2.0)));
        s.machine_probe_press(ID);
        let out = event(&mut s, &e);
        assert_eq!(out["failure"]["line1"], line1);
        assert_eq!(
            out["failure"]["line3"],
            "Stopped at leg 1, X 0.000 Y 0.000 Z -5.000."
        );
        assert_eq!(out["view"]["legs"][0]["state"], "failed");
        // no further message follows
        assert_eq!(
            event(&mut s, &json!({"kind": "moved", "at": [0.0, 0.0, -5.0]})),
            json!({})
        );
        assert_eq!(parse(&s.machine_probe_press(ID)), json!({}));
        assert!(out["view"]["offer"].is_null());
    }
}

#[test]
fn s16_c07_the_z_touch_offers_the_contact_minus_the_plate() {
    let mut s = Session::new(16_007);
    s.machine_probe_start(ID, &request(&json!({"kind": "z", "on": "plate"}), None));
    touch(&mut s, [0.0, 0.0, -45.0], [0.0, 0.0, -45.0]);
    let up = event(&mut s, &json!({"kind": "moved", "at": [0.0, 0.0, -44.0]}));
    assert!(
        up["view"]["offer"].is_null(),
        "the lift leg is still to press"
    );
    let lift = parse(&s.machine_probe_press(ID));
    assert_eq!(lift["move"]["to"], json!([0.0, 0.0, -42.0]));
    let done = event(&mut s, &json!({"kind": "moved", "at": [0.0, 0.0, -42.0]}));
    let zero = done["view"]["offer"]["zeros"][0]["at"].as_f64().unwrap();
    assert!((zero - -60.0).abs() < 1e-9);
}

#[test]
fn s16_c09_a_hole_larger_than_the_max_travel_is_refused_with_the_number() {
    let mut s = Session::new(16_008);
    let c = json!({"kind": "centre", "diameter": 25.0});
    let out = parse(&s.machine_probe_start(ID, &request(&c, Some(2.0))));
    assert_eq!(
        out["refusal"],
        "\u{00d8} 25.000 mm is more than the max travel allows (20.000 mm)."
    );
}

#[test]
fn s16_c10_a_leg_over_a_fixture_is_refused_naming_it_and_nothing_is_sent() {
    let mut s = Session::new(16_009);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind("curvyo.cnc", None).unwrap();
    let o = s.active_page().origin;
    assert!(s.arm_job_fixture("clamp"));
    s.pointer_down(Point::new(o.x + 80.0, o.y + 51.6), false);
    s.pointer_up(Point::new(o.x + 80.0, o.y + 51.6), false, false);
    s.end_fixture_placement();
    let keep = s.cnc_keep_outs(&s.active_cnc().unwrap());
    let c = keep[0]
        .footprint
        .iter()
        .fold([0.0, 0.0], |a, p| [a[0] + p[0] / 4.0, a[1] + p[1] / 4.0]);
    // Work coordinates are machine coordinates here (work zero at machine zero): the probe starts
    // 15 mm left of the clamp's middle and goes 20 mm towards it.
    let mut req = parse(&request(&edge("x", "plus"), Some(2.0)));
    req["head"] = json!([c[0] - 15.0, c[1], -5.0]);
    req["work_offset"] = json!([0.0, 0.0, 0.0]);
    s.machine_probe_start(ID, &req.to_string());
    let out = parse(&s.machine_probe_press(ID));
    let text = out["refusal"].as_str().unwrap();
    assert!(
        text.starts_with("Leg 1 would cross ") && text.ends_with(" below its top."),
        "{text}"
    );
    assert!(out["send"].is_null() && out["move"].is_null());
    // without a work offset the leg is not checked and goes
    req["work_offset"] = Value::Null;
    s.machine_probe_start(ID, &req.to_string());
    assert_eq!(parse(&s.machine_probe_press(ID))["send"]["type"], "Probe");
}

#[test]
fn s16_c11_ending_the_cycle_drops_it_and_applies_nothing() {
    let mut s = Session::new(16_010);
    s.machine_probe_start(ID, &request(&edge("x", "plus"), Some(2.0)));
    s.machine_probe_press(ID);
    s.machine_probe_end(ID);
    assert_eq!(parse(&s.machine_probe_view_json(ID))["started"], false);
    assert_eq!(parse(&s.machine_probe_press(ID)), json!({}));
}

/// A CNC page with one clamp; its middle in work coordinates.
fn clamp_page(seed: u64) -> (Session, [f64; 2]) {
    let mut s = Session::new(seed);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind("curvyo.cnc", None).unwrap();
    let o = s.active_page().origin;
    assert!(s.arm_job_fixture("clamp"));
    s.pointer_down(Point::new(o.x + 80.0, o.y + 51.6), false);
    s.pointer_up(Point::new(o.x + 80.0, o.y + 51.6), false, false);
    s.end_fixture_placement();
    let keep = s.cnc_keep_outs(&s.active_cnc().unwrap());
    let c = keep[0]
        .footprint
        .iter()
        .fold([0.0, 0.0], |a, p| [a[0] + p[0] / 4.0, a[1] + p[1] / 4.0]);
    (s, c)
}

#[test]
fn s16_c10_a_slow_seek_after_an_event_into_a_fixture_ends_the_cycle_naming_it() {
    let (mut s, c) = clamp_page(16_011);
    let mut req = parse(&request(&edge("x", "plus"), Some(2.0)));
    req["head"] = json!([c[0] - 60.0, c[1], -5.0]);
    req["work_offset"] = json!([0.0, 0.0, 0.0]);
    s.machine_probe_start(ID, &req.to_string());
    assert_eq!(parse(&s.machine_probe_press(ID))["send"]["type"], "Probe");
    let back = event(
        &mut s,
        &json!({"kind": "contact", "at": [c[0] - 50.0, c[1], -5.0]}),
    );
    assert!(back["move"].is_object(), "the back-off is clear: {back}");
    // The head reports standing at the clamp (moved by hand meanwhile): the slow seek from
    // there runs inside its keep-out and is not handed out.
    let slow = event(&mut s, &json!({"kind": "moved", "at": [c[0], c[1], -5.0]}));
    let text = slow["refusal"].as_str().unwrap();
    assert!(
        text.starts_with("Leg 1 would cross ") && text.ends_with(" below its top."),
        "{text}"
    );
    assert!(slow["send"].is_null() && slow["move"].is_null(), "{slow}");
    assert_eq!(slow["view"]["started"], false, "the cycle is over");
    assert_eq!(parse(&s.machine_probe_press(ID)), json!({}));
}

#[test]
fn s16_c10_the_plan_says_fixtures_not_checked_only_with_fixtures_and_no_work_offset() {
    let (mut s, c) = clamp_page(16_012);
    let mut req = parse(&request(&edge("x", "plus"), Some(2.0)));
    req["head"] = json!([c[0] - 60.0, c[1], -5.0]);
    let plan = |s: &mut Session, req: &Value| parse(&s.machine_probe_plan_json(&req.to_string()));
    assert_eq!(plan(&mut s, &req)["fixtures_unchecked"], true);
    req["work_offset"] = json!([0.0, 0.0, 0.0]);
    assert_eq!(plan(&mut s, &req)["fixtures_unchecked"], false);
    let mut bare = Session::new(16_013);
    req["work_offset"] = Value::Null;
    assert_eq!(plan(&mut bare, &req)["fixtures_unchecked"], false);
}

#[test]
fn s16_c10_the_status_work_offset_is_the_work_zero_in_machine_coordinates_the_check_uses() {
    use curvyo_connector_core::Millimetres;
    let (mut s, c) = clamp_page(16_014);
    // The connector's `Status.work_offset` is GRBL's WCO: the work zero in machine coordinates
    // (WPos = MPos - WCO). The host passes the field through as the request's `work_offset`.
    let wco = [-100.0, -50.0, -20.0];
    let wire = serde_json::to_value(Some(wco.map(Millimetres))).unwrap();
    let head = [wco[0] + c[0] - 15.0, wco[1] + c[1], wco[2] - 5.0];
    let mut req = parse(&request(&edge("x", "plus"), Some(2.0)));
    req["head"] = json!(head);
    req["work_offset"] = wire;
    s.machine_probe_start(ID, &req.to_string());
    let out = parse(&s.machine_probe_press(ID));
    assert!(
        out["refusal"].as_str().unwrap().contains("would cross"),
        "{out}"
    );
    // The same machine position with the work zero read the other way round is clear.
    req["work_offset"] = json!([100.0, 50.0, 20.0]);
    s.machine_probe_start(ID, &req.to_string());
    assert_eq!(parse(&s.machine_probe_press(ID))["send"]["type"], "Probe");
}

#[test]
fn s16_safety_b_a_proposal_is_discarded_after_ten_minutes_and_apply_then_writes_nothing() {
    let mut s = Session::new(16_015);
    s.machine_probe_start(ID, &request(&edge("x", "plus"), Some(2.0)));
    touch(&mut s, [12.5, 0.0, -5.0], [12.5, 0.0, -5.0]);
    event(&mut s, &json!({"kind": "moved", "at": [11.5, 0.0, -5.0]}));
    let ask = |now: f64, apply: bool| {
        json!({"axis": "x", "key": "G54", "old": 0.0, "head": [11.5, 0.0, -5.0], "apply": apply, "now_ms": now, "state": "Idle"})
            .to_string()
    };
    let first = parse(&s.machine_probe_proposal_json(ID, &ask(1_000.0, false)));
    assert!(first["proposal"].is_object(), "{first}");
    let later = parse(&s.machine_probe_proposal_json(ID, &ask(600_999.0, false)));
    assert!(
        later["proposal"].is_object(),
        "just under ten minutes: {later}"
    );
    let gone = parse(&s.machine_probe_proposal_json(ID, &ask(601_000.0, true)));
    assert_eq!(gone["expired"], true);
    assert_eq!(gone["result"]["kind"], "empty");
    assert!(parse(&s.machine_probe_view_json(ID))["offer"].is_null());
    assert_eq!(
        s.machine_probe_proposal_json(ID, &ask(601_001.0, true)),
        "{}"
    );
}
