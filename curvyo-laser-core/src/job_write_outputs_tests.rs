#![allow(clippy::unwrap_used)]

use super::*;
use machine_formats_core::gcode::canonical::OutputWord;
use machine_formats_core::laser::{
    AirWord, LaserBlock, LaserMove, SweepRun, Um, from_laser_program,
};
use machine_formats_core::units::{MmPerMin, PerMille};

fn at(x: i64, y: i64) -> Um {
    Um { x, y }
}

fn mv(to: Um, kind: MoveKind, block: usize) -> LaserMove {
    LaserMove { to, kind, block }
}

fn burn() -> MoveKind {
    MoveKind::Burn {
        feed: MmPerMin(600),
        power: PerMille(500),
    }
}

fn block(flow: Option<u8>, air: bool) -> LaserBlock {
    LaserBlock {
        name: "b".to_owned(),
        air,
        flow,
        switches: Vec::new(),
    }
}

fn program(
    blocks: Vec<LaserBlock>,
    moves: Vec<LaserMove>,
    sweeps: Vec<Vec<SweepRun>>,
) -> LaserProgram {
    LaserProgram {
        title: "t".to_owned(),
        machine_name: "m".to_owned(),
        homes: false,
        relative: false,
        constant_power: false,
        max_power: 1000,
        header_lines: Vec::new(),
        footer_lines: Vec::new(),
        home: Um::default(),
        blocks,
        moves,
        marks: None,
        sweeps,
        notes: None,
        end_switches: Vec::new(),
        origins: Vec::new(),
    }
}

fn run(to: Um) -> SweepRun {
    SweepRun {
        to,
        power: PerMille(300),
    }
}

fn word(index: u16, word: OutputWord) -> Instruction {
    Instruction::Output {
        word,
        index,
        level: None,
    }
}

fn pair() -> Pair {
    [word(3, OutputWord::On), word(3, OutputWord::Off)]
}

/// Every move kind, a flow and air word at the block's start, a sweep as a line, a sweep as
/// stretches, a sweep without runs, a move of no block: each span names the instruction of its move.
#[test]
fn the_walk_names_the_instruction_of_every_move() {
    let sweep = |s| MoveKind::Sweep {
        sweep: s,
        feed: MmPerMin(3000),
    };
    let moves = vec![
        mv(at(1000, 0), MoveKind::Travel, 9),
        mv(at(2000, 0), burn(), 9),
        mv(at(0, 1000), MoveKind::Travel, 0),
        mv(at(5000, 1000), burn(), 0),
        mv(
            at(6000, 1000),
            MoveKind::RunOut {
                feed: MmPerMin(600),
            },
            0,
        ),
        mv(
            at(6000, 1000),
            MoveKind::Z {
                z: machine_formats_core::units::Length(2000),
                feed: MmPerMin(600),
            },
            0,
        ),
        mv(
            at(7000, 1000),
            MoveKind::Mark {
                feed: MmPerMin(600),
                power: PerMille(500),
            },
            0,
        ),
        // a sweep along the line the head stands on
        mv(at(7000, 1000), sweep(0), 0),
        mv(at(0, 0), MoveKind::Travel, 0),
        // the next block: flow and coolant first, then stretches that leave the line
        mv(at(0, 2000), MoveKind::Travel, 1),
        mv(at(0, 2000), sweep(1), 1),
        mv(at(0, 2000), sweep(2), 1),
        mv(at(0, 3000), burn(), 1),
        mv(at(0, 0), MoveKind::Travel, 0),
    ];
    let sweeps = vec![
        vec![run(at(8000, 1000)), run(at(9000, 1000))],
        vec![run(at(500, 2500)), run(at(900, 2000))],
        Vec::new(),
    ];
    let p = program(
        vec![block(Some(40), true), block(Some(20), false)],
        moves,
        sweeps,
    );
    let (out, _) = from_laser_program(&p, AirWord::Marker);
    let spans = move_starts(&p, &out.body);
    // all moves but the closing travel
    assert_eq!(spans.len(), p.moves.len() - 1);
    let kinds: Vec<Vec<&Instruction>> = spans
        .iter()
        .map(|s| out.body[s.start..s.end].iter().collect())
        .collect();
    assert!(
        matches!(kinds[0][..], [Instruction::Traverse(_)]),
        "no block: a travel"
    );
    assert!(
        matches!(kinds[1][..], []),
        "no block: a burn writes nothing"
    );
    assert!(matches!(kinds[2][..], [Instruction::Traverse(_)]));
    assert!(matches!(kinds[3][..], [Instruction::Feed { .. }]));
    assert!(
        matches!(kinds[4][..], [Instruction::Feed { .. }]),
        "run-out"
    );
    assert!(matches!(kinds[5][..], [Instruction::Feed { .. }]), "Z");
    assert!(matches!(kinds[6][..], [Instruction::Feed { .. }]), "mark");
    assert!(
        matches!(kinds[7][..], [Instruction::RasterLine { .. }]),
        "a sweep on a line"
    );
    assert!(matches!(kinds[8][..], [Instruction::Traverse(_)]));
    assert!(
        matches!(kinds[9][..], [Instruction::Traverse(_)]),
        "after the flow word"
    );
    assert_eq!(
        kinds[10].len(),
        2,
        "stretches off the line: one Feed per run"
    );
    assert!(
        kinds[10]
            .iter()
            .all(|i| matches!(i, Instruction::Feed { .. }))
    );
    assert!(kinds[11].is_empty(), "a sweep without runs");
    assert!(matches!(kinds[12][..], [Instruction::Feed { .. }]));
    // each span is where the walk stands: the spans do not overlap and are in body order
    assert!(spans.windows(2).all(|w| w[0].end <= w[1].start));
    // the words in front of the second block's first move are no move's
    assert!(spans[9].start > spans[8].end);
}

/// The first and last mark indexes move with the words put in front of them.
#[test]
fn the_marks_span_moves_with_the_inserts() {
    let m = |to| {
        mv(
            to,
            MoveKind::Mark {
                feed: MmPerMin(600),
                power: PerMille(500),
            },
            0,
        )
    };
    let mut p = program(
        vec![block(None, false)],
        vec![
            m(at(1000, 0)),
            m(at(2000, 0)),
            mv(at(3000, 0), burn(), 0),
            mv(at(0, 0), MoveKind::Travel, 0),
        ],
        Vec::new(),
    );
    p.marks = Some([at(1000, 0), at(2000, 0)]);
    let (out, marks) = from_laser_program(&p, AirWord::None);
    let [first, last] = marks.unwrap();
    let (body, marks) = place_outputs(&p, out.body.clone(), marks, &[Some(pair())]);
    let [first2, last2] = marks.unwrap();
    // the on word stands before the first move, the off word after the last burn
    assert_eq!(first2, first + 1);
    assert_eq!(last2, last + 1);
    assert_eq!(body[first2 - 1], pair()[0]);
    assert_eq!(body[first2], out.body[first]);
    assert_eq!(body[last2], out.body[last]);
    let off = body.iter().position(|i| *i == pair()[1]).unwrap();
    assert!(matches!(body[off + 1], Instruction::SpindleOff));
}

#[test]
fn a_block_without_motion_gets_no_words() {
    // a sweep without runs is the block's only move
    let p = program(
        vec![block(None, false)],
        vec![
            mv(
                at(0, 0),
                MoveKind::Sweep {
                    sweep: 0,
                    feed: MmPerMin(600),
                },
                0,
            ),
            mv(at(0, 0), MoveKind::Travel, 0),
        ],
        vec![Vec::new()],
    );
    let (out, marks) = from_laser_program(&p, AirWord::None);
    let (body, _) = place_outputs(&p, out.body.clone(), marks, &[Some(pair())]);
    assert_eq!(body, out.body);
}

/// Blocks with the same pair around a block without one: the output goes off for the middle block.
#[test]
fn a_block_without_a_pair_between_two_equal_pairs_breaks_the_run() {
    let p = program(
        vec![block(None, false), block(None, false), block(None, false)],
        vec![
            mv(at(1000, 0), burn(), 0),
            mv(at(2000, 0), burn(), 1),
            mv(at(3000, 0), burn(), 2),
            mv(at(0, 0), MoveKind::Travel, 2),
        ],
        Vec::new(),
    );
    let (out, marks) = from_laser_program(&p, AirWord::None);
    let pairs = [Some(pair()), None, Some(pair())];
    let (body, _) = place_outputs(&p, out.body.clone(), marks, &pairs);
    assert_eq!(body.iter().filter(|i| **i == pair()[0]).count(), 2);
    assert_eq!(body.iter().filter(|i| **i == pair()[1]).count(), 2);
    // golden: on, burn, off, burn, on, burn, off
    let kinds: Vec<&str> = body
        .iter()
        .filter_map(|i| {
            if *i == pair()[0] {
                Some("on")
            } else if *i == pair()[1] {
                Some("off")
            } else if is_motion(i) {
                Some("move")
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        kinds,
        ["on", "move", "off", "move", "on", "move", "off", "move"]
    );
}
