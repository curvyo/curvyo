//! Continue job, slice 6 (`specs/x0k2-continue-job` criteria 27 to 34; adrs X12, X13, X15): two
//! reference points set by hand, and a workpiece that moved and turned. The connector stores the
//! head's place for each press, checks both confirms at Start, and writes the job's lines from the
//! entry turned and shifted, line for line, writing nothing to the controller.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::many_single_char_names
)]

mod common;

use std::fmt::Write as _;
use std::sync::Arc;

use common::{chunk, sha256_hex, submit};
use curvyo_connector_core::{
    ControllerCommand, Dialect, Entry, ErrorCode, Event, Item, JobKind, JobMode, ListEntry,
    ListLog, Machine, Message, Millimetres, Options, Output, Peer, Role, State, StopPoint,
    TravelBox, Turn,
};
use uuid::Uuid;

fn id() -> Uuid {
    Uuid::from_u128(60)
}

fn mm2(x: f64, y: f64) -> [Millimetres; 2] {
    [Millimetres(x), Millimetres(y)]
}

#[allow(clippy::unnecessary_wraps)] // the event fields are optional
fn mm3(v: [f64; 3]) -> Option<[Millimetres; 3]> {
    Some(v.map(Millimetres))
}

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn member() -> Peer {
    Peer::new("Phone", Role::Member)
}

fn send(m: &mut Machine, message: Message) -> Output {
    m.handle(Event::Message(message, owner()))
}

fn error_of(out: &Output) -> Option<(ErrorCode, String)> {
    out.messages.iter().find_map(|m| match m {
        Message::Error { code, message } => Some((*code, message.clone())),
        _ => None,
    })
}

/// A 4-line preamble, then 40 burning moves `G1 X(10+i) Y(20+i)` from line 5 on, and `M5`.
fn laser_text() -> String {
    let mut text = String::from("G21\nG90\nM4 S0\nG0 X10.000 Y20.000\n");
    for i in 1..=40 {
        let _ = writeln!(text, "G1 X{}.000 Y{}.000 F600 S500", 10 + i, 20 + i);
    }
    text.push_str("M5\n");
    text
}

/// Today's restart line of the job interrupted at line 43.
const LINE: u32 = 28;

/// The marks the owner set by hand, machine XY: 100 mm apart.
const P1: [f64; 2] = [20.0, 20.0];
const P2: [f64; 2] = [120.0, 20.0];

/// The workpiece turned a quarter counter-clockwise about the machine origin and moved by (200, -50):
/// `(x, y)` becomes `(200 - y, x - 50)`.
fn turned(p: [f64; 2]) -> [f64; 2] {
    [200.0 - p[1], p[0] - 50.0]
}

fn entry(text: &str, references: [Option<[Millimetres; 2]>; 2]) -> Entry {
    Entry {
        job_id: id(),
        name: "sign.gcode".into(),
        lines: u32::try_from(text.lines().count()).unwrap(),
        bytes: text.len() as u64,
        sha256: sha256_hex(text),
        dialect: Dialect::Gcode,
        mode: Some(JobMode::Laser),
        sent_by: "Laptop".into(),
        run_next_by: None,
        map: None,
        change_plan: None,
        run_offset: Some(mm2(0.0, 0.0)),
        turn: None,
        references,
        interrupted_at: Some(43),
        interrupt_cause: None,
        stop: Some(StopPoint {
            machine_position: mm3([-100.0, -100.0, -5.0]),
            work_offset: mm3([0.0; 3]),
            run_from: 1,
            exact: true,
            length: None,
        }),
    }
}

fn pair() -> [Option<[Millimetres; 2]>; 2] {
    [Some(mm2(P1[0], P1[1])), Some(mm2(P2[0], P2[1]))]
}

/// A connected, homed machine with the job interrupted and its two marks set.
fn interrupted(text: &str, references: [Option<[Millimetres; 2]>; 2]) -> Machine {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m.restore(vec![Item {
        entry: entry(text, references),
        text: Arc::from(text),
    }]);
    head(&mut m, [-100.0, -100.0]);
    m.handle(Event::Homed);
    m
}

fn head(m: &mut Machine, at: [f64; 2]) {
    m.handle(Event::MachinePosition {
        machine: mm3([at[0], at[1], -5.0]),
        offset: mm3([0.0; 3]),
    });
}

fn shown(m: &Machine) -> ListEntry {
    match m.job_list() {
        Message::JobList { waiting, .. } => waiting.into_iter().next().unwrap(),
        other => panic!("{other:?}"),
    }
}

fn continue_with(m: &mut Machine, references: &[[f64; 2]]) -> Output {
    send(
        m,
        Message::ContinueJob {
            job_id: id(),
            line: LINE,
            workpiece: None,
            references: references.iter().map(|r| mm2(r[0], r[1])).collect(),
            tool: None,
        },
    )
}

fn sent_text(m: &Machine) -> String {
    m.held_job().unwrap().text.to_string()
}

fn start_at(out: &Output) -> Option<(Vec<String>, [Millimetres; 2])> {
    out.commands.iter().find_map(|c| match c {
        ControllerCommand::StartAt { entry, target, .. } => Some((entry.clone(), *target)),
        _ => None,
    })
}

/// The marks went to `turned(P)`, the owner jogged onto both and the head stands on the second.
fn moved_and_turned() -> Machine {
    let mut m = interrupted(&laser_text(), pair());
    let [x, y] = turned(P2);
    head(&mut m, [x, y]);
    m
}

fn both() -> [[f64; 2]; 2] {
    [turned(P1), turned(P2)]
}

// ---- criterion 27: Set reference 1 and 2 ----

/// A job that waits in the list and has not started.
fn waiting(m: &mut Machine) {
    let text = laser_text();
    let mut waiting = entry(&text, [None, None]);
    waiting.interrupted_at = None;
    waiting.stop = None;
    waiting.run_offset = None;
    m.restore(vec![Item {
        entry: waiting,
        text: Arc::from(text.as_str()),
    }]);
    m.handle(Event::Homed);
}

#[test]
fn c27_a_press_stores_the_heads_machine_place_and_a_second_press_replaces_it() {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    waiting(&mut m);
    head(&mut m, [20.0, 20.0]);
    let out = send(
        &mut m,
        Message::SetJobReference {
            job_id: id(),
            index: 1,
        },
    );
    assert_eq!(error_of(&out), None);
    assert!(
        out.messages
            .iter()
            .any(|m| matches!(m, Message::JobList { .. })),
        "the answer is the row"
    );
    let row = shown(&m);
    assert_eq!(row.references, [Some(mm2(20.0, 20.0)), None]);
    head(&mut m, [120.0, 21.0]);
    send(
        &mut m,
        Message::SetJobReference {
            job_id: id(),
            index: 2,
        },
    );
    assert_eq!(
        shown(&m).references,
        [Some(mm2(20.0, 20.0)), Some(mm2(120.0, 21.0))]
    );
    // The same number again replaces the point.
    head(&mut m, [121.0, 21.0]);
    send(
        &mut m,
        Message::SetJobReference {
            job_id: id(),
            index: 2,
        },
    );
    assert_eq!(shown(&m).references[1], Some(mm2(121.0, 21.0)));
}

#[test]
fn c27_a_press_is_one_log_line_with_the_machine_and_the_work_place() {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    waiting(&mut m);
    m.handle(Event::MachinePosition {
        machine: mm3([141.5, 62.25, -5.0]),
        offset: mm3([100.0, 50.0, 0.0]),
    });
    let out = send(
        &mut m,
        Message::SetJobReference {
            job_id: id(),
            index: 2,
        },
    );
    let logged: Vec<_> = out
        .list_log
        .iter()
        .filter_map(|l| match l {
            ListLog::JobReference {
                index,
                machine,
                work,
                by,
                name,
                ..
            } => Some((*index, *machine, *work, by.clone(), name.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(
        logged,
        [(
            2,
            mm2(141.5, 62.25),
            mm2(41.5, 12.25),
            "Laptop".to_owned(),
            "sign.gcode".to_owned()
        )]
    );
}

#[test]
fn c27_a_point_within_ten_millimetres_of_the_other_is_refused_and_nothing_is_stored() {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    waiting(&mut m);
    head(&mut m, [20.0, 20.0]);
    send(
        &mut m,
        Message::SetJobReference {
            job_id: id(),
            index: 1,
        },
    );
    head(&mut m, [25.0, 24.0]);
    let out = send(
        &mut m,
        Message::SetJobReference {
            job_id: id(),
            index: 2,
        },
    );
    assert_eq!(
        error_of(&out),
        Some((ErrorCode::WrongState, "Too close to reference 1".into()))
    );
    assert_eq!(shown(&m).references[1], None);
    // Replacing point 1 is measured against point 2 when that one is set.
    head(&mut m, [120.0, 20.0]);
    send(
        &mut m,
        Message::SetJobReference {
            job_id: id(),
            index: 2,
        },
    );
    head(&mut m, [115.0, 20.0]);
    let out = send(
        &mut m,
        Message::SetJobReference {
            job_id: id(),
            index: 1,
        },
    );
    assert_eq!(
        error_of(&out),
        Some((ErrorCode::WrongState, "Too close to reference 2".into()))
    );
}

#[test]
fn c27_it_is_refused_with_its_cause_after_the_job_started_and_while_the_head_moves() {
    // An interrupted entry has started.
    let mut m = interrupted(&laser_text(), [None, None]);
    let out = send(
        &mut m,
        Message::SetJobReference {
            job_id: id(),
            index: 1,
        },
    );
    assert_eq!(
        error_of(&out),
        Some((ErrorCode::WrongState, "The job has started".into()))
    );
    // Another job's id, an index that is no point.
    let out = send(
        &mut m,
        Message::SetJobReference {
            job_id: Uuid::from_u128(9),
            index: 1,
        },
    );
    assert_eq!(error_of(&out).map(|e| e.0), Some(ErrorCode::UnknownJob));
    let out = send(
        &mut m,
        Message::SetJobReference {
            job_id: id(),
            index: 3,
        },
    );
    assert_eq!(error_of(&out).map(|e| e.0), Some(ErrorCode::Malformed));
    // No position yet.
    let mut fresh = Machine::new(Options::default());
    fresh.handle(Event::ControllerConnected);
    waiting(&mut fresh);
    let out = send(
        &mut fresh,
        Message::SetJobReference {
            job_id: id(),
            index: 1,
        },
    );
    assert_eq!(
        error_of(&out),
        Some((ErrorCode::WrongState, "No position from the machine".into()))
    );
    // While the head moves for a jog.
    head(&mut fresh, [20.0, 20.0]);
    fresh.handle(Event::Message(Message::Home, owner()));
    let out = send(
        &mut fresh,
        Message::SetJobReference {
            job_id: id(),
            index: 1,
        },
    );
    assert_eq!(
        error_of(&out),
        Some((ErrorCode::WrongState, "Machine is moving".into()))
    );
}

/// The held job in `Ready` takes the points, they follow it into its interrupted entry, and a
/// start from another app that came first refuses with "The job has started".
#[test]
fn c27_the_held_job_takes_the_points_and_keeps_them_through_start_and_stop() {
    let text = "G21\nG90\nG0 X0 Y0\nM4 S0\nG1 X10 Y10 F1000 S500\nM5\n";
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m.handle(Event::Homed);
    m.handle(Event::Message(submit(text, JobKind::Job), owner()));
    m.handle(Event::Message(chunk(0, text), owner()));
    assert_eq!(m.state(), State::Ready);
    let job = common::job_id();
    head(&mut m, [20.0, 20.0]);
    assert_eq!(
        error_of(&send(
            &mut m,
            Message::SetJobReference {
                job_id: job,
                index: 1
            }
        )),
        None
    );
    head(&mut m, [120.0, 20.0]);
    assert_eq!(
        error_of(&send(
            &mut m,
            Message::SetJobReference {
                job_id: job,
                index: 2
            }
        )),
        None
    );
    // The row of the held job shows them.
    let Message::JobList { current, .. } = m.job_list() else {
        panic!()
    };
    assert_eq!(
        current.unwrap().references,
        [Some(mm2(20.0, 20.0)), Some(mm2(120.0, 20.0))]
    );
    // Start, then a press from another app: the job has started.
    send(&mut m, Message::Start { job_id: job });
    assert_eq!(m.state(), State::Running);
    let out = send(
        &mut m,
        Message::SetJobReference {
            job_id: job,
            index: 1,
        },
    );
    assert_eq!(
        error_of(&out),
        Some((ErrorCode::WrongState, "The job has started".into()))
    );
    // A stop makes the entry, with both points.
    m.handle(Event::Progress {
        line: 5,
        elapsed_ms: 10,
    });
    send(&mut m, Message::Stop);
    m.handle(Event::Stopped);
    let stored = m.stored();
    assert_eq!(
        stored.waiting[0].references,
        [Some(mm2(20.0, 20.0)), Some(mm2(120.0, 20.0))]
    );
}

#[test]
fn c27_a_member_may_not_set_a_point() {
    // The machine itself refuses, whatever the start rule lets through (adrs X15).
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    waiting(&mut m);
    head(&mut m, [20.0, 20.0]);
    let out = m.handle(Event::Message(
        Message::SetJobReference {
            job_id: id(),
            index: 1,
        },
        member(),
    ));
    assert_eq!(error_of(&out).map(|e| e.0), Some(ErrorCode::OwnerRequired));
    assert_eq!(shown(&m).references, [None, None]);
}

// ---- criteria 28 to 30: the map and the text ----

#[test]
fn c30_both_confirms_turn_and_shift_every_line_from_the_entry_and_the_travel_to_it() {
    let mut m = moved_and_turned();
    let out = continue_with(&mut m, &both());
    assert_eq!(error_of(&out), None);
    let text = laser_text();
    let sent = sent_text(&m);
    assert_eq!(sent.lines().count(), text.lines().count());
    for (i, (was, now)) in text.lines().zip(sent.lines()).enumerate() {
        let n = u32::try_from(i + 1).unwrap();
        if n < LINE || !was.starts_with("G1") {
            assert_eq!(was, now, "line {n}");
        } else {
            let k = f64::from(10 + (n - 4));
            let [x, y] = turned([k, k + 10.0]);
            assert_eq!(now, format!("G1 X{x:.3} Y{y:.3} F600 S500"), "line {n}");
        }
    }
    // The travel goes to the turned entry point: line 27 ended at (33, 43).
    let (entry, target) = start_at(&out).unwrap();
    let [tx, ty] = turned([33.0, 43.0]);
    assert!(
        entry.contains(&format!("G1 X{tx:.3} Y{ty:.3} F3000 S0")),
        "{entry:?}"
    );
    assert_eq!(target, mm2(tx, ty));
    // Nothing is written to the controller.
    let all = entry.join("\n");
    for word in ["G10", "G92", "G54", "G28", "G30"] {
        assert!(!all.contains(word), "{word}: {all}");
    }
    // Both points then and now, the difference, the turn and the shift go to the log.
    let pair = out
        .list_log
        .iter()
        .find_map(|l| match l {
            ListLog::Continued { confirmed, .. } => confirmed.pair,
            _ => None,
        })
        .unwrap();
    assert_eq!(pair.then, [mm2(P1[0], P1[1]), mm2(P2[0], P2[1])]);
    assert_eq!(
        pair.now,
        [
            mm2(turned(P1)[0], turned(P1)[1]),
            mm2(turned(P2)[0], turned(P2)[1])
        ]
    );
    assert!(pair.difference.0.abs() < 1e-9);
    assert!((pair.degrees - 90.0).abs() < 1e-9);
}

#[test]
fn c30_every_turned_point_lies_within_a_hundredth_of_the_map() {
    // The reference points go exactly to the confirmed places; a point halfway along the chord, and
    // one far from it, land where the workpiece's own point went.
    let mut m = moved_and_turned();
    continue_with(&mut m, &both());
    let sent = sent_text(&m);
    let read = |line: &str| -> [f64; 2] {
        let word = |c: char| {
            let at = line.find(c).unwrap() + 1;
            line[at..]
                .split(' ')
                .next()
                .unwrap()
                .parse::<f64>()
                .unwrap()
        };
        [word('X'), word('Y')]
    };
    for (i, line) in sent
        .lines()
        .enumerate()
        .skip(usize::try_from(LINE - 1).unwrap())
    {
        if !line.starts_with("G1") {
            continue;
        }
        let k = 10.0 + f64::from(u32::try_from(i + 1).unwrap() - 4);
        let want = turned([k, k + 10.0]);
        let got = read(line);
        assert!(
            (got[0] - want[0]).abs() < 0.01 && (got[1] - want[1]).abs() < 0.01,
            "{line}"
        );
    }
}

#[test]
fn c28_the_head_must_stand_on_the_second_point_and_only_that_one_is_checked() {
    let mut m = moved_and_turned();
    // The head left the second point by more than a hundredth.
    head(&mut m, [turned(P2)[0] + 0.05, turned(P2)[1]]);
    let out = continue_with(&mut m, &both());
    assert_eq!(
        error_of(&out),
        Some((
            ErrorCode::WrongState,
            "Head moved from the reference point".into()
        ))
    );
    assert_eq!(m.state(), State::Idle);
    // The head is far from the first point: it was jogged away to reach the second.
    head(&mut m, [turned(P2)[0], turned(P2)[1]]);
    assert_eq!(error_of(&continue_with(&mut m, &both())), None);
}

#[test]
fn c29_points_that_are_not_as_far_apart_as_the_marks_refuse_both_with_the_difference() {
    let mut m = moved_and_turned();
    let mut q2 = turned(P2);
    q2[1] += 1.2;
    head(&mut m, q2);
    let out = continue_with(&mut m, &[turned(P1), q2]);
    assert_eq!(
        error_of(&out),
        Some((
            ErrorCode::WrongState,
            "The points are 1.20 mm further apart than the marks".into()
        ))
    );
    assert_eq!(m.state(), State::Idle);
    let mut q2 = turned(P2);
    q2[1] -= 1.2;
    head(&mut m, q2);
    let out = continue_with(&mut m, &[turned(P1), q2]);
    assert_eq!(
        error_of(&out),
        Some((
            ErrorCode::WrongState,
            "The points are 1.20 mm closer together than the marks".into()
        ))
    );
    // Within half a millimetre it holds.
    let mut q2 = turned(P2);
    q2[1] += 0.4;
    head(&mut m, q2);
    assert_eq!(error_of(&continue_with(&mut m, &[turned(P1), q2])), None);
}

#[test]
fn c34_an_entry_without_two_points_takes_the_one_point_and_refuses_two_confirms() {
    let mut m = interrupted(&laser_text(), [Some(mm2(P1[0], P1[1])), None]);
    head(&mut m, turned(P2));
    let out = continue_with(&mut m, &both());
    assert_eq!(
        error_of(&out),
        Some((
            ErrorCode::WrongState,
            "The job has one reference point".into()
        ))
    );
    // The one point of slice 2: shift only, no turn.
    head(&mut m, [11.5, 19.25]);
    let out = continue_with(&mut m, &[[11.5, 19.25]]);
    assert_eq!(error_of(&out), None);
    assert_eq!(
        sent_text(&m).lines().nth(27).unwrap(),
        "G1 X35.500 Y43.250 F600 S500"
    );
    assert!(
        out.list_log.iter().all(
            |l| !matches!(l, ListLog::Continued { confirmed, .. } if confirmed.pair.is_some())
        )
    );
}

#[test]
fn c33_a_second_interruption_keeps_the_turn_and_a_new_pair_replaces_it_from_the_original_points() {
    let mut m = moved_and_turned();
    continue_with(&mut m, &both());
    m.handle(Event::EntryReached);
    m.handle(Event::Progress {
        line: 40,
        elapsed_ms: 100,
    });
    send(&mut m, Message::Stop);
    let stored = m.stored().waiting[0].clone();
    let rigid = stored.turn.unwrap();
    assert!((rigid.turn.degrees() - 90.0).abs() < 1e-9);
    assert_eq!(stored.references, pair(), "the original points stay");
    assert_eq!(shown(&m).turn, stored.turn);
    // "Workpiece in place": no confirm, the same map again.
    let row = shown(&m);
    let line = row.restart_line.unwrap();
    head(&mut m, [-50.0, -50.0]);
    let out = send(
        &mut m,
        Message::ContinueJob {
            job_id: id(),
            line,
            workpiece: None,
            references: Vec::new(),
            tool: None,
        },
    );
    assert_eq!(error_of(&out), None);
    let k = f64::from(10 + (line - 4));
    let [x, y] = turned([k, k + 10.0]);
    assert_eq!(
        sent_text(&m)
            .lines()
            .nth(usize::try_from(line - 1).unwrap())
            .unwrap(),
        format!("G1 X{x:.3} Y{y:.3} F600 S500")
    );
    m.handle(Event::EntryReached);
    m.handle(Event::Progress {
        line: 41,
        elapsed_ms: 100,
    });
    send(&mut m, Message::Stop);
    // The workpiece turned back: both marks are found where the old turn put them plus a quarter
    // back; a new pair is measured from the original points, not from the old map.
    let line = shown(&m).restart_line.unwrap();
    head(&mut m, P2);
    let out = send(
        &mut m,
        Message::ContinueJob {
            job_id: id(),
            line,
            workpiece: None,
            references: vec![mm2(P1[0] + 3.0, P1[1] - 1.0), mm2(P2[0] + 3.0, P2[1] - 1.0)],
            tool: None,
        },
    );
    assert_eq!(
        error_of(&out),
        Some((
            ErrorCode::WrongState,
            "Head moved from the reference point".into()
        ))
    );
    head(&mut m, [P2[0] + 3.0, P2[1] - 1.0]);
    let out = send(
        &mut m,
        Message::ContinueJob {
            job_id: id(),
            line,
            workpiece: None,
            references: vec![mm2(P1[0] + 3.0, P1[1] - 1.0), mm2(P2[0] + 3.0, P2[1] - 1.0)],
            tool: None,
        },
    );
    assert_eq!(error_of(&out), None);
    let k = f64::from(10 + (line - 4));
    assert_eq!(
        sent_text(&m)
            .lines()
            .nth(usize::try_from(line - 1).unwrap())
            .unwrap(),
        format!("G1 X{:.3} Y{:.3} F600 S500", k + 3.0, k + 10.0 - 1.0)
    );
    m.handle(Event::EntryReached);
    m.handle(Event::Progress {
        line: 42,
        elapsed_ms: 100,
    });
    send(&mut m, Message::Stop);
    let rigid = m.stored().waiting[0].turn.unwrap();
    assert!(
        rigid.turn.is_identity(),
        "a pure shift keeps no turn: {rigid:?}"
    );
    assert_eq!(rigid.shift, mm2(3.0, -1.0));
}

// ---- criterion 32: what cannot be turned ----

#[test]
fn c32_a_line_that_cannot_be_turned_refuses_before_the_first_byte_and_names_it() {
    let text = laser_text().replace("G1 X40.000 Y50.000", "G18 G2 X40.000 Z-1 I1 K0");
    let mut m = interrupted(&text, pair());
    let [x, y] = turned(P2);
    head(&mut m, [x, y]);
    let out = continue_with(&mut m, &both());
    assert_eq!(
        error_of(&out),
        Some((ErrorCode::WrongState, "Cannot turn line 34: G18".into()))
    );
    assert_eq!(m.state(), State::Idle);
    assert!(start_at(&out).is_none());
    let text = laser_text().replace("G1 X40.000 Y50.000", "G92 X40.000 Y50.000");
    let mut m = interrupted(&text, pair());
    head(&mut m, [x, y]);
    let out = continue_with(&mut m, &both());
    assert_eq!(
        error_of(&out),
        Some((ErrorCode::WrongState, "Cannot turn line 34: G92".into()))
    );
}

#[test]
fn c32_a_turned_line_longer_than_seventy_nine_characters_refuses() {
    let long = format!("G1X99.999Y20.000{}", "Z-1.000".repeat(9));
    let mut lines: Vec<String> = laser_text().lines().map(str::to_owned).collect();
    lines[29] = long;
    let text = lines.join("\n") + "\n";
    let mut m = interrupted(&text, pair());
    // The marks went to (-150, ...): a turned Y of -50.001 or lower is one character longer.
    let rigid = |p: [f64; 2]| [200.0 - p[1], p[0] - 150.0];
    head(&mut m, rigid(P2));
    let out = continue_with(&mut m, &[rigid(P1), rigid(P2)]);
    let (code, message) = error_of(&out).unwrap();
    assert_eq!(code, ErrorCode::WrongState);
    assert!(message.starts_with("Cannot turn line 30:"), "{message}");
}

#[test]
fn c32_a_turned_job_that_leaves_the_travel_refuses_naming_the_axis_and_a_job_inside_goes() {
    let mut m = moved_and_turned();
    // The travel of 400 by 300 with the origin at the far corner: the turned job (X from 156 on)
    // leaves it on X.
    m.handle(Event::Travel(Some(TravelBox::new(
        [150.0, 300.0],
        [false, false],
    ))));
    let out = continue_with(&mut m, &both());
    assert_eq!(
        error_of(&out),
        Some((
            ErrorCode::WrongState,
            "The turned job leaves the travel on X".into()
        ))
    );
    assert_eq!(m.state(), State::Idle);
    // A box that holds the whole remainder lets it go. The marks stand at X 180 and Y -30 to 70.
    let mut m = moved_and_turned();
    m.handle(Event::Travel(Some(TravelBox {
        min: [-0.0, -100.0],
        max: [400.0, 300.0],
        z: None,
    })));
    assert_eq!(error_of(&continue_with(&mut m, &both())), None);
}

#[test]
fn c32_a_plain_shift_that_leaves_the_travel_is_refused_too() {
    let text = laser_text();
    let mut m = interrupted(&text, [None, None]);
    head(&mut m, [11.5, 19.25]);
    m.handle(Event::Travel(Some(TravelBox {
        min: [-400.0, -300.0],
        max: [30.0, 100.0],
        z: None,
    })));
    let out = continue_with(&mut m, &[[11.5, 19.25]]);
    assert_eq!(
        error_of(&out),
        Some((
            ErrorCode::WrongState,
            "The shifted job leaves the travel on X".into()
        ))
    );
}

#[test]
fn c31_a_raster_remainder_turns_like_any_line_at_any_angle() {
    // Rows of a raster: `G1 X.. S..` along X with only the X word on the row, and a step in Y.
    let mut text = String::from("G21\nG90\nM4 S0\nG0 X10.000 Y20.000\n");
    for row in 0..20 {
        let y = 20.0 + 0.1 * f64::from(row);
        let _ = writeln!(text, "G1 Y{y:.3} S0");
        let _ = writeln!(text, "G1 X{}.000 S300", if row % 2 == 0 { 50 } else { 10 });
    }
    text.push_str("M5\n");
    let mut m = interrupted(&text, pair());
    let [x, y] = turned(P2);
    head(&mut m, [x, y]);
    let line = shown(&m).restart_line.unwrap();
    let out = send(
        &mut m,
        Message::ContinueJob {
            job_id: id(),
            line,
            workpiece: None,
            references: both().iter().map(|p| mm2(p[0], p[1])).collect(),
            tool: None,
        },
    );
    assert_eq!(error_of(&out), None);
    // The rows turned into two-axis moves: every `G1` of the remainder carries both words.
    let sent = sent_text(&m);
    let from = usize::try_from(line - 1).unwrap();
    assert!(
        sent.lines()
            .skip(from)
            .filter(|l| l.starts_with("G1"))
            .all(|l| l.contains('X') && l.contains('Y'))
    );
}

#[test]
fn the_turn_is_part_of_the_stored_entry_and_loads_again() {
    let mut m = moved_and_turned();
    continue_with(&mut m, &both());
    m.handle(Event::EntryReached);
    m.handle(Event::Progress {
        line: 40,
        elapsed_ms: 100,
    });
    send(&mut m, Message::Stop);
    let stored = m.stored();
    let json = serde_json::to_string(&stored).unwrap();
    assert!(json.contains("\"turn\":{\"cos\""), "{json}");
    let back: curvyo_connector_core::StoredList = serde_json::from_str(&json).unwrap();
    assert!(!back.waiting[0].turn.unwrap().turn.is_identity());
    assert_eq!(Turn::IDENTITY.degrees(), 0.0);
}

// ---- review round 2026-12-24 (architect must 1 and 2) ----

fn set(m: &mut Machine, index: u8) -> Option<(ErrorCode, String)> {
    error_of(&send(
        m,
        Message::SetJobReference {
            job_id: id(),
            index,
        },
    ))
}

/// A turned entry: stopped after a continue with both points.
fn stopped_turned() -> Machine {
    let mut m = moved_and_turned();
    continue_with(&mut m, &both());
    m.handle(Event::EntryReached);
    m.handle(Event::Progress {
        line: 40,
        elapsed_ms: 100,
    });
    send(&mut m, Message::Stop);
    m
}

#[test]
fn a_one_point_confirm_on_a_turned_entry_is_refused_and_sends_nothing() {
    // A shift alone would leave every line but the confirmed point off by the angle.
    let mut m = stopped_turned();
    let line = shown(&m).restart_line.unwrap();
    head(&mut m, [11.5, 19.25]);
    let out = send(
        &mut m,
        Message::ContinueJob {
            job_id: id(),
            line,
            workpiece: None,
            references: vec![mm2(11.5, 19.25)],
            tool: None,
        },
    );
    assert_eq!(
        error_of(&out),
        Some((
            ErrorCode::WrongState,
            "The job is turned: confirm both reference points".into()
        ))
    );
    assert!(start_at(&out).is_none());
    // In place applies the stored turn again.
    let out = send(
        &mut m,
        Message::ContinueJob {
            job_id: id(),
            line,
            workpiece: None,
            references: Vec::new(),
            tool: None,
        },
    );
    assert_eq!(error_of(&out), None);
}

#[test]
fn a_hand_point_needs_a_homed_machine_that_homes() {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    waiting(&mut m);
    head(&mut m, [20.0, 20.0]);
    m.handle(Event::ControllerReset);
    head(&mut m, [20.0, 20.0]);
    assert_eq!(
        set(&mut m, 1),
        Some((ErrorCode::WrongState, "Not homed".into()))
    );
    assert_eq!(shown(&m).references, [None, None]);
    // A machine that cannot home has no homed state to ask for.
    m.handle(Event::HomingEnabled(Some(false)));
    assert_eq!(set(&mut m, 1), None);
}

#[test]
fn a_machine_that_cannot_home_drops_the_hand_points_of_unstarted_jobs_at_every_break() {
    for event in [
        Event::ControllerReset,
        Event::Alarm {
            text: "ALARM:1".into(),
        },
        Event::ControllerLost,
    ] {
        let mut m = Machine::new(Options::default());
        m.handle(Event::ControllerConnected);
        m.handle(Event::HomingEnabled(Some(false)));
        waiting(&mut m);
        head(&mut m, [20.0, 20.0]);
        assert_eq!(set(&mut m, 1), None);
        assert_eq!(shown(&m).references[0], Some(mm2(20.0, 20.0)));
        m.handle(event.clone());
        assert_eq!(shown(&m).references, [None, None], "{event:?}");
    }
    // A machine that homes keeps them: the reset un-homes it, and Not homed guards the next press.
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    waiting(&mut m);
    head(&mut m, [20.0, 20.0]);
    assert_eq!(set(&mut m, 1), None);
    m.handle(Event::ControllerReset);
    assert_eq!(shown(&m).references[0], Some(mm2(20.0, 20.0)));
}

#[test]
fn restoring_on_a_machine_that_cannot_home_drops_the_stored_hand_points() {
    let text = laser_text();
    let mut waiting = entry(&text, [Some(mm2(20.0, 20.0)), None]);
    waiting.interrupted_at = None;
    waiting.stop = None;
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m.handle(Event::HomingEnabled(Some(false)));
    m.restore(vec![Item {
        entry: waiting,
        text: Arc::from(text.as_str()),
    }]);
    assert_eq!(shown(&m).references, [None, None]);
}
