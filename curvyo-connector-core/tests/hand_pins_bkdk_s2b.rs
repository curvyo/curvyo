//! `specs/bkdk-canonical-machine-interface` slice 2b step Q5 in the connector core: the hand
//! switch's rules for a pin and for a held job (S2b-C10, S2b-C11) and the wire of the readout
//! (S2b-C13): `Addons.pins` has a golden, is left out when empty and is ignored by an older reader.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::fixture;
use curvyo_connector_core::addon::{
    AddonEntry, HandNow, HandSwitch, KIND_SWITCH, PinValue, hand_switch,
};
use curvyo_connector_core::{ErrorCode, JobMode, Message, State, decode, encode};
use machine_formats_core::gcode::MachineConfig;

/// Output 1 digital pin 3, output 2 digital hook `relay`, output 3 analog pin 1, and a mill
/// section on `key`.
fn config(section: &str) -> MachineConfig {
    let text = format!(
        r#"{{"format":2,{section},"outputs":[
            {{"output":1,"kind":"digital","target":{{"pin":{{"number":3}}}}}},
            {{"output":2,"kind":"digital","target":{{"hook":{{"id":"relay"}}}}}},
            {{"output":3,"kind":"analog","target":{{"pin":{{"number":1}}}}}}]}}"#
    );
    serde_json::from_str(&text).unwrap()
}

fn mill(key: &str) -> MachineConfig {
    config(&format!(r#""spindle":{{"dialect":"{key}"}}"#))
}

fn relay() -> Vec<AddonEntry> {
    vec![AddonEntry {
        id: "relay".to_owned(),
        kind: KIND_SWITCH.to_owned(),
        flow: false,
        usable: true,
        cause: None,
        value: None,
    }]
}

fn now(state: &State) -> HandNow<'_> {
    HandNow {
        state,
        call_busy: false,
        held_mode: None,
    }
}

fn pin_line(result: Result<HandSwitch, curvyo_connector_core::addon::HandRefusal>) -> String {
    match result.unwrap() {
        HandSwitch::Pin { line, .. } => line,
        other @ HandSwitch::Hook { .. } => panic!("not a pin: {other:?}"),
    }
}

#[test]
fn s2b_c10_a_pin_becomes_its_immediate_word_on_a_dialect_that_lists_pin_words() {
    let cfg = mill("mill-grblhal");
    let idle = State::Idle;
    let go = |output, value| hand_switch(Some(&cfg), &relay(), output, value, &now(&idle));
    assert_eq!(pin_line(go(1, 100)), "M64 P3");
    assert_eq!(pin_line(go(1, 0)), "M65 P3");
    assert_eq!(pin_line(go(3, 40)), "M68 E1 Q40");
    assert_eq!(pin_line(go(3, 0)), "M68 E1 Q0");
    let HandSwitch::Pin { output, .. } = go(3, 40).unwrap() else {
        panic!("not a pin")
    };
    assert_eq!(output, 3);
    // a digital pin takes 0 or 100 only
    let e = go(1, 50).unwrap_err();
    assert_eq!(e.code, ErrorCode::InvalidConfig);
    assert!(e.message.contains("0 or 100"), "{}", e.message);
}

#[test]
fn s2b_c10_a_dialect_without_pin_words_names_its_key_and_the_word() {
    for (key, section) in [
        ("mill-grbl", mill("mill-grbl")),
        ("laser-grbl", config(r#""laser":{"dialect":"laser-grbl"}"#)),
    ] {
        let idle = State::Idle;
        let e = hand_switch(Some(&section), &relay(), 1, 100, &now(&idle)).unwrap_err();
        assert_eq!(e.code, ErrorCode::NotForController, "{key}");
        assert_eq!(
            e.message,
            format!("output 1 is a pin and {key} writes no M64"),
            "{key}"
        );
        let e = hand_switch(Some(&section), &relay(), 3, 10, &now(&idle)).unwrap_err();
        assert_eq!(
            e.message,
            format!("output 3 is a pin and {key} writes no M68"),
            "{key}"
        );
        // a hook is not a pin: it still works there
        assert!(hand_switch(Some(&section), &relay(), 2, 100, &now(&idle)).is_ok());
    }
}

#[test]
fn s2b_c10_a_config_without_a_section_has_no_dialect_to_write_a_pin_word() {
    let bare: MachineConfig = serde_json::from_str(
        r#"{"format":2,"outputs":[{"output":1,"kind":"digital","target":{"pin":{"number":3}}}]}"#,
    )
    .unwrap();
    let idle = State::Idle;
    let e = hand_switch(Some(&bare), &[], 1, 100, &now(&idle)).unwrap_err();
    assert_eq!(e.code, ErrorCode::NotForController);
    assert_eq!(
        e.message,
        "output 1 is a pin and the config names no mill or laser dialect that writes M64"
    );
}

#[test]
fn s2b_c10_the_held_jobs_mode_picks_the_key_before_the_sections_order() {
    let both = config(r#""spindle":{"dialect":"mill-grblhal"},"laser":{"dialect":"laser-grbl"}"#);
    let idle = State::Idle;
    // no held job: the laser section first, as the architect's rule says
    let e = hand_switch(Some(&both), &relay(), 1, 100, &now(&idle)).unwrap_err();
    assert_eq!(e.message, "output 1 is a pin and laser-grbl writes no M64");
    // a held spindle job: the mill's key
    let paused = State::Paused;
    let held = HandNow {
        state: &paused,
        call_busy: false,
        held_mode: Some(JobMode::Spindle),
    };
    assert_eq!(
        pin_line(hand_switch(Some(&both), &relay(), 1, 100, &held)),
        "M64 P3"
    );
}

#[test]
fn s2b_c10_no_controller_is_wrong_state_for_a_pin_and_no_config_is_not_mapped() {
    let cfg = mill("mill-grblhal");
    let none = State::NoController;
    let e = hand_switch(Some(&cfg), &relay(), 1, 100, &now(&none)).unwrap_err();
    assert_eq!(e.code, ErrorCode::WrongState);
    // a hook keeps working with no controller (S2-C12)
    assert!(hand_switch(Some(&cfg), &relay(), 2, 100, &now(&none)).is_ok());
    let idle = State::Idle;
    let e = hand_switch(None, &relay(), 1, 100, &now(&idle)).unwrap_err();
    assert_eq!(e.code, ErrorCode::InvalidConfig);
}

#[test]
fn s2b_c11_a_held_job_allows_a_hook_and_a_pin() {
    let cfg = mill("mill-grblhal");
    let paused = State::Paused;
    let held = |output| hand_switch(Some(&cfg), &relay(), output, 100, &now(&paused));
    assert!(matches!(held(2).unwrap(), HandSwitch::Hook { .. }));
    assert_eq!(pin_line(held(1)), "M64 P3");
}

#[test]
fn s2b_c11_running_homing_jogging_and_alarm_stay_busy_for_both() {
    let cfg = mill("mill-grblhal");
    for state in [
        State::Running,
        State::Homing,
        State::Jogging,
        State::Framing,
        State::Focusing,
        State::Pulsing,
        State::AwaitingLocalStart,
        State::Alarm,
    ] {
        for output in [1, 2] {
            let e = hand_switch(Some(&cfg), &relay(), output, 100, &now(&state)).unwrap_err();
            assert_eq!(e.code, ErrorCode::Busy, "{state:?} output {output}");
        }
    }
    for state in [
        State::Idle,
        State::Receiving,
        State::Ready,
        State::Done {
            result: curvyo_connector_core::JobResult::Completed,
        },
    ] {
        for output in [1, 2] {
            assert!(
                hand_switch(Some(&cfg), &relay(), output, 100, &now(&state)).is_ok(),
                "{state:?} output {output}"
            );
        }
    }
}

#[test]
fn s2b_c11_a_call_in_flight_or_a_paused_add_on_is_busy_for_both() {
    let cfg = mill("mill-grblhal");
    let paused = State::Paused;
    let called = HandNow {
        state: &paused,
        call_busy: true,
        held_mode: None,
    };
    for output in [1, 2] {
        let e = hand_switch(Some(&cfg), &relay(), output, 100, &called).unwrap_err();
        assert_eq!(e.code, ErrorCode::Busy, "output {output}");
    }
}

/// What a reader from before this slice knows of `Addons`.
#[derive(Debug, serde::Deserialize)]
#[allow(dead_code)]
struct Before {
    #[serde(rename = "type")]
    kind: String,
    addons: Vec<AddonEntry>,
}

fn pins_message() -> Message {
    Message::Addons {
        addons: vec![AddonEntry {
            id: "relay".to_owned(),
            kind: KIND_SWITCH.to_owned(),
            flow: false,
            usable: true,
            cause: None,
            value: Some(100),
        }],
        end_failed: None,
        pins: vec![
            PinValue {
                output: 1,
                value: 100,
            },
            PinValue {
                output: 3,
                value: 40,
            },
        ],
    }
}

#[test]
fn s2b_c13_addons_pins_has_a_golden_and_an_older_reader_ignores_it() {
    let golden = fixture("messages/addons_pins.json");
    assert_eq!(encode(&pins_message()).unwrap(), golden);
    assert_eq!(decode(&golden).unwrap(), pins_message());
    // a reader from before this slice has no `pins` and no deny_unknown_fields
    let before: Before = serde_json::from_str(&golden).unwrap();
    assert_eq!(before.addons.len(), 1);
}

#[test]
fn s2b_c13_pins_are_left_out_when_empty_and_read_as_none_when_absent() {
    let Message::Addons {
        addons, end_failed, ..
    } = pins_message()
    else {
        panic!()
    };
    let plain = Message::Addons {
        addons,
        end_failed,
        pins: Vec::new(),
    };
    let text = encode(&plain).unwrap();
    assert!(!text.contains("pins"), "{text}");
    assert_eq!(
        text,
        r#"{"type":"Addons","addons":[{"id":"relay","kind":"switch","flow":false,"usable":true,"value":100}]}"#
    );
    assert_eq!(decode(&text).unwrap(), plain);
}
