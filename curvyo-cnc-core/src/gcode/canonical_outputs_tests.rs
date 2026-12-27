//! The walk rules of `canonical_outputs`: where each word stands against the body and the starts.

use super::*;
use machine_formats_core::gcode::WorkPoint;
use machine_formats_core::gcode::canonical::{Axes, ToolNo};

fn mv(kind: MoveKind, operation: usize) -> Move {
    Move {
        kind,
        to: WorkPoint::mm(0.0, 0.0, 0.0),
        feed: None,
        operation,
        pass: 0,
        arc: None,
    }
}

fn word(text: &str) -> Instruction {
    Instruction::Comment(text.to_owned())
}

fn pair(name: &str) -> OutputPair {
    [word(&format!("{name} on")), word(&format!("{name} off"))]
}

fn go() -> Instruction {
    Instruction::Traverse(Axes::default())
}

fn cut() -> Instruction {
    Instruction::Feed {
        to: Axes::default(),
        feed: Some(machine_formats_core::gcode::canonical::Feed(100)),
        power: None,
    }
}

fn change(n: u16) -> Instruction {
    Instruction::ToolChange {
        tool: ToolNo(n),
        safe_z: None,
    }
}

fn names(body: &[Instruction]) -> Vec<&str> {
    body.iter()
        .map(|i| match i {
            Instruction::Comment(t) => t.as_str(),
            Instruction::Traverse(_) => "rapid",
            Instruction::Feed { .. } => "cut",
            Instruction::ToolChange { .. } => "change",
            Instruction::SpindleOn { .. } => "m3",
            Instruction::SpindleOff => "m5",
            _ => "other",
        })
        .collect()
}

fn m3() -> Instruction {
    Instruction::SpindleOn {
        reverse: false,
        speed: machine_formats_core::gcode::canonical::Speed(1000),
    }
}

#[test]
fn without_a_pair_nothing_moves() {
    let moves = [mv(MoveKind::Rapid, 0), mv(MoveKind::Cut, 0)];
    let body = vec![change(1), m3(), go(), cut(), Instruction::SpindleOff];
    let (out, starts) = place_outputs(&moves, body.clone(), vec![2, 3], &[None]);
    assert_eq!((out, starts), (body, vec![2, 3]));
}

#[test]
fn the_on_word_stands_before_the_first_cutting_move_and_the_off_word_after_the_retract() {
    let moves = [
        mv(MoveKind::Rapid, 0),
        mv(MoveKind::Cut, 0),
        mv(MoveKind::Rapid, 0),
    ];
    let body = vec![change(1), m3(), go(), cut(), go(), Instruction::SpindleOff];
    let (out, starts) = place_outputs(&moves, body, vec![2, 3, 4], &[Some(pair("a"))]);
    assert_eq!(
        names(&out),
        [
            "change", "m3", "rapid", "a on", "cut", "rapid", "a off", "m5"
        ]
    );
    // the cut starts on its on word, the retract on itself
    assert_eq!(starts, [2, 3, 5]);
}

#[test]
fn the_off_word_of_one_tool_stands_before_the_change_of_the_next() {
    let moves = [
        mv(MoveKind::Rapid, 0),
        mv(MoveKind::Cut, 0),
        mv(MoveKind::Rapid, 0),
        mv(MoveKind::Rapid, 1),
        mv(MoveKind::Cut, 1),
        mv(MoveKind::Rapid, 1),
    ];
    let body = vec![
        change(1),
        m3(),
        go(),
        cut(),
        go(),
        change(2),
        go(),
        cut(),
        go(),
        Instruction::SpindleOff,
    ];
    let (out, starts) = place_outputs(
        &moves,
        body,
        vec![2, 3, 4, 6, 7, 8],
        &[Some(pair("a")), Some(pair("b"))],
    );
    assert_eq!(
        names(&out),
        [
            "change", "m3", "rapid", "a on", "cut", "rapid", "a off", "change", "rapid", "b on",
            "cut", "rapid", "b off", "m5"
        ]
    );
    assert_eq!(starts, [2, 3, 5, 8, 9, 11]);
}

#[test]
fn the_same_pair_in_a_row_carries_the_words_once_unless_the_tool_changes() {
    let moves = [
        mv(MoveKind::Rapid, 0),
        mv(MoveKind::Cut, 0),
        mv(MoveKind::Rapid, 0),
        mv(MoveKind::Rapid, 1),
        mv(MoveKind::Cut, 1),
        mv(MoveKind::Rapid, 1),
    ];
    let one_tool = vec![
        change(1),
        m3(),
        go(),
        cut(),
        go(),
        go(),
        cut(),
        go(),
        Instruction::SpindleOff,
    ];
    let (out, _) = place_outputs(
        &moves,
        one_tool,
        vec![2, 3, 4, 5, 6, 7],
        &[Some(pair("a")), Some(pair("a"))],
    );
    assert_eq!(
        names(&out),
        [
            "change", "m3", "rapid", "a on", "cut", "rapid", "rapid", "cut", "rapid", "a off", "m5"
        ]
    );
    let two_tools = vec![
        change(1),
        m3(),
        go(),
        cut(),
        go(),
        change(2),
        go(),
        cut(),
        go(),
        Instruction::SpindleOff,
    ];
    let (out, _) = place_outputs(
        &moves,
        two_tools,
        vec![2, 3, 4, 6, 7, 8],
        &[Some(pair("a")), Some(pair("a"))],
    );
    assert_eq!(names(&out).iter().filter(|n| **n == "a on").count(), 2);
    assert_eq!(names(&out).iter().filter(|n| **n == "a off").count(), 2);
}

#[test]
fn a_neighbour_without_a_pair_and_a_reference_mark_get_none() {
    let moves = [
        mv(MoveKind::Mark, 0),
        mv(MoveKind::Rapid, 1),
        mv(MoveKind::Cut, 1),
        mv(MoveKind::Rapid, 2),
        mv(MoveKind::Cut, 2),
    ];
    let body = vec![
        change(1),
        m3(),
        cut(),
        go(),
        cut(),
        go(),
        cut(),
        Instruction::SpindleOff,
    ];
    let (out, _) = place_outputs(
        &moves,
        body,
        vec![2, 3, 4, 5, 6],
        &[Some(pair("mark")), Some(pair("b")), None],
    );
    let words: Vec<&str> = names(&out)
        .into_iter()
        .filter(|n| n.ends_with(" on") || n.ends_with(" off"))
        .collect();
    assert_eq!(words, ["b on", "b off"]);
}

#[test]
fn a_last_move_the_writer_dropped_does_not_push_the_off_word_past_the_closing_stop() {
    // the second rapid of operation 0 goes nowhere, so it starts where the stop stands
    let moves = [
        mv(MoveKind::Rapid, 0),
        mv(MoveKind::Cut, 0),
        mv(MoveKind::Rapid, 0),
        mv(MoveKind::Rapid, 0),
    ];
    let body = vec![change(1), m3(), go(), cut(), go(), Instruction::SpindleOff];
    let (out, _) = place_outputs(&moves, body, vec![2, 3, 4, 5], &[Some(pair("a"))]);
    assert_eq!(
        names(&out),
        [
            "change", "m3", "rapid", "a on", "cut", "rapid", "a off", "m5"
        ]
    );
}

#[test]
fn an_operation_without_a_pair_between_two_equal_pairs_breaks_the_run() {
    let moves = [
        mv(MoveKind::Cut, 0),
        mv(MoveKind::Cut, 1),
        mv(MoveKind::Cut, 2),
    ];
    let body = vec![
        change(1),
        m3(),
        cut(),
        cut(),
        cut(),
        Instruction::SpindleOff,
    ];
    let (out, _) = place_outputs(
        &moves,
        body,
        vec![2, 3, 4],
        &[Some(pair("a")), None, Some(pair("a"))],
    );
    assert_eq!(
        names(&out),
        [
            "change", "m3", "a on", "cut", "a off", "cut", "a on", "cut", "a off", "m5"
        ]
    );
}
