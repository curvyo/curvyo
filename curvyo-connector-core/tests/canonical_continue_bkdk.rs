//! Continue job and the turn on canonical jobs (`specs/bkdk-canonical-machine-interface` S1-C24 to
//! S1-C26): the connector offers the entries the same job sent as dialect text offers, except in a
//! tool change, and the shift and turn act on the translated text.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines,
    clippy::unnecessary_wraps,
    clippy::format_push_string,
    clippy::cast_lossless
)]

mod common;

use std::sync::Arc;

use common::sha256_hex;
use curvyo_connector_core::canonical::{CanonicalFacts, Family, canonize};
use curvyo_connector_core::{
    Dialect, Entry, EntryPoint, ErrorCode, Event, Item, JobKind, JobMap, JobMode, Machine,
    MapOperation, Message, Millimetres, Options, Output, Peer, Role, StopPoint,
};
use uuid::Uuid;

fn fixture(name: &str) -> String {
    common::fixture(&format!("canonical/{name}"))
}

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn send(m: &mut Machine, message: Message) -> Output {
    m.handle(Event::Message(message, owner()))
}

fn mm3(v: [f64; 3]) -> Option<[Millimetres; 3]> {
    Some(v.map(Millimetres))
}

fn upload(m: &mut Machine, dialect: Dialect, mode: Option<JobMode>, text: &str) {
    send(
        m,
        Message::SubmitJob {
            job_id: common::job_id(),
            name: "job".to_owned(),
            kind: JobKind::Job,
            dialect,
            mode,
            bytes: text.len() as u64,
            sha256: sha256_hex(text),
            step_um: None,
            tools: Vec::new(),
            looped: false,
            replaces: None,
        },
    );
    send(m, common::chunk(0, text));
}

/// Two tools with three passes of twenty moves each: the canonical text and the canonical line
/// each pass starts on (the spike's "tool-change job" in the shape this connector reads).
fn two_tool_job() -> (String, Vec<Vec<u32>>) {
    let mut text = String::from("(curvyo canonical 1 spindle)\nG21 G90 G17 G94\n");
    let mut line = 2_u32;
    let mut passes = Vec::new();
    for tool in 1..=2 {
        text.push_str(&format!("T{tool} M6\nM3 S12000\n"));
        line += 2;
        let mut starts = Vec::new();
        for pass in 0..3 {
            let y = tool * 20 + pass * 2;
            text.push_str(&format!("G0 Z5\nG0 X10 Y{y}\nG1 Z-1 F300\n"));
            starts.push(line + 2);
            line += 3;
            for i in 1..=20 {
                text.push_str(&format!("G1 X{} Y{y} F600\n", 10 + i));
                line += 1;
            }
        }
        text.push_str("G0 Z5\n");
        line += 1;
        passes.push(starts);
    }
    text.push_str("M5\nM2\n");
    (text, passes)
}

fn facts(s_max: u32) -> CanonicalFacts {
    CanonicalFacts {
        family: Family::Grbl,
        s_max: Some(s_max),
    }
}

/// The map in canonical lines, or in the lines of the translation.
fn map(canonical: bool) -> JobMap {
    let (text, passes) = two_tool_job();
    let map = JobMap {
        operations: passes
            .into_iter()
            .enumerate()
            .map(|(i, passes)| MapOperation {
                name: format!("Op {}", i + 1),
                tool: u32::try_from(i + 1).unwrap(),
                passes,
            })
            .collect(),
        references: None,
        marks: None,
    };
    if canonical {
        return map;
    }
    let done = canonize(
        &text,
        "x",
        (None, Some(JobMode::Spindle)),
        &facts(1000),
        &curvyo_connector_core::canonical::Held::default(),
    )
    .unwrap();
    done.blocks.to_output(&map).unwrap()
}

/// What Continue shows of one interrupted row.
#[derive(Debug, PartialEq)]
struct Shown {
    restart_line: Option<u32>,
    cause: Option<String>,
    points: Vec<(u32, Option<String>, Option<u32>, bool)>,
}

fn shown(m: &Machine) -> Option<Shown> {
    let Message::JobList { waiting, .. } = m.job_list() else {
        panic!("a job list")
    };
    let row = waiting.into_iter().find(|e| e.interrupted_at.is_some())?;
    let point = |p: &EntryPoint| (p.line, p.operation.clone(), p.pass, p.after_change);
    Some(Shown {
        restart_line: row.restart_line,
        cause: row.restart_cause.clone(),
        points: row.entry_points.iter().map(point).collect(),
    })
}

/// A machine that ran `text` as `dialect`, and lost its controller after `line` lines.
fn interrupted(
    canonical: bool,
    mode: JobMode,
    (s_max, file): (u32, &str),
    line: u32,
    with_map: bool,
) -> Machine {
    let mut m = Machine::new(Options::default()).speaking(Dialect::Gcode, Some(mode));
    m.handle(Event::ControllerConnected);
    m.handle(Event::ControllerFacts(CanonicalFacts {
        family: Family::Grbl,
        s_max: Some(s_max),
    }));
    let canonical_text = if file == TWO_TOOLS {
        two_tool_job().0
    } else {
        fixture(file)
    };
    let (dialect, text) = if canonical {
        (Dialect::Rs274ngc, canonical_text)
    } else {
        let done = canonize(
            &canonical_text,
            "x",
            (None, Some(mode)),
            &facts(s_max),
            &curvyo_connector_core::canonical::Held::default(),
        )
        .unwrap();
        (Dialect::Gcode, done.text)
    };
    upload(&mut m, dialect, Some(mode), &text);
    if with_map {
        let out = send(
            &mut m,
            Message::SubmitJobMap {
                job_id: common::job_id(),
                map: map(canonical),
            },
        );
        assert!(
            !out.messages
                .iter()
                .any(|x| matches!(x, Message::Error { .. })),
            "{out:?}"
        );
    }
    send(
        &mut m,
        Message::Start {
            job_id: common::job_id(),
        },
    );
    m.handle(Event::Progress {
        line,
        elapsed_ms: 100,
    });
    m.handle(Event::ControllerLost);
    m.handle(Event::ControllerConnected);
    m.handle(Event::MachinePosition {
        machine: mm3([-50.0, -50.0, 0.0]),
        offset: mm3([0.0; 3]),
    });
    m.handle(Event::Homed);
    m
}

const TWO_TOOLS: &str = "two_tools";
const MILL: (u32, &str) = (1000, TWO_TOOLS);

#[test]
fn s1_c24_every_interrupted_line_of_the_mill_job_offers_the_dialect_jobs_entry_and_a_stop_in_a_change_is_a_stop_at_it()
 {
    let done = canonize(
        &two_tool_job().0,
        "x",
        (None, Some(JobMode::Spindle)),
        &facts(1000),
        &curvyo_connector_core::canonical::Held::default(),
    )
    .unwrap();
    let lines = u32::try_from(done.text.lines().count()).unwrap();
    let spans = done.blocks.change_spans();
    assert!(!spans.is_empty(), "the second tool is a change");
    let mut offered = 0;
    for line in 1..=lines {
        let canonical = shown(&interrupted(true, JobMode::Spindle, MILL, line, true));
        assert!(canonical.is_some(), "line {line}");
        if spans
            .iter()
            .any(|&(first, last)| (first..=last).contains(&line))
        {
            // A stop inside the change block releases nothing of the tool before it (adrs X7):
            // the stop line is kept, the change block's lines are no candidates.
            let row = canonical.as_ref().unwrap();
            assert!(row.points.is_empty(), "line {line}: {row:?}");
            assert_eq!(
                row.cause.as_deref(),
                Some("Stopped at a tool change"),
                "line {line}"
            );
        } else {
            let dialect = shown(&interrupted(false, JobMode::Spindle, MILL, line, true));
            assert_eq!(canonical, dialect, "interrupted at line {line}");
        }
        offered += canonical.is_some_and(|c| !c.points.is_empty()) as u32;
    }
    assert!(
        offered > 20,
        "the fixture offers pass starts for many lines: {offered}"
    );
}

#[test]
fn s1_c24_the_points_carry_the_canonical_block_and_the_lines_stay_output_lines() {
    let m = interrupted(true, JobMode::Spindle, MILL, 60, true);
    let Message::JobList { waiting, .. } = m.job_list() else {
        panic!()
    };
    let points = &waiting[0].entry_points;
    assert_ne!(points.len(), 0);
    // Every point is an output line that starts a pass and names the canonical block it came from.
    let (_, passes) = two_tool_job();
    for p in points {
        assert!(passes[0].contains(&p.block.unwrap()), "{p:?}");
    }
    // A dialect job names no block.
    let m = interrupted(false, JobMode::Spindle, MILL, 60, true);
    let Message::JobList { waiting, .. } = m.job_list() else {
        panic!()
    };
    assert!(waiting[0].entry_points.iter().all(|p| p.block.is_none()));
}

#[test]
fn s1_c24_the_grey_raster_offers_the_dialect_jobs_entry_at_every_line() {
    for line in 1..=5 {
        let canonical = shown(&interrupted(
            true,
            JobMode::Laser,
            (255, "raster_grey_m4.ngc"),
            line,
            false,
        ));
        let dialect = shown(&interrupted(
            false,
            JobMode::Laser,
            (255, "raster_grey_m4.ngc"),
            line,
            false,
        ));
        assert_eq!(canonical, dialect, "line {line}");
    }
}

#[test]
fn s1_c25_without_a_map_today_s_line_by_today_s_rule_and_nothing_is_refused() {
    for line in [5, 20, 40, 60, 90, 120, 140] {
        let canonical = shown(&interrupted(true, JobMode::Spindle, MILL, line, false)).unwrap();
        let dialect = shown(&interrupted(false, JobMode::Spindle, MILL, line, false)).unwrap();
        assert_eq!(canonical, dialect, "line {line}");
        assert!(canonical.points.len() <= 1, "no Earlier without a map");
    }
}

// ---- S1-C26: the turn ----------------------------------------------------------------------

fn lines_of_job() -> usize {
    canonize(
        &two_tool_job().0,
        "x",
        (None, Some(JobMode::Spindle)),
        &facts(1000),
        &curvyo_connector_core::canonical::Held::default(),
    )
    .unwrap()
    .text
    .lines()
    .count()
}

const P1: [f64; 2] = [-100.0, -100.0];
const P2: [f64; 2] = [-40.0, -100.0];

/// The interrupted job as `jobs/` keeps it: the translated text, with its block table when the
/// job came as canonical text.
fn restored(canonical: bool) -> Machine {
    let id = common::job_id();
    let done = canonize(
        &two_tool_job().0,
        "x",
        (None, Some(JobMode::Spindle)),
        &CanonicalFacts {
            family: Family::Grbl,
            s_max: Some(1000),
        },
        &curvyo_connector_core::canonical::Held::default(),
    )
    .unwrap();
    let text = done.text.clone();
    let mm2 = |p: [f64; 2]| p.map(Millimetres);
    let entry = Entry {
        job_id: id,
        name: "part".into(),
        lines: u32::try_from(text.lines().count()).unwrap(),
        bytes: text.len() as u64,
        sha256: sha256_hex(&text),
        dialect: Dialect::Gcode,
        mode: Some(JobMode::Spindle),
        sent_by: "Laptop".into(),
        run_next_by: None,
        map: Some(map(false)),
        change_plan: None,
        run_offset: Some(mm2([0.0, 0.0])),
        turn: None,
        references: [Some(mm2(P1)), Some(mm2(P2))],
        interrupted_at: Some(60),
        stop: Some(StopPoint {
            machine_position: mm3([-100.0, -100.0, -5.0]),
            work_offset: mm3([0.0; 3]),
            run_from: 1,
            exact: true,
            length: None,
        }),
        interrupt_cause: None,
    };
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m.restore(vec![Item {
        entry,
        text: Arc::from(text.as_str()),
    }]);
    if canonical {
        m.adopt_blocks(vec![(id, done.blocks)]);
    }
    m.handle(Event::MachinePosition {
        machine: mm3([P2[0], P2[1], -5.0]),
        offset: mm3([0.0; 3]),
    });
    m.handle(Event::Homed);
    m
}

fn press(m: &mut Machine, confirmed: &[[f64; 2]]) -> (Output, Option<String>) {
    // The head stands at the last point the owner confirms.
    if let Some(last) = confirmed.last() {
        m.handle(Event::MachinePosition {
            machine: mm3([last[0], last[1], -5.0]),
            offset: mm3([0.0; 3]),
        });
    }
    let Message::JobList { waiting, .. } = m.job_list() else {
        panic!()
    };
    let line = waiting[0].restart_line.expect("an entry");
    let out = send(
        m,
        Message::ContinueJob {
            job_id: common::job_id(),
            line,
            workpiece: None,
            references: confirmed.iter().map(|p| p.map(Millimetres)).collect(),
            tool: None,
        },
    );
    let streamed = m.held_job().map(|j| j.text.to_string());
    (out, streamed)
}

#[test]
fn s1_c26_a_turned_workpiece_is_continued_with_the_lines_the_dialect_job_gets() {
    // The points stood at P1, P2; the workpiece is moved and turned by about 10 degrees.
    let moved = [[-90.0, -95.0], [-30.91, -84.58]];
    let (a, text_a) = press(&mut restored(true), &moved);
    let (b, text_b) = press(&mut restored(false), &moved);
    assert!(
        !a.messages
            .iter()
            .any(|m| matches!(m, Message::Error { .. })),
        "{a:?}"
    );
    assert_eq!(a.commands, b.commands, "the lines sent from the entry");
    assert_eq!(text_a, text_b, "the turned text");
    assert_eq!(
        text_a.unwrap().lines().count(),
        restored(false).held_job().map_or(0, |_| 0) + lines_of_job(),
        "the line count stays"
    );
}

#[test]
fn s1_c26_the_refusals_of_the_turn_hold_in_their_words() {
    // Two points at another distance than the job's: the turn is refused, in both cases alike.
    let wrong = [[-90.0, -95.0], [-10.0, -95.0]];
    let (a, _) = press(&mut restored(true), &wrong);
    let (b, _) = press(&mut restored(false), &wrong);
    let words = |o: &Output| {
        o.messages.iter().find_map(|m| match m {
            Message::Error { code, message } => Some((*code, message.clone())),
            _ => None,
        })
    };
    assert_eq!(words(&a), words(&b));
    assert!(
        matches!(
            words(&a),
            Some((ErrorCode::WrongState | ErrorCode::Malformed, _))
        ),
        "{:?}",
        words(&a)
    );
    let _ = Uuid::nil();
}
