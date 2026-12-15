//! `specs/3q0n` S16-C13: every probing cycle runs end to end against the virtual GRBL's scripted
//! workpiece. The session decides each leg, the lines are the connector's (`probe_line`), the
//! controller's answers go back as events, and the work zero found equals the script within
//! 0.01 mm. A scene with nothing to touch reproduces S16-C4: the leg ends, nothing continues.
#![cfg(not(target_arch = "wasm32"))]
#![allow(clippy::unwrap_used)]

use curvyo_connector_core::virtual_grbl::{GrblSettings, Scene, VirtualGrbl};
use curvyo_connector_core::{JogAxis, Millimetres, ProbeSign, probe_line};
use curvyo_editor_wasm::Session;
use serde_json::{Value, json};

const ID: &str = "mill";

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn settle(g: &mut VirtualGrbl) -> String {
    let mut out = String::new();
    for _ in 0..20_000 {
        out += &text(&g.advance(0.05));
        if !g.moving() && out.contains("ok") {
            break;
        }
    }
    out
}

fn machine(scene: Scene) -> VirtualGrbl {
    let mut g = VirtualGrbl::new(GrblSettings::default());
    g.take_output();
    g.set_probe_scene(scene);
    g
}

fn go(g: &mut VirtualGrbl, to: [f64; 3]) {
    g.receive(format!("G53 G0 X{:.3} Y{:.3} Z{:.3}\n", to[0], to[1], to[2]).as_bytes());
    settle(g);
}

/// What the host does with one `send` of the session: the line, the controller's answer as an
/// event.
fn run_leg(g: &mut VirtualGrbl, send: &Value) -> Value {
    let axis = match send["axis"].as_str().unwrap() {
        "X" => JogAxis::X,
        "Y" => JogAxis::Y,
        _ => JogAxis::Z,
    };
    let sign = if send["direction"] == "plus" {
        ProbeSign::Plus
    } else {
        ProbeSign::Minus
    };
    let line = probe_line(
        axis,
        sign,
        Millimetres(send["max_travel"].as_f64().unwrap()),
        send["feed"].as_f64().unwrap(),
    );
    g.receive(line.as_bytes());
    let out = settle(g);
    if out.contains("ALARM") {
        let text = out
            .lines()
            .find(|l| l.starts_with("ALARM"))
            .unwrap()
            .to_owned();
        return json!({"kind": "ended", "cause": "no_contact", "text": text});
    }
    let prb = out.lines().find(|l| l.starts_with("[PRB:")).unwrap();
    assert!(prb.ends_with(":1]"), "{prb}");
    let v: Vec<f64> = prb[5..prb.len() - 3]
        .split(',')
        .map(|n| n.parse().unwrap())
        .collect();
    g.receive(b"G90\n");
    settle(g);
    json!({"kind": "contact", "at": v})
}

/// Presses and answers until the cycle offers or fails; the last answer.
fn run_cycle(s: &mut Session, g: &mut VirtualGrbl) -> Value {
    let mut out: Value = serde_json::from_str(&s.machine_probe_press(ID)).unwrap();
    for _ in 0..60 {
        let event = if out["send"].is_object() {
            run_leg(g, &out["send"])
        } else if out["move"].is_object() {
            let to: Vec<f64> = out["move"]["to"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap())
                .collect();
            go(g, [to[0], to[1], to[2]]);
            json!({"kind": "moved", "at": g.position()})
        } else if !out["view"]["offer"].is_null()
            || !out["failure"].is_null()
            || out["refusal"].is_string()
        {
            return out;
        } else {
            // a leg done and the next one waits for its press
            let view: Value = serde_json::from_str(&s.machine_probe_view_json(ID)).unwrap();
            assert!(!view["running"].as_bool().unwrap());
            out = serde_json::from_str(&s.machine_probe_press(ID)).unwrap();
            continue;
        };
        out = serde_json::from_str(&s.machine_probe_event(ID, &event.to_string())).unwrap();
        if !out["failure"].is_null() {
            return out;
        }
    }
    panic!("the cycle did not end: {out}");
}

fn start(s: &mut Session, g: &VirtualGrbl, cycle: &Value, tip: Option<f64>) {
    let request = json!({
        "cycle": cycle, "tip_diameter": tip, "feed": 100.0, "plate": 15.0, "max_travel": 40.0,
        "head": g.position(), "work_offset": null, "state": "Idle",
    });
    let out: Value =
        serde_json::from_str(&s.machine_probe_start(ID, &request.to_string())).unwrap();
    assert_ne!(out["started"], false, "{out}");
}

fn zeros(out: &Value) -> Vec<(String, f64)> {
    out["view"]["offer"]["zeros"]
        .as_array()
        .unwrap_or_else(|| panic!("no offer: {out}"))
        .iter()
        .map(|z| {
            (
                z["axis"].as_str().unwrap().to_owned(),
                z["at"].as_f64().unwrap(),
            )
        })
        .collect()
}

fn near(got: f64, want: f64) {
    assert!((got - want).abs() < 0.01, "{got} vs {want}");
}

#[test]
fn s16_c13_edge_runs_end_to_end_against_a_scripted_wall() {
    // The wall's face is at machine X -12.5 with material at smaller X; the ball is 2 mm across.
    let mut g = machine(Scene::default().with_tip(1.0).with_edge(0, -12.5, false));
    let mut s = Session::new(16_100);
    start(
        &mut s,
        &g,
        &json!({"kind": "edge", "axis": "x", "sign": "minus"}),
        Some(2.0),
    );
    let out = run_cycle(&mut s, &mut g);
    let z = zeros(&out);
    assert_eq!(z[0].0, "X");
    near(z[0].1, -12.5);
}

#[test]
fn s16_c13_the_z_touch_runs_on_a_plate_and_on_the_stock_top() {
    for (on, want) in [("plate", -30.0 - 15.0), ("stock_top", -30.0)] {
        let mut g = machine(Scene::default().with_top(-30.0));
        let mut s = Session::new(16_101);
        start(&mut s, &g, &json!({"kind": "z", "on": on}), None);
        let out = run_cycle(&mut s, &mut g);
        let z = zeros(&out);
        assert_eq!(z[0].0, "Z");
        near(z[0].1, want);
    }
}

#[test]
fn s16_c13_the_corner_runs_both_edges_from_one_start() {
    let scene = Scene::default()
        .with_tip(1.0)
        .with_edge(0, -12.5, false)
        .with_edge(1, -9.0, false);
    let mut g = machine(scene);
    let mut s = Session::new(16_102);
    start(
        &mut s,
        &g,
        &json!({"kind": "corner", "x": "minus", "y": "minus"}),
        Some(2.0),
    );
    let out = run_cycle(&mut s, &mut g);
    let z = zeros(&out);
    near(z[0].1, -12.5);
    near(z[1].1, -9.0);
}

#[test]
fn s16_c13_the_centre_of_a_hole_is_found_with_its_diameter() {
    let scene = Scene::default()
        .with_tip(1.0)
        .with_hole(-10.0, -8.0, 6.0)
        .with_ceiling(10.0);
    let mut g = machine(scene);
    go(&mut g, [-10.3, -7.8, 0.0]);
    let mut s = Session::new(16_103);
    start(
        &mut s,
        &g,
        &json!({"kind": "centre", "diameter": 12.0, "inside": true}),
        Some(2.0),
    );
    let out = run_cycle(&mut s, &mut g);
    let z = zeros(&out);
    near(z[0].1, -10.0);
    near(z[1].1, -8.0);
    near(out["view"]["offer"]["diameter"].as_f64().unwrap(), 12.0);
}

#[test]
fn s16_c04_a_scene_with_nothing_to_touch_ends_the_cycle_and_offers_nothing() {
    let mut g = machine(Scene::default());
    let mut s = Session::new(16_104);
    start(
        &mut s,
        &g,
        &json!({"kind": "edge", "axis": "x", "sign": "minus"}),
        Some(2.0),
    );
    let out = run_cycle(&mut s, &mut g);
    assert_eq!(out["failure"]["line1"], "Probe did not touch.");
    assert!(
        out["failure"]["line2"]
            .as_str()
            .unwrap()
            .starts_with("ALARM:5")
    );
    assert!(out["view"]["offer"].is_null());
}
