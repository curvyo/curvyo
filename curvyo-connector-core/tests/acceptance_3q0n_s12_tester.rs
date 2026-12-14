#![allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::too_many_lines,
    clippy::doc_markdown,
    missing_docs
)]
//! Acceptance tests of spec `3q0n` slice 12 (S12-C5 to C8, C12) for the fire rule, written from the
//! specification and ADR p4a3 before the implementation's tests were read (playbook: tester).
//! The attack: no request is let through that is outside the bounds, no state but a calm `Idle`
//! with a fresh status fires, the lines always end with `M5 S0`, and a member never fires.

use std::time::Duration;

use curvyo_connector_core::{
    ErrorCode, FireRefusal, MAX_DWELL_MS, Message, Role, StateFacts, WireFacts, fire_lines,
    fire_state_refusal, fire_wire_refusal,
};
use curvyo_connector_core::{Mode, admit};

fn calm() -> StateFacts<'static> {
    StateFacts {
        idle: true,
        word: None,
        laser_unusable: false,
    }
}

fn wire<'a>() -> WireFacts<'a> {
    WireFacts {
        status_age: Some(Duration::from_millis(500)),
        state: "Idle",
        pins: "",
        laser_mode: Some(true),
        s_max: Some(1000),
    }
}

#[test]
fn s12_c05_the_bounds_are_two_to_three_seconds_default_maximum() {
    assert_eq!(MAX_DWELL_MS, 3_000);
    assert_eq!(fire_state_refusal(500, 2_000, &calm()), None);
    assert_eq!(fire_state_refusal(500, 3_000, &calm()), None);
}

#[test]
fn s12_c05_s_zero_and_dwells_outside_the_bounds_are_refused() {
    for (s, d) in [
        (0, 1000),
        (1, 0),
        (1, 3_001),
        (1, u32::MAX),
        (u32::MAX, 0),
        (0, 0),
    ] {
        assert_eq!(
            fire_state_refusal(s, d, &calm()),
            Some(FireRefusal::Request),
            "{s} {d}"
        );
    }
}

#[test]
fn s12_c07_only_a_calm_idle_fires() {
    let mut f = calm();
    f.idle = false;
    assert!(fire_state_refusal(500, 1000, &f).is_some());
    for word in [
        "Door", "Hold", "Check", "Sleep", "Alarm", "Run", "Jog", "Home", "???",
    ] {
        let mut f = calm();
        f.word = Some(word);
        assert!(
            fire_state_refusal(500, 1000, &f).is_some(),
            "controller word {word}"
        );
    }
    let mut f = calm();
    f.laser_unusable = true;
    assert_eq!(
        fire_state_refusal(500, 1000, &f),
        Some(FireRefusal::LaserMode)
    );
}

#[test]
fn s12_c07_the_wire_rule_needs_a_fresh_status_with_idle_no_door_laser_mode_and_s_within_30() {
    assert_eq!(fire_wire_refusal(1000, &wire()), None);
    // age: exactly 2 s is fresh, anything later or none is refused
    let mut w = wire();
    w.status_age = Some(Duration::from_secs(2));
    assert_eq!(fire_wire_refusal(10, &w), None);
    w.status_age = Some(Duration::from_millis(2_001));
    assert_eq!(fire_wire_refusal(10, &w), Some(FireRefusal::NoRecentStatus));
    w.status_age = None;
    assert_eq!(fire_wire_refusal(10, &w), Some(FireRefusal::NoRecentStatus));
    for state in [
        "Door", "Hold", "Hold:0", "Hold:1", "Alarm", "Run", "Jog", "Home", "Check", "Sleep", "",
    ] {
        let mut w = wire();
        w.state = state;
        assert!(fire_wire_refusal(10, &w).is_some(), "state {state:?}");
    }
    for pins in ["D", "XD", "PD", "XYZPDHRS"] {
        let mut w = wire();
        w.pins = pins;
        assert_eq!(fire_wire_refusal(10, &w), Some(FireRefusal::Door), "{pins}");
    }
    let mut w = wire();
    w.laser_mode = Some(false);
    assert_eq!(fire_wire_refusal(10, &w), Some(FireRefusal::LaserMode));
    w.laser_mode = None;
    assert_eq!(fire_wire_refusal(10, &w), Some(FireRefusal::LaserMode));
    let mut w = wire();
    w.s_max = None;
    assert!(fire_wire_refusal(10, &w).is_some());
    let w = wire();
    assert_eq!(fire_wire_refusal(1001, &w), Some(FireRefusal::AboveMaximum));
    assert_eq!(
        fire_wire_refusal(u32::MAX, &w),
        Some(FireRefusal::AboveMaximum)
    );
}

#[test]
fn s12_c02_the_lines_end_with_m5_s0_and_carry_the_s_as_given() {
    for (s, d) in [(1_u32, 50_u32), (1000, 3000), (255, 1999), (12, 1000)] {
        let lines = fire_lines(s, d);
        assert!(lines[0].contains(&format!("S{s}")), "{lines:?}");
        assert_eq!(lines[2], "M5 S0\n");
        assert!(lines.iter().all(|l| l.ends_with('\n') && l.is_ascii()));
        // one dwell line, in seconds with a decimal point, never a `P` in milliseconds
        let secs: f64 = lines[1]
            .trim()
            .strip_prefix("G4 P")
            .unwrap()
            .parse()
            .unwrap();
        assert!((secs - f64::from(d) / 1000.0).abs() < 1e-9, "{lines:?}");
        // no laser line besides the first
        assert_eq!(
            lines
                .iter()
                .filter(|l| l.contains("M3") || l.contains("M4"))
                .count(),
            1
        );
    }
}

#[test]
fn s12_c12_a_member_gets_owner_required_and_an_owner_is_admitted() {
    let m = Message::FireTest {
        s: 500,
        dwell_ms: 500,
    };
    assert_eq!(
        admit(Mode::Configured, Some(Role::Member), &m),
        Err(ErrorCode::OwnerRequired)
    );
    assert_eq!(admit(Mode::Configured, Some(Role::Owner), &m), Ok(()));
    assert!(admit(Mode::Configured, None, &m).is_err());
    assert!(admit(Mode::Maintenance { window_open: true }, None, &m).is_err());
}
