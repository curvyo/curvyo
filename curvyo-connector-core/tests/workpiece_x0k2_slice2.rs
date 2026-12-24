//! Continue job, slice 2 (`specs/x0k2-continue-job` criteria 11 to 15, 25, 26; adrs X4, X6, X11):
//! the workpiece was set up again (a mill) or moved (a laser). The connector lists what changed,
//! checks what the owner confirmed against the controller at the press, and shifts the job's
//! lines from the entry for a confirmed reference point, line for line, writing nothing to the
//! controller.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::unnecessary_wraps)]

mod common;

use std::fmt::Write as _;
use std::sync::Arc;

use common::sha256_hex;
use curvyo_connector_core::{
    ControllerCommand, Dialect, Entry, ErrorCode, Event, Item, JobMode, ListEntry, ListLog,
    Machine, Message, Millimetres, OffsetAxis, Options, Output, Peer, Rigid, Role, State,
    StopPoint,
};
use uuid::Uuid;

fn id() -> Uuid {
    Uuid::from_u128(11)
}

fn mm3(v: [f64; 3]) -> Option<[Millimetres; 3]> {
    Some(v.map(Millimetres))
}

fn mm2(x: f64, y: f64) -> [Millimetres; 2] {
    [Millimetres(x), Millimetres(y)]
}

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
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

/// A laser job: a 4-line preamble, then 40 burning moves `G1 X(10+i) Y(20+i)` from line 5 on (the
/// first burn starts at X10 Y20), and `M5`.
fn laser_text() -> String {
    let mut text = String::from("G21\nG90\nM4 S0\nG0 X10.000 Y20.000\n");
    for i in 1..=40 {
        let _ = writeln!(text, "G1 X{}.000 Y{}.000 F600 S500", 10 + i, 20 + i);
    }
    text.push_str("M5\n");
    text
}

/// A mill job without a map: the entry is today's restart line.
fn mill_text() -> String {
    let mut text = String::from("G21\nG90\nG17\nM3 S9000\nG4 P2\nG0 Z5\nG0 X10 Y10\nG1 Z-1 F300\n");
    for i in 1..=40 {
        let _ = writeln!(text, "G1 X{} Y10 F800", 10 + i);
    }
    text.push_str("M5\n");
    text
}

fn entry(text: &str, mode: JobMode, stored_offset: [f64; 3]) -> Entry {
    Entry {
        job_id: id(),
        name: "part.nc".into(),
        lines: u32::try_from(text.lines().count()).unwrap(),
        bytes: text.len() as u64,
        sha256: sha256_hex(text),
        dialect: Dialect::Gcode,
        mode: Some(mode),
        sent_by: "Laptop".into(),
        run_next_by: None,
        map: None,
        change_plan: None,
        run_offset: None,
        turn: None,
        references: Default::default(),
        interrupted_at: Some(43),
        interrupt_cause: None,
        stop: Some(StopPoint {
            machine_position: mm3([-100.0, -100.0, -5.0]),
            work_offset: mm3(stored_offset),
            run_from: 1,
            exact: true,
            length: None,
        }),
    }
}

/// A connected, homed machine with the job interrupted; the controller reports `offset` and the
/// head at `machine`.
fn interrupted(text: &str, mode: JobMode, stored: [f64; 3], offset: [f64; 3]) -> Machine {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m.restore(vec![Item {
        entry: entry(text, mode, stored),
        text: Arc::from(text),
    }]);
    m.handle(Event::MachinePosition {
        machine: mm3([-100.0, -100.0, -5.0]),
        offset: mm3(offset),
    });
    m.handle(Event::Homed);
    m
}

fn shown(m: &Machine) -> ListEntry {
    match m.job_list() {
        Message::JobList { waiting, .. } => waiting.into_iter().next().unwrap(),
        other => panic!("{other:?}"),
    }
}

fn move_head(m: &mut Machine, machine: [f64; 3], offset: [f64; 3]) {
    m.handle(Event::MachinePosition {
        machine: mm3(machine),
        offset: mm3(offset),
    });
}

fn continue_at(
    m: &mut Machine,
    line: u32,
    workpiece: Option<[f64; 3]>,
    references: &[[f64; 2]],
) -> Output {
    send(
        m,
        Message::ContinueJob {
            job_id: id(),
            line,
            workpiece: workpiece.map(|v| v.map(Millimetres)),
            references: references.iter().map(|r| mm2(r[0], r[1])).collect(),
            tool: None,
        },
    )
}

fn start_at(out: &Output) -> Option<(u32, Vec<String>, [Millimetres; 2])> {
    out.commands.iter().find_map(|c| match c {
        ControllerCommand::StartAt {
            from_line,
            entry,
            target,
            ..
        } => Some((*from_line, entry.clone(), *target)),
        _ => None,
    })
}

fn sent_text(m: &Machine) -> String {
    m.held_job().unwrap().text.to_string()
}

/// Today's restart line of the laser job interrupted at line 43.
const LASER_LINE: u32 = 28;

// ---- criterion 11 to 13: a mill ----

#[test]
fn a_changed_offset_lists_its_axes_old_and_new_and_is_no_refusal_with_the_confirm() {
    let text = mill_text();
    let mut m = interrupted(&text, JobMode::Spindle, [0.0; 3], [12.5, 0.0, -1.5]);
    let row = shown(&m);
    let axes: Vec<_> = row
        .offset_change
        .iter()
        .map(|c| (c.axis, c.old.0, c.new.0))
        .collect();
    assert_eq!(
        axes,
        [(OffsetAxis::X, 0.0, 12.5), (OffsetAxis::Z, 0.0, -1.5)]
    );
    // An older app that knows no step still greys its button with the words.
    assert_eq!(
        row.restart_cause, None,
        "a changed offset is a step, not a cause"
    );
    let line = row.restart_line.unwrap();
    // No confirm: refused in words.
    let out = continue_at(&mut m, line, None, &[]);
    assert_eq!(
        error_of(&out),
        Some((ErrorCode::WrongState, "Work offset changed".into()))
    );
    assert_eq!(m.state(), State::Idle);
    // The confirm is the offset the owner saw.
    let out = continue_at(&mut m, line, Some([12.5, 0.0, -1.5]), &[]);
    assert_eq!(error_of(&out), None);
    assert!(start_at(&out).is_some());
    let logged = out
        .list_log
        .iter()
        .find_map(|l| match l {
            ListLog::Continued { confirmed, .. } => Some(*confirmed),
            _ => None,
        })
        .unwrap();
    assert_eq!(logged.workpiece, mm3([0.0; 3]).zip(mm3([12.5, 0.0, -1.5])));
    assert_eq!(logged.reference, None);
}

#[test]
fn a_confirmed_offset_that_is_no_longer_the_controllers_is_refused() {
    let text = mill_text();
    let mut m = interrupted(&text, JobMode::Spindle, [0.0; 3], [12.5, 0.0, 0.0]);
    let line = shown(&m).restart_line.unwrap();
    // The offset changed again after the owner pressed "Workpiece is set up".
    move_head(&mut m, [-100.0, -100.0, -5.0], [13.0, 0.0, 0.0]);
    let out = continue_at(&mut m, line, Some([12.5, 0.0, 0.0]), &[]);
    assert_eq!(
        error_of(&out),
        Some((ErrorCode::WrongState, "Work offset changed".into()))
    );
    // The list shows the new axes at once.
    assert_eq!(shown(&m).offset_change[0].new, Millimetres(13.0));
    let out = continue_at(&mut m, line, Some([13.0, 0.0, 0.0]), &[]);
    assert_eq!(error_of(&out), None);
}

#[test]
fn an_unchanged_offset_asks_nothing_and_logs_no_workpiece() {
    let text = mill_text();
    let mut m = interrupted(&text, JobMode::Spindle, [3.0, 4.0, -2.0], [3.0, 4.0, -2.0]);
    let row = shown(&m);
    assert_eq!(row.offset_change, []);
    assert_eq!(row.restart_cause, None);
    let out = continue_at(&mut m, row.restart_line.unwrap(), None, &[]);
    assert_eq!(error_of(&out), None);
    assert!(out.list_log.iter().any(|l| matches!(
        l,
        ListLog::Continued { confirmed, .. } if confirmed.workpiece.is_none()
    )));
}

#[test]
fn a_changed_machine_position_alone_is_the_machine_step_not_the_workpiece_step() {
    let text = mill_text();
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m.restore(vec![Item {
        entry: entry(&text, JobMode::Spindle, [0.0; 3]),
        text: Arc::from(text.as_str()),
    }]);
    // Not homed, the head elsewhere, the offset the same.
    move_head(&mut m, [-50.0, -50.0, -5.0], [0.0; 3]);
    let row = shown(&m);
    assert_eq!(row.restart_cause.as_deref(), Some("Not homed"));
    assert_eq!(row.offset_change, []);
    // Offset changed as well: the machine cause comes first, the changed axes are listed.
    move_head(&mut m, [-50.0, -50.0, -5.0], [1.0, 0.0, 0.0]);
    let row = shown(&m);
    assert_eq!(row.restart_cause.as_deref(), Some("Not homed"));
    assert_eq!(row.offset_change.len(), 1);
}

#[test]
fn a_mill_takes_no_reference_and_a_laser_no_workpiece_confirm() {
    let mut mill = interrupted(&mill_text(), JobMode::Spindle, [0.0; 3], [0.0; 3]);
    let line = shown(&mill).restart_line.unwrap();
    let out = continue_at(&mut mill, line, None, &[[1.0, 2.0]]);
    assert_eq!(error_of(&out).map(|e| e.0), Some(ErrorCode::WrongState));
    let text = laser_text();
    let mut laser = interrupted(&text, JobMode::Laser, [0.0; 3], [0.0; 3]);
    let out = continue_at(&mut laser, LASER_LINE, Some([0.0; 3]), &[]);
    assert_eq!(error_of(&out).map(|e| e.0), Some(ErrorCode::WrongState));
    let out = continue_at(&mut laser, LASER_LINE, None, &[[1.0, 2.0], [3.0, 4.0]]);
    assert_eq!(error_of(&out).map(|e| e.0), Some(ErrorCode::WrongState));
}

// ---- criterion 14, 15, 25: a laser ----

#[test]
fn the_reference_point_is_the_start_of_the_first_burning_move() {
    let m = interrupted(&laser_text(), JobMode::Laser, [0.0; 3], [0.0; 3]);
    assert_eq!(shown(&m).reference, Some(mm2(10.0, 20.0)));
    // A mill has none.
    let m = interrupted(&mill_text(), JobMode::Spindle, [0.0; 3], [0.0; 3]);
    assert_eq!(shown(&m).reference, None);
    // Nothing burns (laser off): the entry's own place stands in for it.
    let text = laser_text().replace("S500", "S0");
    let m = interrupted(&text, JobMode::Laser, [0.0; 3], [0.0; 3]);
    assert_eq!(shown(&m).reference, Some(mm2(33.0, 43.0)));
}

#[test]
fn a_laser_with_nothing_changed_goes_out_exactly_as_today() {
    let text = laser_text();
    let mut m = interrupted(&text, JobMode::Laser, [0.0; 3], [0.0; 3]);
    let row = shown(&m);
    assert_eq!(row.restart_line, Some(LASER_LINE));
    assert_eq!(row.restart_cause, None);
    assert_eq!(row.offset_change, []);
    let out = continue_at(&mut m, LASER_LINE, None, &[]);
    assert_eq!(error_of(&out), None);
    assert_eq!(sent_text(&m), text, "no line is touched");
    let (line, entry, _) = start_at(&out).unwrap();
    assert_eq!(line, LASER_LINE);
    assert!(entry.contains(&"G1 X33.000 Y43.000 F3000 S0".to_owned()));
}

/// The head, jogged onto the reference point by the owner, stands 1.5 mm and -0.75 mm from where
/// the point stood when the job ran.
fn laser_moved() -> Machine {
    let mut m = interrupted(&laser_text(), JobMode::Laser, [0.0; 3], [0.0; 3]);
    move_head(&mut m, [11.5, 19.25, -5.0], [0.0; 3]);
    m
}

#[test]
fn a_confirmed_reference_shifts_every_line_from_the_entry_and_the_travel_to_it() {
    let text = laser_text();
    let mut m = laser_moved();
    let out = continue_at(&mut m, LASER_LINE, None, &[[11.5, 19.25]]);
    assert_eq!(error_of(&out), None);
    let sent = sent_text(&m);
    // Same count, the lines before the entry untouched, the others moved by (1.5, -0.75).
    assert_eq!(sent.lines().count(), text.lines().count());
    for (i, (was, now)) in text.lines().zip(sent.lines()).enumerate() {
        let n = u32::try_from(i + 1).unwrap();
        if n < LASER_LINE || !was.starts_with("G1") {
            assert_eq!(was, now, "line {n}");
        } else {
            let k = 10 + (n - 4);
            assert_eq!(
                now,
                format!(
                    "G1 X{:.3} Y{:.3} F600 S500",
                    f64::from(k) + 1.5,
                    f64::from(k + 10) - 0.75
                ),
                "line {n}"
            );
        }
    }
    // The travel goes to the entry's shifted point: line 27 ended at X33 Y43.
    let (_, entry, target) = start_at(&out).unwrap();
    assert!(
        entry.contains(&"G1 X34.500 Y42.250 F3000 S0".to_owned()),
        "{entry:?}"
    );
    assert_eq!(target, mm2(34.5, 42.25));
    // The controller is written nothing: no offset, no zero, no work system.
    let all = entry.join("\n");
    for word in ["G10", "G92", "G54", "G28", "G30"] {
        assert!(!all.contains(word), "{word}: {all}");
    }
    // The list stores the owner's text, not the shifted one.
    let stored = m
        .stored_texts()
        .into_iter()
        .find(|(job, _)| *job == id())
        .map(|(_, text)| text.to_string());
    assert_eq!(stored.as_deref(), Some(text.as_str()));
    // The log carries the point, the head and the shift.
    let reference = out
        .list_log
        .iter()
        .find_map(|l| match l {
            ListLog::Continued { confirmed, .. } => confirmed.reference,
            _ => None,
        })
        .unwrap();
    assert_eq!(reference.point, mm2(10.0, 20.0));
    assert_eq!(reference.machine, mm2(11.5, 19.25));
    assert_eq!(reference.shift, mm2(1.5, -0.75));
}

#[test]
fn the_first_burn_after_the_entry_lands_on_the_confirmed_point() {
    // The reference point was the first burn's start (10, 20); the job continues further on, but
    // the same shift puts every line where the workpiece is: the burn of line 5 would start at
    // the confirmed head position.
    let text = laser_text();
    let mut m = laser_moved();
    continue_at(&mut m, LASER_LINE, None, &[[11.5, 19.25]]);
    let sent = sent_text(&m);
    // Line 28 is the move from (33, 43) to (34, 44); shifted, it ends at (35.5, 43.25) and the
    // entry started it from (34.5, 42.25): the same segment, moved by the shift.
    let line = sent.lines().nth(27).unwrap();
    assert_eq!(line, "G1 X35.500 Y43.250 F600 S500");
    let was = text.lines().nth(27).unwrap();
    assert_eq!(was, "G1 X34.000 Y44.000 F600 S500");
}

#[test]
fn a_head_that_is_not_on_the_confirmed_point_is_refused() {
    let mut m = laser_moved();
    // The owner confirmed (11.5, 19.25) and then jogged on.
    move_head(&mut m, [11.52, 19.25, -5.0], [0.0; 3]);
    let out = continue_at(&mut m, LASER_LINE, None, &[[11.5, 19.25]]);
    assert_eq!(
        error_of(&out),
        Some((
            ErrorCode::WrongState,
            "Head moved from the reference point".into()
        ))
    );
    assert_eq!(m.state(), State::Idle);
    // Within a hundredth it holds.
    move_head(&mut m, [11.505, 19.255, -5.0], [0.0; 3]);
    let out = continue_at(&mut m, LASER_LINE, None, &[[11.5, 19.25]]);
    assert_eq!(error_of(&out), None);
}

#[test]
fn a_shift_within_a_hundredth_sends_the_text_as_it_is() {
    let text = laser_text();
    let mut m = interrupted(&text, JobMode::Laser, [0.0; 3], [0.0; 3]);
    move_head(&mut m, [10.004, 20.004, -5.0], [0.0; 3]);
    let out = continue_at(&mut m, LASER_LINE, None, &[[10.004, 20.004]]);
    assert_eq!(error_of(&out), None);
    assert_eq!(sent_text(&m), text);
    let (_, entry, _) = start_at(&out).unwrap();
    assert!(entry.contains(&"G1 X33.000 Y43.000 F3000 S0".to_owned()));
}

// ---- the offset changed under a laser job ----

#[test]
fn a_changed_offset_opens_the_reference_step_and_an_unmoved_workpiece_is_still_put_right() {
    let text = laser_text();
    // Somebody wrote the work offset (+2 in X) after the stop; the workpiece did not move.
    let mut m = interrupted(&text, JobMode::Laser, [0.0; 3], [2.0, 0.0, 0.0]);
    let row = shown(&m);
    assert_eq!(row.offset_change.len(), 1);
    assert_eq!(
        row.restart_cause, None,
        "a changed offset is a step, not a cause"
    );
    let out = continue_at(&mut m, LASER_LINE, None, &[]);
    assert_eq!(
        error_of(&out),
        Some((ErrorCode::WrongState, "Work offset changed".into()))
    );
    // The head is jogged onto the burned mark: machine = where the point ran, X10 Y20.
    move_head(&mut m, [10.0, 20.0, -5.0], [2.0, 0.0, 0.0]);
    let out = continue_at(&mut m, LASER_LINE, None, &[[10.0, 20.0]]);
    assert_eq!(error_of(&out), None);
    // The text frame moved by -2, so every line lands where it burned before.
    assert_eq!(
        sent_text(&m).lines().nth(27).unwrap(),
        "G1 X32.000 Y44.000 F600 S500"
    );
    let (_, entry, _) = start_at(&out).unwrap();
    assert!(
        entry.contains(&"G1 X31.000 Y43.000 F3000 S0".to_owned()),
        "{entry:?}"
    );
    // The offset change is in the log with the old and the new offset.
    assert!(out.list_log.iter().any(|l| matches!(
        l,
        ListLog::Continued { confirmed, .. } if confirmed.workpiece.is_some()
    )));
}

// ---- criterion 26: a second interruption ----

/// Starts the continue, reaches the line, runs on and stops: the job is interrupted again.
fn stop_again(m: &mut Machine, at_line: u32) {
    m.handle(Event::EntryReached);
    m.handle(Event::Progress {
        line: at_line,
        elapsed_ms: 100,
    });
    send(m, Message::Stop);
}

#[test]
fn a_second_interruption_keeps_the_shift_and_a_workpiece_in_place_applies_it_again() {
    let text = laser_text();
    let mut m = laser_moved();
    continue_at(&mut m, LASER_LINE, None, &[[11.5, 19.25]]);
    stop_again(&mut m, 40);
    let stored = m.stored().waiting[0].clone();
    assert_eq!(
        stored.turn,
        Some(Rigid {
            turn: curvyo_connector_core::Turn::IDENTITY,
            shift: mm2(1.5, -0.75)
        })
    );
    assert_eq!(stored.run_offset, Some(mm2(0.0, 0.0)));
    assert_eq!(stored.sha256, sha256_hex(&text), "the owner's text");
    assert_eq!(shown(&m).turn, stored.turn);
    // Continue job with "Workpiece in place": no confirm, the same shift again.
    let row = shown(&m);
    let line = row.restart_line.unwrap();
    assert_eq!(row.restart_cause, None);
    let out = continue_at(&mut m, line, None, &[]);
    assert_eq!(error_of(&out), None);
    let sent = sent_text(&m);
    let k = 10 + (line - 4);
    assert_eq!(
        sent.lines()
            .nth(usize::try_from(line - 1).unwrap())
            .unwrap(),
        format!(
            "G1 X{:.3} Y{:.3} F600 S500",
            f64::from(k) + 1.5,
            f64::from(k + 10) - 0.75
        )
    );
}

#[test]
fn a_new_confirm_replaces_the_old_shift_measured_from_the_original_point() {
    let text = laser_text();
    let mut m = laser_moved();
    continue_at(&mut m, LASER_LINE, None, &[[11.5, 19.25]]);
    stop_again(&mut m, 40);
    let line = shown(&m).restart_line.unwrap();
    // The workpiece moved again; the head is on the same mark at (12, 19).
    move_head(&mut m, [12.0, 19.0, -5.0], [0.0; 3]);
    let out = continue_at(&mut m, line, None, &[[12.0, 19.0]]);
    assert_eq!(error_of(&out), None);
    let k = 10 + (line - 4);
    assert_eq!(
        sent_text(&m)
            .lines()
            .nth(usize::try_from(line - 1).unwrap())
            .unwrap(),
        // (2.0, -1.0) from the original point, not 1.5 + 2.0.
        format!(
            "G1 X{:.3} Y{:.3} F600 S500",
            f64::from(k) + 2.0,
            f64::from(k + 10) - 1.0
        )
    );
    let reference = out
        .list_log
        .iter()
        .find_map(|l| match l {
            ListLog::Continued { confirmed, .. } => confirmed.reference,
            _ => None,
        })
        .unwrap();
    assert_eq!(reference.shift, mm2(2.0, -1.0));
    stop_again(&mut m, 41);
    assert_eq!(
        m.stored().waiting[0].turn,
        Some(Rigid {
            turn: curvyo_connector_core::Turn::IDENTITY,
            shift: mm2(2.0, -1.0)
        })
    );
    let _ = text;
}

#[test]
fn a_confirm_on_an_unmoved_workpiece_under_a_changed_offset_still_applies_on_the_next_continue() {
    // The offset was written (+2 X) and the workpiece did not move: d is 0. The run stops again;
    // the stored offset is now the live one, nothing "changed", yet the text still lives in the
    // original frame and is moved by run_offset - live.
    let text = laser_text();
    let mut m = interrupted(&text, JobMode::Laser, [0.0; 3], [2.0, 0.0, 0.0]);
    move_head(&mut m, [10.0, 20.0, -5.0], [2.0, 0.0, 0.0]);
    continue_at(&mut m, LASER_LINE, None, &[[10.0, 20.0]]);
    stop_again(&mut m, 40);
    assert_eq!(
        m.stored().waiting[0].turn,
        Some(Rigid {
            turn: curvyo_connector_core::Turn::IDENTITY,
            shift: mm2(0.0, 0.0)
        })
    );
    let row = shown(&m);
    assert_eq!(row.offset_change, []);
    let line = row.restart_line.unwrap();
    let out = continue_at(&mut m, line, None, &[]);
    assert_eq!(error_of(&out), None);
    let k = 10 + (line - 4);
    assert_eq!(
        sent_text(&m)
            .lines()
            .nth(usize::try_from(line - 1).unwrap())
            .unwrap(),
        format!(
            "G1 X{:.3} Y{:.3} F600 S500",
            f64::from(k) - 2.0,
            f64::from(k + 10)
        )
    );
}

// ---- lines that cannot be shifted ----

#[test]
fn a_line_that_cannot_be_shifted_refuses_the_continue_and_names_the_line() {
    let text = laser_text().replace("G1 X40.000 Y50.000", "G92 X40.000 Y50.000");
    let mut m = interrupted(&text, JobMode::Laser, [0.0; 3], [0.0; 3]);
    move_head(&mut m, [11.5, 19.25, -5.0], [0.0; 3]);
    let out = continue_at(&mut m, LASER_LINE, None, &[[11.5, 19.25]]);
    assert_eq!(
        error_of(&out),
        Some((ErrorCode::WrongState, "Cannot shift line 34: G92".into()))
    );
    assert_eq!(m.state(), State::Idle);
}

#[test]
fn a_shifted_line_over_the_longest_length_refuses_the_continue_before_the_first_byte() {
    // Line 30 is 79 characters stripped and grows by one digit under the shift.
    let long = format!("G1X99.999Y20.000{}", "Z-1.000".repeat(9));
    assert_eq!(long.len(), 79);
    let mut lines: Vec<String> = laser_text().lines().map(str::to_owned).collect();
    lines[29] = long;
    let text = lines.join("\n") + "\n";
    let mut m = interrupted(&text, JobMode::Laser, [0.0; 3], [0.0; 3]);
    move_head(&mut m, [11.5, 19.25, -5.0], [0.0; 3]);
    let out = continue_at(&mut m, LASER_LINE, None, &[[11.5, 19.25]]);
    assert_eq!(
        error_of(&out),
        Some((
            ErrorCode::WrongState,
            "Cannot shift line 30: Longer than 79 characters".into()
        ))
    );
    assert!(start_at(&out).is_none());
}

#[test]
fn a_g91_passage_and_a_g53_line_are_not_shifted() {
    let mut lines: Vec<String> = laser_text().lines().map(str::to_owned).collect();
    lines[29] = "G91".into();
    lines[30] = "G1 X1.000 Y1.000 F600 S500".into();
    lines[31] = "G90".into();
    lines[32] = "G53 G0 X-5.000 Y-5.000".into();
    let text = lines.join("\n") + "\n";
    let mut m = interrupted(&text, JobMode::Laser, [0.0; 3], [0.0; 3]);
    move_head(&mut m, [11.5, 19.25, -5.0], [0.0; 3]);
    // The two lines that are no moves put today's restart line two moves earlier.
    let line = shown(&m).restart_line.unwrap();
    assert!(line < 30);
    let out = continue_at(&mut m, line, None, &[[11.5, 19.25]]);
    assert_eq!(error_of(&out), None);
    let sent = sent_text(&m);
    let sent: Vec<&str> = sent.lines().collect();
    assert_eq!(sent[29], "G91");
    assert_eq!(sent[30], "G1 X1.000 Y1.000 F600 S500");
    assert_eq!(sent[31], "G90");
    assert_eq!(sent[32], "G53 G0 X-5.000 Y-5.000");
    assert_eq!(sent[33], "G1 X41.500 Y49.250 F600 S500");
}

// ---- the stored entry (adrs X5, X11): `list.json` keeps the original place and the shift ----

#[test]
fn the_stored_entry_keeps_the_run_offset_and_the_shift_and_an_older_file_still_loads() {
    let text = laser_text();
    let mut m = laser_moved();
    continue_at(&mut m, LASER_LINE, None, &[[11.5, 19.25]]);
    stop_again(&mut m, 40);
    let stored = m.stored().waiting[0].clone();
    let json = serde_json::to_value(&stored).unwrap();
    assert_eq!(json["run_offset"], serde_json::json!([0.0, 0.0]));
    assert_eq!(json["turn"], serde_json::json!({ "shift": [1.5, -0.75] }));
    // A `list.json` of slice 1 has neither.
    let mut old = json.clone();
    old.as_object_mut().unwrap().remove("run_offset");
    old.as_object_mut().unwrap().remove("turn");
    let loaded: Entry = serde_json::from_value(old).unwrap();
    assert_eq!((loaded.run_offset, loaded.turn), (None, None));
    // A restored entry without them uses the offset it stopped with, and a mill entry is stored
    // without a shift.
    let mut again = Machine::new(Options::default());
    again.handle(Event::ControllerConnected);
    again.restore(vec![Item {
        entry: loaded,
        text: Arc::from(text.as_str()),
    }]);
    assert_eq!(shown(&again).turn, None);
    let mill = interrupted(&mill_text(), JobMode::Spindle, [0.0; 3], [0.0; 3]);
    let json = serde_json::to_value(&mill.stored().waiting[0]).unwrap();
    assert!(json.get("turn").is_none() && json.get("run_offset").is_none());
}

#[test]
fn the_first_start_of_a_job_fixes_the_work_offset_it_ran_with() {
    let text = laser_text();
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m.handle(Event::MachinePosition {
        machine: mm3([-100.0, -100.0, -5.0]),
        offset: mm3([7.0, 8.0, 0.0]),
    });
    m.handle(Event::Homed);
    send(
        &mut m,
        common::submit(&text, curvyo_connector_core::JobKind::Job),
    );
    send(&mut m, common::chunk(0, &text));
    send(
        &mut m,
        Message::Start {
            job_id: common::job_id(),
        },
    );
    assert_eq!(m.state(), State::Running);
    m.handle(Event::Progress {
        line: 20,
        elapsed_ms: 10,
    });
    send(&mut m, Message::Stop);
    let stored = m.stored().waiting[0].clone();
    assert_eq!(stored.run_offset, Some(mm2(7.0, 8.0)));
}

// ---- a job in a work system other than G54 (adrs X6, 2026-12-23) ----

#[test]
fn a_job_in_g55_keeps_the_changed_offset_as_a_refusal_with_no_step() {
    // The controller reports G54 after a Stop while the entry writes G55: the two offsets cannot
    // be compared, so the row names the cause and a confirm does not go through.
    let text = laser_text().replacen("G90", "G55 G90", 1);
    let mut m = interrupted(&text, JobMode::Laser, [0.0; 3], [2.0, 0.0, 0.0]);
    assert_eq!(
        shown(&m).restart_cause.as_deref(),
        Some("Work offset changed")
    );
    move_head(&mut m, [10.0, 20.0, -5.0], [2.0, 0.0, 0.0]);
    let out = continue_at(&mut m, LASER_LINE, None, &[[10.0, 20.0]]);
    assert_eq!(
        error_of(&out),
        Some((ErrorCode::WrongState, "Work offset changed".into()))
    );
    assert!(start_at(&out).is_none());
}

#[test]
fn a_shift_within_a_hundredth_stores_no_shift_with_the_entry() {
    let text = laser_text();
    let mut m = interrupted(&text, JobMode::Laser, [0.0; 3], [0.0; 3]);
    let reference = shown(&m).reference.unwrap();
    move_head(&mut m, [reference[0].0, reference[1].0, -5.0], [0.0; 3]);
    let out = continue_at(
        &mut m,
        LASER_LINE,
        None,
        &[[reference[0].0, reference[1].0]],
    );
    assert_eq!(error_of(&out), None);
    stop_again(&mut m, 40);
    assert_eq!(m.stored().waiting[0].turn, None);
}
