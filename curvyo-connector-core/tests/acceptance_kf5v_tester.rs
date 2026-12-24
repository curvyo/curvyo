//! Acceptance tests of `specs/kf5v-go-to-position` (Go to position), the pure legs written by the
//! tester from the criteria: typed work coordinates and one status in, the jog legs in machine
//! coordinates or the refusal in words out (`position_legs`, `Here`).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::too_many_lines,
    clippy::similar_names
)]

use curvyo_connector_core::{
    Feed, Here, JogAxis, Message, Millimetres, PositionError, SAME_PLACE, State, TravelBox,
    position_legs,
};

const FEED: Feed = Feed(1000.0);

/// Work (-20, -10, -60) is machine (-30, -20, -100): the work offset is (-10, -10, -40).
const WORK: [f64; 3] = [-20.0, -10.0, -60.0];
const MACHINE: [f64; 3] = [-30.0, -20.0, -100.0];

fn mm(v: f64) -> Millimetres {
    Millimetres(v)
}

fn triple(v: [f64; 3]) -> [Millimetres; 3] {
    v.map(Millimetres)
}

fn typed(x: Option<f64>, y: Option<f64>, z: Option<f64>) -> [Option<Millimetres>; 3] {
    [x.map(mm), y.map(mm), z.map(mm)]
}

/// A status with the readout `work`, the machine position `machine`, the detail and the flags given.
#[allow(clippy::too_many_arguments)]
fn status(
    state: State,
    work: Option<[f64; 3]>,
    machine: Option<[f64; 3]>,
    detail: Option<&str>,
    homed: bool,
    tool_change: Option<&str>,
) -> Message {
    Message::Status {
        state,
        job: None,
        position: work.map(triple),
        alarm: None,
        detail: detail.map(str::to_owned),
        pause_pending: false,
        requested_by: None,
        job_name: None,
        sent_by: None,
        homed,
        machine_position: machine.map(triple),
        work_offset: None,
        frame_id: None,
        target: None,
        tool_change: tool_change.map(str::to_owned),
        addon_failure: None,
        hook_armed: false,
        change: None,
        stopped_at: None,
        exit_after_job: false,
        stopped_by: None,
        wait: None,
    }
}

/// A head at work `WORK` on an idle, unhomed machine.
fn at_rest(state: State) -> Message {
    status(state, Some(WORK), Some(MACHINE), None, false, None)
}

fn here_of(message: &Message, homing_on: Option<bool>, travel: Option<TravelBox>) -> Here<'_> {
    Here::of_status(message, homing_on, travel).expect("a status")
}

fn idle_here() -> Message {
    at_rest(State::Idle)
}

fn travel() -> TravelBox {
    TravelBox::new([400.0, 300.0], [false, false]).with_z(80.0)
}

// ---------------------------------------------------------------------------------------------
// Criterion 2: only the typed axes move; nothing typed sends nothing.

#[test]
fn kf5v_c02_an_empty_axis_stays_where_it_is() {
    let m = idle_here();
    let here = here_of(&m, Some(false), None);
    let legs = position_legs(typed(None, Some(-5.0), None), &here, FEED).unwrap();
    assert_eq!(legs.len(), 1, "{legs:?}");
    assert_eq!(legs[0].x, None, "an empty X moved: {legs:?}");
    assert!(legs[0].y.is_some());
    assert_eq!(legs[0].z, None);
}

#[test]
fn kf5v_c02_all_fields_empty_is_refused_and_yields_no_legs() {
    let m = idle_here();
    let here = here_of(&m, Some(false), None);
    let r = position_legs(typed(None, None, None), &here, FEED);
    assert!(
        matches!(r, Err(PositionError::NothingTyped)),
        "all empty gave {r:?}"
    );
}

// ---------------------------------------------------------------------------------------------
// Criterion 3 and 5: work numbers become machine numbers with the work offset of the status.

#[test]
fn kf5v_c03_c05_a_typed_work_number_becomes_the_machine_number_with_the_offset() {
    let m = idle_here();
    let here = here_of(&m, Some(false), None);
    // Work X -5 with the offset -10 is machine X -15.
    let legs = position_legs(typed(Some(-5.0), None, None), &here, FEED).unwrap();
    assert_eq!(legs.len(), 1);
    assert_eq!(legs[0].x, Some(mm(-15.0)), "{legs:?}");
    // Without the conversion this would have been -5: the offset is not zero here.
    assert_ne!(legs[0].x, Some(mm(-5.0)));
}

#[test]
fn kf5v_c03_the_offset_is_taken_from_the_same_status_as_the_readout() {
    // A different head place: the same typed work number gives a different machine number.
    // The offset of this status is MACHINE - WORK = (-10, -10, -40), not the offset of the rig.
    let m = status(
        State::Idle,
        Some([0.0; 3]),
        Some([-10.0, -10.0, -40.0]),
        None,
        false,
        None,
    );
    let here = here_of(&m, Some(false), None);
    // Work X 5 gives machine X -5.
    let legs = position_legs(typed(Some(5.0), None, None), &here, FEED).unwrap();
    assert_eq!(legs[0].x, Some(mm(-5.0)), "{legs:?}");
}

// ---------------------------------------------------------------------------------------------
// Criterion 4: the order of the legs.

#[test]
fn kf5v_c04_z_up_is_the_first_leg_and_the_xy_leg_follows() {
    let m = idle_here();
    let here = here_of(&m, Some(false), None);
    // Z work -20 is above the head's Z -60: up.
    let legs = position_legs(typed(Some(-5.0), Some(-5.0), Some(-20.0)), &here, FEED).unwrap();
    assert_eq!(legs.len(), 2, "{legs:?}");
    assert!(legs[0].x.is_none() && legs[0].y.is_none() && legs[0].z.is_some());
    assert!(legs[1].x.is_some() && legs[1].y.is_some() && legs[1].z.is_none());
    // Machine Z is work -20 plus the offset -40.
    assert_eq!(legs[0].z, Some(mm(-60.0)));
}

#[test]
fn kf5v_c04_z_down_is_the_last_leg_and_the_xy_leg_comes_first() {
    let m = status(
        State::Idle,
        Some([-20.0, -10.0, -20.0]),
        Some([-30.0, -20.0, -60.0]),
        None,
        false,
        None,
    );
    let here = here_of(&m, Some(false), None);
    // Z work -60 is below the head's Z -20: down.
    let legs = position_legs(typed(Some(-5.0), Some(-5.0), Some(-60.0)), &here, FEED).unwrap();
    assert_eq!(legs.len(), 2, "{legs:?}");
    assert!(legs[0].x.is_some() && legs[0].y.is_some() && legs[0].z.is_none());
    assert!(legs[1].x.is_none() && legs[1].y.is_none() && legs[1].z.is_some());
    assert_eq!(legs[1].z, Some(mm(-100.0)));
}

#[test]
fn kf5v_c04_only_z_or_only_xy_is_one_leg() {
    let m = idle_here();
    let here = here_of(&m, Some(false), None);
    let z_only = position_legs(typed(None, None, Some(-20.0)), &here, FEED).unwrap();
    assert_eq!(z_only.len(), 1);
    assert!(z_only[0].x.is_none() && z_only[0].y.is_none() && z_only[0].z.is_some());
    let xy_only = position_legs(typed(Some(-5.0), Some(-5.0), None), &here, FEED).unwrap();
    assert_eq!(xy_only.len(), 1);
    assert!(xy_only[0].z.is_none(), "XY only moved Z: {xy_only:?}");
}

#[test]
fn kf5v_c04_xy_with_a_z_equal_to_the_current_z_is_one_xy_leg() {
    let m = idle_here();
    let here = here_of(&m, Some(false), None);
    // Within 0.01 mm of the head's work Z -60.
    let legs = position_legs(typed(Some(-5.0), Some(-5.0), Some(-60.004)), &here, FEED).unwrap();
    assert_eq!(legs.len(), 1, "{legs:?}");
    assert!(legs[0].z.is_none());
}

// ---------------------------------------------------------------------------------------------
// Criterion 2 edge: the target equal to the position sends nothing and is no error.

#[test]
fn kf5v_edge_a_target_equal_to_the_position_gives_no_legs_and_no_error() {
    let m = idle_here();
    let here = here_of(&m, Some(false), None);
    let legs = position_legs(
        typed(Some(WORK[0] + 0.005), Some(WORK[1]), Some(WORK[2] - 0.009)),
        &here,
        FEED,
    );
    assert!(matches!(&legs, Ok(v) if v.is_empty()), "{legs:?}");
    assert_eq!(SAME_PLACE, Millimetres(0.01));
}

// ---------------------------------------------------------------------------------------------
// Criterion 8: the states that refuse, with their words; the ones that accept.

#[test]
fn kf5v_c08_idle_ready_and_done_accept_the_go_to() {
    for state in [State::Idle, State::Ready] {
        let m = at_rest(state);
        let here = here_of(&m, Some(false), None);
        assert!(
            position_legs(typed(Some(-5.0), None, None), &here, FEED).is_ok(),
            "{state:?}"
        );
    }
}

#[test]
fn kf5v_c08_every_other_state_refuses_with_its_words_and_no_leg() {
    // Only "A job is running" and "Homing" are pinned words (the spec's examples); the other
    // states must give some cause in words, never an empty refusal.
    let cases: [(State, Option<&str>); 9] = [
        (State::Receiving, None),
        (State::Running, Some("A job is running")),
        (State::Homing, Some("Homing")),
        (State::Framing, None),
        (State::Focusing, None),
        (State::Pulsing, None),
        (State::Jogging, None),
        (State::NoController, None),
        (State::AwaitingLocalStart, None),
    ];
    for (state, pinned) in cases {
        let m = at_rest(state);
        let here = here_of(&m, Some(false), None);
        let r = position_legs(typed(Some(-5.0), None, None), &here, FEED);
        let Err(e) = r else {
            panic!("{state:?} accepted a go to: {r:?}");
        };
        assert!(!e.to_string().is_empty(), "{state:?}: no cause in words");
        if let Some(words) = pinned {
            assert!(e.to_string().contains(words), "{state:?}: {e}");
        }
    }
}

#[test]
fn kf5v_c08_alarm_and_the_controller_words_door_check_sleep_refuse() {
    let m = at_rest(State::Alarm);
    let here = here_of(&m, Some(false), None);
    let e = position_legs(typed(Some(-5.0), None, None), &here, FEED).unwrap_err();
    assert!(e.to_string().contains("Alarm"), "{e}");

    for word in ["Door", "Check", "Sleep"] {
        let m = status(
            State::Idle,
            Some(WORK),
            Some(MACHINE),
            Some(format!("Controller state: {word}").as_str()),
            false,
            None,
        );
        let here = here_of(&m, Some(false), None);
        let e = position_legs(typed(Some(-5.0), None, None), &here, FEED).unwrap_err();
        assert_eq!(
            e.to_string(),
            format!("Controller state: {word}."),
            "{word}"
        );
    }
}

#[test]
fn kf5v_c08_a_job_paused_in_a_tool_change_hold_refuses_go_to() {
    let m = status(
        State::Paused,
        Some(WORK),
        Some(MACHINE),
        None,
        false,
        Some("M0"),
    );
    let here = here_of(&m, Some(false), None);
    let r = position_legs(typed(Some(-5.0), None, None), &here, FEED);
    assert!(matches!(r, Err(PositionError::ChangeHold)), "{r:?}");
}

// ---------------------------------------------------------------------------------------------
// Criterion 9: the travel, in work coordinates, when homed and known; not checked otherwise.

#[test]
fn kf5v_c09_homed_outside_the_travel_is_refused_with_the_axis_and_the_work_range() {
    let m = at_rest(State::Idle);
    let mut here = here_of(&m, Some(true), Some(travel()));
    here.homed = true;
    // Work X 520 with offset -10 is machine 510: beyond the travel [-400, 0].
    let e = position_legs(typed(Some(520.0), None, None), &here, FEED).unwrap_err();
    let PositionError::Outside { axis, words } = &e else {
        panic!("not an outside refusal: {e:?}");
    };
    assert_eq!(*axis, JogAxis::X);
    let text = words.replace('\u{2212}', "-");
    // Work range: machine [-400, 0] plus 10 is [-390, 10].
    assert!(text.contains("520.000"), "{text}");
    assert!(
        text.contains("-390.000") && text.contains("10.000"),
        "{text}"
    );
    assert!(
        !text.contains("400"),
        "the machine range leaked into the words: {text}"
    );
}

#[test]
fn kf5v_c09_not_homed_with_homing_off_is_not_checked_against_the_travel() {
    let m = at_rest(State::Idle);
    let here = here_of(&m, Some(false), Some(travel()));
    assert!(position_legs(typed(Some(520.0), None, None), &here, FEED).is_ok());
}

#[test]
fn kf5v_c09_homed_with_no_known_travel_is_not_checked() {
    let m = at_rest(State::Idle);
    let mut here = here_of(&m, Some(true), None);
    here.homed = true;
    assert!(position_legs(typed(Some(520.0), None, None), &here, FEED).is_ok());
}

// ---------------------------------------------------------------------------------------------
// Criterion 10: homing on and not homed: "Home first".

#[test]
fn kf5v_c10_homing_on_and_not_homed_is_home_first() {
    let m = at_rest(State::Idle);
    let here = here_of(&m, Some(true), None);
    let r = position_legs(typed(Some(-5.0), None, None), &here, FEED);
    assert!(matches!(r, Err(PositionError::HomeFirst)), "{r:?}");
    assert!(
        PositionError::HomeFirst
            .to_string()
            .starts_with("Home first"),
        "{}",
        PositionError::HomeFirst
    );
}

#[test]
fn kf5v_c10_homing_off_runs_when_not_homed() {
    let m = at_rest(State::Idle);
    let here = here_of(&m, Some(false), None);
    assert!(position_legs(typed(Some(-5.0), None, None), &here, FEED).is_ok());
}

// ---------------------------------------------------------------------------------------------
// Criterion 11: not a number, and no position.

#[test]
fn kf5v_c11_a_field_that_is_not_a_finite_number_is_refused_with_its_axis() {
    let m = idle_here();
    let here = here_of(&m, Some(false), None);
    for (t, axis) in [
        (typed(Some(f64::NAN), None, None), JogAxis::X),
        (typed(None, Some(f64::INFINITY), None), JogAxis::Y),
        (typed(None, None, Some(f64::NEG_INFINITY)), JogAxis::Z),
    ] {
        let r = position_legs(t, &here, FEED);
        assert!(
            matches!(r, Err(PositionError::NotANumber(a)) if a == axis),
            "{t:?}: {r:?}"
        );
        assert_eq!(PositionError::NotANumber(axis).to_string(), "Not a number");
    }
}

#[test]
fn kf5v_c11_no_position_from_the_machine_is_refused() {
    let m = status(State::Idle, None, None, None, false, None);
    let here = here_of(&m, Some(false), None);
    let r = position_legs(typed(Some(-5.0), None, None), &here, FEED);
    assert!(matches!(r, Err(PositionError::NoPosition)), "{r:?}");
    assert_eq!(
        PositionError::NoPosition.to_string(),
        "No position from the machine"
    );
}

// ---------------------------------------------------------------------------------------------
// Criterion 4 and 2 combined: a homed machine with everything typed, legs keep the order.
