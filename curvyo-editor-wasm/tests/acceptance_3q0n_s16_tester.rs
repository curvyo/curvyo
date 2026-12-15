//! Acceptance tests of `specs/3q0n` slice 16 at the session of `curvyo-editor-wasm` (the host's
//! JSON surface of the Probe section). The public API and the implementation's own tests were
//! read first, so these are not blind. Attacks: hostile requests, every end at every step, a
//! partial cycle never proposed, the keep-out on a later leg, Apply with asymmetric numbers.
#![cfg(not(target_arch = "wasm32"))]
#![allow(clippy::unwrap_used, clippy::float_cmp, clippy::too_many_lines)]

use curvyo_document_core::Point;
use curvyo_editor_wasm::Session;
use serde_json::{Value, json};

const ID: &str = "mill";

fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn request(cycle: &Value, tip: Option<f64>, head: [f64; 3]) -> Value {
    json!({
        "cycle": cycle, "tip_diameter": tip, "feed": 100.0, "plate": 15.0,
        "head": head, "work_offset": null, "state": "Idle",
    })
}

fn edge(axis: &str, sign: &str) -> Value {
    json!({"kind": "edge", "axis": axis, "sign": sign})
}

fn start(s: &mut Session, req: &Value) -> Value {
    parse(&s.machine_probe_start(ID, &req.to_string()))
}

fn event(s: &mut Session, e: &Value) -> Value {
    parse(&s.machine_probe_event(ID, &e.to_string()))
}

fn press(s: &mut Session) -> Value {
    parse(&s.machine_probe_press(ID))
}

/// A whole edge cycle against a wall at `stop` (the ball centre), head moving along X.
fn run_edge(s: &mut Session, head: [f64; 3], stop: f64, minus: bool) -> Value {
    press(s);
    let slow_at = stop + if minus { 0.01 } else { -0.01 };
    let backoff = stop + if minus { 1.0 } else { -1.0 };
    let mut out = event(
        s,
        &json!({"kind": "contact", "at": [stop, head[1], head[2]]}),
    );
    assert!(out["move"].is_object());
    out = event(
        s,
        &json!({"kind": "moved", "at": [backoff, head[1], head[2]]}),
    );
    assert!(out["send"].is_object());
    out = event(
        s,
        &json!({"kind": "contact", "at": [slow_at, head[1], head[2]]}),
    );
    assert!(out["move"].is_object());
    event(
        s,
        &json!({"kind": "moved", "at": [backoff, head[1], head[2]]}),
    )
}

#[test]
fn s16_c02_hostile_requests_never_start_a_cycle_or_a_leg() {
    let mut s = Session::new(16_200);
    let head = [0.0, 0.0, -5.0];
    for patch in [
        json!({"max_travel": 0.0}),
        json!({"max_travel": -5.0}),
        json!({"feed": 0.0}),
        json!({"feed": -100.0}),
        json!({"tolerance": 0.0}),
        json!({"tolerance": -1.0}),
        json!({"tip_diameter": -3.0}),
    ] {
        let mut req = request(&edge("x", "plus"), Some(2.0), head);
        for (k, v) in patch.as_object().unwrap() {
            req[k] = v.clone();
        }
        let out = start(&mut s, &req);
        assert_eq!(out["started"], false, "{patch}: {out}");
        // nothing to press
        assert_eq!(press(&mut s), json!({}), "{patch}");
    }
    // not a number at all
    let bad = s.machine_probe_start(ID, "{\"cycle\":{\"kind\":\"edge\",\"axis\":\"z\",\"sign\":\"plus\"},\"feed\":1,\"head\":[0,0,0]}");
    assert!(
        parse(&bad)["error"].is_string() || parse(&bad)["started"] == false,
        "{bad}"
    );
    // a tip diameter is needed for X and Y and never guessed
    let out = start(&mut s, &request(&edge("x", "plus"), None, head));
    assert_eq!(out["started"], false);
}

#[test]
fn s16_c02_a_leg_the_connector_would_refuse_is_not_handed_out() {
    // The connector's bounds are 1..=500 mm and 1..=2000 mm/min (`probe_request_refusal`). A
    // leg beyond them is a leg that dead-ends (Malformed) and leaves the cycle running.
    let mut s = Session::new(16_201);
    let mut req = request(&edge("x", "plus"), Some(2.0), [0.0, 0.0, -5.0]);
    req["max_travel"] = json!(600.0);
    req["feed"] = json!(5000.0);
    let started = start(&mut s, &req);
    if started["started"] != false {
        let out = press(&mut s);
        let leg = &out["send"];
        assert!(
            leg["max_travel"].as_f64().unwrap() <= 500.0 && leg["feed"].as_f64().unwrap() <= 2000.0,
            "the session hands out a leg the connector refuses: {leg}"
        );
    }
}

#[test]
fn s16_c06_the_first_leg_is_the_configured_feed_and_the_slow_touch_a_fifth() {
    let mut s = Session::new(16_202);
    start(
        &mut s,
        &request(&edge("y", "minus"), Some(3.0), [4.0, 7.0, -2.0]),
    );
    let out = press(&mut s);
    assert_eq!(out["send"]["axis"], "Y");
    assert_eq!(out["send"]["direction"], "minus");
    assert_eq!(out["send"]["feed"], 100.0);
    assert!(out["send"]["max_travel"].as_f64().unwrap() <= 20.0 + 1e-9);
    // a second press while the leg runs sends nothing more
    let again = press(&mut s);
    assert!(
        again["send"].is_null() && again["move"].is_null(),
        "{again}"
    );
    let back = event(&mut s, &json!({"kind": "contact", "at": [4.0, -3.0, -2.0]}));
    // the back-off is 1 mm away from the wall, along Y only
    let to = back["move"]["to"].as_array().unwrap();
    assert_eq!(
        (
            to[0].as_f64().unwrap(),
            to[1].as_f64().unwrap(),
            to[2].as_f64().unwrap()
        ),
        (4.0, -2.0, -2.0)
    );
    // a press while the back-off runs sends nothing either
    let again = press(&mut s);
    assert!(
        again["send"].is_null() && again["move"].is_null(),
        "{again}"
    );
    let slow = event(&mut s, &json!({"kind": "moved", "at": [4.0, -2.0, -2.0]}));
    assert_eq!(slow["send"]["feed"], 20.0);
    assert!(slow["send"]["max_travel"].as_f64().unwrap() <= 2.0 + 1e-9);
}

#[test]
fn s16_c04_c11_every_end_at_every_step_gives_a_failure_no_proposal_and_nothing_more() {
    let causes = [
        ("no_contact", "ALARM:5"),
        ("no_contact", "ALARM:4"),
        ("no_contact", "error:22"),
        ("closed", ""),
        ("stopped", ""),
        ("alarm", "Hold"),
        ("lost", ""),
        ("door", ""),
    ];
    let head = [0.0, 0.0, -5.0];
    for steps in 0..5 {
        for (cause, text) in causes {
            let mut s = Session::new(16_203);
            start(&mut s, &request(&edge("x", "minus"), Some(2.0), head));
            let mut out = press(&mut s);
            if steps >= 1 {
                out = event(
                    &mut s,
                    &json!({"kind": "contact", "at": [-12.5, 0.0, -5.0]}),
                );
            }
            if steps >= 2 {
                out = event(&mut s, &json!({"kind": "moved", "at": [-11.5, 0.0, -5.0]}));
            }
            if steps >= 3 {
                out = event(
                    &mut s,
                    &json!({"kind": "contact", "at": [-12.5, 0.0, -5.0]}),
                );
            }
            if steps >= 4 {
                out = event(&mut s, &json!({"kind": "moved", "at": [-11.5, 0.0, -5.0]}));
                // that finished the cycle with an offer: ending it now must not undo or fail it
                assert!(!out["view"]["offer"].is_null(), "{out}");
                continue;
            }
            let _ = out;
            let ended = event(
                &mut s,
                &json!({"kind": "ended", "cause": cause, "text": text}),
            );
            assert!(!ended["failure"].is_null(), "{steps} {cause}: {ended}");
            assert!(ended["send"].is_null() && ended["move"].is_null());
            assert!(ended["view"]["offer"].is_null());
            assert_eq!(ended["view"]["running"], false);
            // nothing continues by itself, and nothing can be proposed or applied
            for e in [
                json!({"kind": "contact", "at": [-12.5, 0.0, -5.0]}),
                json!({"kind": "moved", "at": [0.0, 0.0, -5.0]}),
            ] {
                assert_eq!(event(&mut s, &e), json!({}), "{steps} {cause}");
            }
            assert_eq!(press(&mut s), json!({}), "{steps} {cause}");
            let p = s.machine_probe_proposal_json(
                ID,
                &json!({"axis": "x", "key": "G54", "old": 0.0, "head": [0.0, 0.0, -5.0], "apply": true, "state": "Idle", "now_ms": 1.0}).to_string(),
            );
            assert_eq!(
                parse(&p),
                json!({}),
                "{steps} {cause}: a failed cycle proposed {p}"
            );
        }
    }
}

#[test]
fn s16_c08_apply_with_asymmetric_numbers_and_never_before_the_cycle_ends() {
    let mut s = Session::new(16_204);
    // tip 4: radius 2; X minus wall: ball centre at -12.5, surface at -14.5
    start(
        &mut s,
        &request(&edge("x", "minus"), Some(4.0), [0.0, 0.0, -5.0]),
    );
    // before the end: no proposal
    assert_eq!(
        parse(&s.machine_probe_proposal_json(ID, &json!({"axis": "x", "key": "G55", "old": 3.0, "head": [-5.0, 0.0, -5.0], "apply": true, "state": "Idle", "now_ms": 1.0}).to_string())),
        json!({})
    );
    let out = run_edge(&mut s, [0.0, 0.0, -5.0], -12.5, true);
    let zero = out["view"]["offer"]["zeros"][0]["at"].as_f64().unwrap();
    assert!((zero - -14.49).abs() < 0.011, "{out}");
    // Slice 14 (S14-C3) supersedes the single run: 17 mm is above 2 mm, so a second run of the
    // same cycle has to agree before an Apply.
    start(
        &mut s,
        &request(&edge("x", "minus"), Some(4.0), [0.0, 0.0, -5.0]),
    );
    let _ = run_edge(&mut s, [0.0, 0.0, -5.0], -12.5, true);
    let prop = parse(&s.machine_probe_proposal_json(
        ID,
        &json!({"axis": "x", "key": "G55", "old": 3.0, "head": [-5.0, 0.0, -5.0], "apply": true, "state": "Idle", "now_ms": 1.0}).to_string(),
    ));
    // the proposal: old, new, accuracy = the repeatability, never stored
    assert_eq!(prop["proposal"]["old"], 3.0);
    assert!(
        (prop["proposal"]["new"].as_f64().unwrap() - zero).abs() < 1e-9,
        "{prop}"
    );
    assert_eq!(prop["proposal"]["accuracy"], 0.05);
    // exactly one SetPoint for the system asked, one axis only, value = head - zero
    let sp = serde_json::to_string(&prop["set_point"]).unwrap();
    assert!(sp.contains("G55"), "{sp}");
    assert!(sp.contains(['x', 'X']), "{sp}");
    let want = -5.0 - zero;
    assert!(
        sp.contains(&format!("{want:.2}"))
            || sp.contains(&format!("{want:.3}"))
            || sp.contains(&format!("{}", (want * 1e6).round() / 1e6)),
        "value {want} not in {sp}"
    );
    assert!(!sp.contains("\"y\":") || sp.contains("\"y\":null"), "{sp}");
    // asking without apply writes nothing
    let no_apply = parse(&s.machine_probe_proposal_json(
        ID,
        &json!({"axis": "x", "key": "G55", "old": 3.0, "head": [-5.0, 0.0, -5.0]}).to_string(),
    ));
    assert!(no_apply["set_point"].is_null());
    // an axis the cycle did not measure offers nothing
    assert_eq!(
        parse(&s.machine_probe_proposal_json(ID, &json!({"axis": "y", "key": "G55", "old": 0.0, "head": [0.0, 0.0, 0.0], "apply": true, "state": "Idle", "now_ms": 1.0}).to_string())),
        json!({})
    );
}

#[test]
fn s16_c09_a_centre_after_two_of_four_contacts_has_no_proposal() {
    let mut s = Session::new(16_205);
    let centre = json!({"kind": "centre", "diameter": 10.0, "inside": true});
    start(&mut s, &request(&centre, Some(2.0), [0.0, 0.0, -5.0]));
    press(&mut s);
    let _ = event(&mut s, &json!({"kind": "contact", "at": [4.0, 0.0, -5.0]}));
    let _ = event(&mut s, &json!({"kind": "moved", "at": [3.0, 0.0, -5.0]}));
    let _ = press(&mut s);
    let _ = event(&mut s, &json!({"kind": "contact", "at": [-4.0, 0.0, -5.0]}));
    let view = parse(&s.machine_probe_view_json(ID));
    assert!(view["offer"].is_null(), "{view}");
    for axis in ["x", "y"] {
        let p = s.machine_probe_proposal_json(ID, &json!({"axis": axis, "key": "G54", "old": 0.0, "head": [0.0, 0.0, -5.0], "apply": true, "state": "Idle", "now_ms": 1.0}).to_string());
        assert_eq!(parse(&p), json!({}), "{axis}");
    }
    // a boss and a too-large hole are refused with nothing started
    let boss = start(
        &mut s,
        &request(
            &json!({"kind": "centre", "diameter": 10.0, "inside": false}),
            Some(2.0),
            [0.0, 0.0, 0.0],
        ),
    );
    assert_eq!(boss["started"], false);
    let big = start(
        &mut s,
        &request(
            &json!({"kind": "centre", "diameter": 25.0, "inside": true}),
            Some(2.0),
            [0.0, 0.0, 0.0],
        ),
    );
    assert_eq!(big["started"], false);
    assert!(big["refusal"].as_str().unwrap().contains("25.000"), "{big}");
}

#[test]
fn s16_c10_a_later_leg_over_a_fixture_is_refused_naming_it_and_sends_nothing() {
    let mut s = Session::new(16_206);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind("curvyo.cnc", None).unwrap();
    let o = s.active_page().origin;
    assert!(s.arm_job_fixture("clamp"));
    s.pointer_down(Point::new(o.x + 80.0, o.y + 51.6), false);
    s.pointer_up(Point::new(o.x + 80.0, o.y + 51.6), false, false);
    s.end_fixture_placement();
    // find a start from which the corner's Y leg (third press) runs into the clamp while its X leg
    // (first press) is clear: sweep the table
    let corner = json!({"kind": "corner", "x": "minus", "y": "plus"});
    let mut found = None;
    for ix in 0..60 {
        for iy in 0..60 {
            let head = [f64::from(ix) * 6.0, f64::from(iy) * 6.0, -5.0];
            let mut req = request(&corner, Some(2.0), head);
            req["work_offset"] = json!([0.0, 0.0, 0.0]);
            if start(&mut s, &req)["started"] == false {
                continue;
            }
            let first = press(&mut s);
            if first["refusal"].is_string() {
                continue;
            }
            // X leg: contact 5 mm away, slow touch, back to start, then the Y press
            let h = head;
            event(
                &mut s,
                &json!({"kind": "contact", "at": [h[0] - 5.0, h[1], h[2]]}),
            );
            event(
                &mut s,
                &json!({"kind": "moved", "at": [h[0] - 4.0, h[1], h[2]]}),
            );
            event(
                &mut s,
                &json!({"kind": "contact", "at": [h[0] - 5.0, h[1], h[2]]}),
            );
            event(
                &mut s,
                &json!({"kind": "moved", "at": [h[0] - 4.0, h[1], h[2]]}),
            );
            let back = press(&mut s);
            if back["refusal"].is_string() {
                continue;
            }
            event(&mut s, &json!({"kind": "moved", "at": [h[0], h[1], h[2]]}));
            let y = press(&mut s);
            if let Some(text) = y["refusal"].as_str() {
                assert!(text.contains("would cross"), "{text}");
                assert!(y["send"].is_null() && y["move"].is_null(), "{y}");
                found = Some((head, text.to_owned()));
                break;
            }
        }
        if found.is_some() {
            break;
        }
    }
    let (head, text) =
        found.unwrap_or_else(|| panic!("no start found whose Y leg crosses the clamp"));
    eprintln!("refused at {head:?}: {text}");
    // the same leg without a known work offset is not checked and goes out: the maker is told
    // only if the host shows the "Fixtures not checked" row (frontend; see the report)
    let mut req = request(&corner, Some(2.0), head);
    req["work_offset"] = Value::Null;
    start(&mut s, &req);
    assert_eq!(press(&mut s)["send"]["type"], "Probe");
}

#[test]
fn s16_c07_the_z_touch_in_the_session_is_the_contact_minus_the_plate_or_none() {
    for (on, want) in [("plate", -31.5 - 15.0), ("stock_top", -31.5)] {
        let mut s = Session::new(16_207);
        let mut req = request(&json!({"kind": "z", "on": on}), None, [1.0, 2.0, -20.0]);
        req["max_travel"] = json!(30.0);
        start(&mut s, &req);
        let sent = press(&mut s);
        assert_eq!(sent["send"]["axis"], "Z");
        assert_eq!(sent["send"]["direction"], "minus");
        event(&mut s, &json!({"kind": "contact", "at": [1.0, 2.0, -31.5]}));
        event(&mut s, &json!({"kind": "moved", "at": [1.0, 2.0, -30.5]}));
        event(&mut s, &json!({"kind": "contact", "at": [1.0, 2.0, -31.5]}));
        event(&mut s, &json!({"kind": "moved", "at": [1.0, 2.0, -30.5]}));
        // the cycle's last leg: back up 2 mm, only Z
        let up = press(&mut s);
        let to = up["move"]["to"].as_array().unwrap();
        assert_eq!(
            (to[0].as_f64().unwrap(), to[1].as_f64().unwrap()),
            (1.0, 2.0),
            "{up}"
        );
        let end = event(&mut s, &json!({"kind": "moved", "at": [1.0, 2.0, -28.5]}));
        let z = end["view"]["offer"]["zeros"][0]["at"].as_f64().unwrap();
        assert!((z - want).abs() < 1e-9, "{on}: {z} vs {want}");
    }
}

#[test]
fn s16_c11_a_second_press_while_a_leg_runs_leaves_the_view_running() {
    let mut s = Session::new(16_208);
    start(
        &mut s,
        &request(&edge("x", "plus"), Some(2.0), [0.0, 0.0, -5.0]),
    );
    let first = press(&mut s);
    assert_eq!(first["view"]["running"], true);
    let again = press(&mut s);
    assert!(again["send"].is_null());
    let view = parse(&s.machine_probe_view_json(ID));
    assert_eq!(
        view["running"], true,
        "a leg is in flight but the view says it is not: {view}"
    );
}
