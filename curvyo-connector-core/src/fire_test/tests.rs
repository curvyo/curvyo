use super::*;

const IDLE: StateFacts<'static> = StateFacts {
    idle: true,
    word: None,
    laser_unusable: false,
};

fn wire() -> WireFacts<'static> {
    WireFacts {
        status_age: Some(Duration::from_millis(200)),
        state: "Idle",
        pins: "",
        laser_mode: Some(true),
        s_max: Some(1000),
    }
}

#[test]
fn s12_c5_the_lines_are_g1_m3_dwell_and_m5_s0() {
    assert_eq!(
        fire_lines(500, 2_000),
        ["G1 M3 S500\n", "G4 P2.000\n", "M5 S0\n"].map(str::to_owned)
    );
    assert_eq!(fire_lines(1, 50)[1], "G4 P0.050\n");
}

#[test]
fn s12_c5_a_request_outside_the_bounds_is_refused() {
    for (s, ms) in [(0, 1_000), (10, 49), (10, 3_001), (10, 0)] {
        assert_eq!(fire_state_refusal(s, ms, &IDLE), Some(FireRefusal::Request));
    }
    assert_eq!(fire_state_refusal(10, 3_000, &IDLE), None);
    assert_eq!(fire_state_refusal(10, 50, &IDLE), None);
}

#[test]
fn s12_c7_not_idle_door_and_laser_mode_refuse() {
    let busy = StateFacts {
        idle: false,
        ..IDLE
    };
    assert_eq!(
        fire_state_refusal(10, 1_000, &busy),
        Some(FireRefusal::NotIdle)
    );
    let door = StateFacts {
        word: Some("Door"),
        ..IDLE
    };
    assert_eq!(
        fire_state_refusal(10, 1_000, &door),
        Some(FireRefusal::Door)
    );
    let off = StateFacts {
        laser_unusable: true,
        ..IDLE
    };
    assert_eq!(
        fire_state_refusal(10, 1_000, &off),
        Some(FireRefusal::LaserMode)
    );
}

#[test]
fn s12_c7_the_wire_refuses_a_stale_status_a_door_pin_and_s_above_the_maximum() {
    assert_eq!(fire_wire_refusal(1000, &wire()), None);
    let stale = WireFacts {
        status_age: Some(Duration::from_millis(2_001)),
        ..wire()
    };
    assert_eq!(
        fire_wire_refusal(10, &stale),
        Some(FireRefusal::NoRecentStatus)
    );
    let none = WireFacts {
        status_age: None,
        ..wire()
    };
    assert_eq!(
        fire_wire_refusal(10, &none),
        Some(FireRefusal::NoRecentStatus)
    );
    let pin = WireFacts {
        pins: "XD",
        ..wire()
    };
    assert_eq!(fire_wire_refusal(10, &pin), Some(FireRefusal::Door));
    let hold = WireFacts {
        state: "Hold",
        ..wire()
    };
    assert_eq!(fire_wire_refusal(10, &hold), Some(FireRefusal::NotIdle));
    let off = WireFacts {
        laser_mode: Some(false),
        ..wire()
    };
    assert_eq!(fire_wire_refusal(10, &off), Some(FireRefusal::LaserMode));
    assert_eq!(
        fire_wire_refusal(1001, &wire()),
        Some(FireRefusal::AboveMaximum)
    );
    let unknown = WireFacts {
        s_max: None,
        ..wire()
    };
    assert_eq!(
        fire_wire_refusal(10, &unknown),
        Some(FireRefusal::AboveMaximum)
    );
}
