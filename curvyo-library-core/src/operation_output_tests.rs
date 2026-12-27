use machine_formats_core::gcode::canonical::{Instruction, Level, OutputWord};
use machine_formats_core::gcode::{
    AirFlow, HookId, OutputEntry, OutputKind, OutputNo, OutputTarget, PinNo,
};
use serde_json::json;

use super::{Missing, OperationOutput};

fn entry(n: u32, kind: OutputKind, target: OutputTarget) -> OutputEntry {
    OutputEntry {
        output: OutputNo::new(n).unwrap(),
        name: None,
        kind,
        target,
    }
}

fn hook(safe: u8) -> OutputTarget {
    OutputTarget::Hook {
        id: HookId::new("relay").unwrap(),
        safe: AirFlow::new(safe).unwrap(),
    }
}

fn pin() -> OutputTarget {
    OutputTarget::Pin {
        number: PinNo::new(3).unwrap(),
    }
}

fn out(word: OutputWord, index: u16, pct: Option<i64>) -> Instruction {
    Instruction::Output {
        word,
        index,
        level: pct.map(|p| Level(p * 1000)),
    }
}

#[test]
fn a_stored_output_reads_with_and_without_a_level() {
    assert_eq!(
        OperationOutput::read(&json!({ "n": 2 })),
        Some(OperationOutput::new(2, None).unwrap())
    );
    assert_eq!(
        OperationOutput::read(&json!({ "n": 999, "pct": 0 })),
        Some(OperationOutput::new(999, Some(0)).unwrap())
    );
}

#[test]
fn a_damaged_key_reads_as_damaged() {
    for bad in [
        json!(3),
        json!({}),
        json!({ "n": 0 }),
        json!({ "n": 1000 }),
        json!({ "n": -1 }),
        json!({ "n": 1.5 }),
        json!({ "n": 2, "pct": 101 }),
        json!({ "n": 2, "pct": "50" }),
        json!({ "n": 2, "hook": "air" }),
        json!({ "pct": 50 }),
    ] {
        assert_eq!(OperationOutput::read(&bad), None, "{bad}");
    }
}

#[test]
fn it_is_written_with_a_level_only_when_it_has_one() {
    let digital = OperationOutput::new(2, None).unwrap();
    assert_eq!(digital.to_value(), json!({ "n": 2 }));
    let analog = OperationOutput::new(7, Some(40)).unwrap();
    assert_eq!(analog.to_value(), json!({ "n": 7, "pct": 40 }));
    for o in [digital, analog] {
        assert_eq!(OperationOutput::read(&o.to_value()), Some(o));
    }
}

#[test]
fn a_digital_hook_is_switched_by_m64_and_m65_and_left_at_its_safe_value() {
    let on = OperationOutput::new(1, None).unwrap();
    let list = [entry(1, OutputKind::Digital, hook(0))];
    assert_eq!(
        on.words(&list).unwrap(),
        [out(OutputWord::On, 1, None), out(OutputWord::Off, 1, None)]
    );
    // a hook whose safe value is on is switched on again after the operation
    let list = [entry(1, OutputKind::Digital, hook(100))];
    assert_eq!(
        on.words(&list).unwrap(),
        [out(OutputWord::On, 1, None), out(OutputWord::On, 1, None)]
    );
}

#[test]
fn an_analog_hook_is_switched_by_m68_to_its_level_and_back_to_safe() {
    let list = [entry(4, OutputKind::Analog, hook(10))];
    let op = OperationOutput::new(4, Some(60)).unwrap();
    assert_eq!(
        op.words(&list).unwrap(),
        [
            out(OutputWord::Analog, 4, Some(60)),
            out(OutputWord::Analog, 4, Some(10))
        ]
    );
}

#[test]
fn a_pin_is_switched_by_the_words_queued_with_the_motion() {
    let digital = [entry(2, OutputKind::Digital, pin())];
    let op = OperationOutput::new(2, None).unwrap();
    assert_eq!(
        op.words(&digital).unwrap(),
        [
            out(OutputWord::OnWithMotion, 2, None),
            out(OutputWord::OffWithMotion, 2, None)
        ]
    );
    let analog = [entry(2, OutputKind::Analog, pin())];
    let op = OperationOutput::new(2, Some(35)).unwrap();
    assert_eq!(
        op.words(&analog).unwrap(),
        [
            out(OutputWord::AnalogWithMotion, 2, Some(35)),
            out(OutputWord::AnalogWithMotion, 2, Some(0))
        ]
    );
}

#[test]
fn an_analog_output_without_a_stored_level_goes_to_full() {
    let list = [entry(2, OutputKind::Analog, pin())];
    let op = OperationOutput::new(2, None).unwrap();
    assert_eq!(
        op.words(&list).unwrap()[0],
        out(OutputWord::AnalogWithMotion, 2, Some(100))
    );
}

#[test]
fn an_unknown_output_is_missing() {
    let list = [entry(1, OutputKind::Digital, hook(0))];
    let op = OperationOutput::new(9, None).unwrap();
    assert_eq!(op.words(&list), Err(Missing(OutputNo::new(9).unwrap())));
    assert_eq!(op.words(&[]), Err(Missing(OutputNo::new(9).unwrap())));
}
