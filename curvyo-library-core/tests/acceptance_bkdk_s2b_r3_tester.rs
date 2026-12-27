//! Round 3 of the tester for slice 2b (`specs/bkdk-canonical-machine-interface`): S2b-C2 stored
//! bytes with the typed `OperationOutput`, S2b-C1 range, S2b-C5 naming of a missing output.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_library_core::{LevelPct, OperationOutput};
use machine_formats_core::gcode::canonical::{Instruction, Level, OutputWord};
use machine_formats_core::gcode::{
    AirFlow, HookId, OutputEntry, OutputKind, OutputNo, OutputTarget,
};
use serde_json::json;

fn bytes(o: OperationOutput) -> String {
    serde_json::to_string(&o.to_value()).unwrap()
}

#[test]
fn s2b_c2_the_stored_bytes_are_the_keys_n_and_pct_and_pct_is_left_out_when_digital() {
    assert_eq!(bytes(OperationOutput::new(2, None).unwrap()), r#"{"n":2}"#);
    assert_eq!(
        bytes(OperationOutput::new(4, Some(60)).unwrap()),
        r#"{"n":4,"pct":60}"#
    );
    assert_eq!(
        bytes(OperationOutput::new(999, Some(0)).unwrap()),
        r#"{"n":999,"pct":0}"#
    );
}

#[test]
fn s2b_c2_what_is_stored_reads_back_equal_and_damage_reads_as_none() {
    for o in [
        OperationOutput::new(1, None).unwrap(),
        OperationOutput::new(7, Some(100)).unwrap(),
    ] {
        assert_eq!(OperationOutput::read(&o.to_value()), Some(o));
    }
    for bad in [
        json!({"n": 0}),
        json!({"n": 1000}),
        json!({"n": 2, "pct": 101}),
        json!({"n": 2, "extra": 1}),
        json!({"pct": 5}),
        json!([2]),
        json!(2),
        json!({"n": "2"}),
    ] {
        assert_eq!(OperationOutput::read(&bad), None, "{bad}");
    }
}

#[test]
fn s2b_c1_a_level_is_0_to_100_and_a_number_1_to_999() {
    assert!(LevelPct::new(100).is_some());
    assert!(LevelPct::new(101).is_none());
    assert!(OperationOutput::new(2, Some(101)).is_none());
    assert!(OperationOutput::new(0, None).is_none());
    assert!(OperationOutput::new(1000, None).is_none());
}

fn entry(n: u32, kind: OutputKind) -> OutputEntry {
    OutputEntry {
        output: OutputNo::new(n).unwrap(),
        name: None,
        kind,
        target: OutputTarget::Hook {
            id: HookId::new("relay").unwrap(),
            safe: AirFlow::new(0).unwrap(),
        },
    }
}

#[test]
fn s2b_c5_an_output_not_in_the_list_is_named_in_its_error() {
    let outputs = [entry(1, OutputKind::Digital)];
    let err = OperationOutput::new(2, None)
        .unwrap()
        .words(&outputs)
        .unwrap_err();
    assert_eq!(err.to_string(), "output 2 is not in the machine's list");
    assert!(OperationOutput::new(2, None).unwrap().words(&[]).is_err());
}

#[test]
fn s2b_c3_the_words_of_an_analog_hook_are_value_then_safe() {
    let outputs = [entry(4, OutputKind::Analog)];
    let [on, off] = OperationOutput::new(4, Some(60))
        .unwrap()
        .words(&outputs)
        .unwrap();
    let analog = |l| Instruction::Output {
        word: OutputWord::Analog,
        index: 4,
        level: Some(Level(l)),
    };
    assert_eq!(on, analog(60_000));
    assert_eq!(off, analog(0));
}
