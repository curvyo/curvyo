//! Independent acceptance tests for `specs/x0k2-continue-job` slice 6 on the connector side
//! (criteria 27, 29 to 34; `adrs.md` X12, X13, X15; `ux-notes.md` section 18.1), written from
//! `specification.md` before reading the slice's implementation. Black box: a waiting laser job
//! gets its hand points from `SetJobReference` with the head where the owner jogs it, runs, stops,
//! and the owner's `ContinueJob` is read from the output (`StartAt`: the travel target, the refusal
//! words). The streamed remainder line by line is checked on the virtual GRBL in `curvyo-connector-io`.
//!
//! The oracle below is the spec's own map, written out here: rotation `R` from the two reference
//! points' chord to the two confirmed points' chord, the shift that puts the midpoints together.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::many_single_char_names
)]

use std::fmt::Write as _;
use std::sync::Arc;

use curvyo_connector_core::{
    ControllerCommand, Dialect, Entry, Event, Item, JobMode, Machine, Message, Millimetres,
    Options, Output, Peer, Role, State, StopPoint, TravelBox,
};
use sha2::{Digest, Sha256};
use uuid::Uuid;

fn id() -> Uuid {
    Uuid::from_u128(0x6_0006)
}

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

#[allow(clippy::unnecessary_wraps)]
fn mm(v: [f64; 3]) -> Option<[Millimetres; 3]> {
    Some(v.map(Millimetres))
}

fn mm2(v: [f64; 2]) -> [Millimetres; 2] {
    v.map(Millimetres)
}

fn sha_hex(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        })
}

/// A laser job. Line 1 to 3 are the preamble, line 4 + k burns `X-k Y-5` (so the first burn is at
/// work (0, -5) and line n has work X `-(n - 4)`), line 44 is `M5`. `overrides` replace lines.
fn body(overrides: &[(u32, &str)]) -> String {
    let mut lines: Vec<String> = vec!["G21".into(), "G90".into(), "M4 S0".into()];
    for n in 4..=43u32 {
        lines.push(format!("G1 X-{} Y-5 F600 S500", n - 4));
    }
    lines.push("M5".into());
    for (n, text) in overrides {
        lines[usize::try_from(*n).unwrap() - 1] = text.to_string();
    }
    lines.join("\n") + "\n"
}

fn plain() -> String {
    body(&[])
}

/// A waiting job (`interrupted` None) or an interrupted one stopped at acknowledged line `n`.
fn entry(text: &str, interrupted: Option<u32>) -> Entry {
    Entry {
        job_id: id(),
        name: "sign.gcode".into(),
        lines: u32::try_from(text.lines().count()).unwrap(),
        bytes: text.len() as u64,
        sha256: sha_hex(text),
        dialect: Dialect::Gcode,
        mode: None::<JobMode>,
        sent_by: "Phone".into(),
        run_next_by: None,
        map: None,
        change_plan: None,
        run_offset: None,
        turn: None,
        references: Default::default(),
        interrupted_at: interrupted,
        interrupt_cause: None,
        stop: interrupted.map(|_| StopPoint {
            machine_position: mm([-100.0, -100.0, 0.0]),
            work_offset: mm([0.0; 3]),
            run_from: 1,
            exact: true,
            length: None,
        }),
    }
}

/// A connected, homed laser with the job restored; the head stands at machine (-100, -100).
fn connect(entry: Entry, text: &str) -> Machine {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m.restore(vec![Item {
        entry,
        text: Arc::from(text),
    }]);
    m.handle(Event::MachinePosition {
        machine: mm([-100.0, -100.0, 0.0]),
        offset: mm([0.0; 3]),
    });
    m.handle(Event::Homed);
    m
}

fn waiting(text: &str) -> Machine {
    connect(entry(text, None), text)
}

fn interrupted(text: &str, at: u32) -> Machine {
    connect(entry(text, Some(at)), text)
}

fn head(m: &mut Machine, at: [f64; 2]) {
    m.handle(Event::MachinePosition {
        machine: mm([at[0], at[1], 0.0]),
        offset: mm([0.0; 3]),
    });
}

fn send(m: &mut Machine, message: Message) -> Output {
    m.handle(Event::Message(message, owner()))
}

/// Owner presses **Set reference n** with the head where it stands.
fn set_ref(m: &mut Machine, index: u8) -> Output {
    send(
        m,
        Message::SetJobReference {
            job_id: id(),
            index,
        },
    )
}

/// Jog to `at` and set point `index` there.
fn set_at(m: &mut Machine, index: u8, at: [f64; 2]) -> Output {
    head(m, at);
    set_ref(m, index)
}

fn cont(m: &mut Machine, line: u32, references: &[[f64; 2]]) -> Output {
    send(
        m,
        Message::ContinueJob {
            job_id: id(),
            line,
            workpiece: None,
            references: references.iter().map(|r| mm2(*r)).collect(),
            tool: None,
        },
    )
}

fn refusals(out: &Output) -> Vec<String> {
    out.messages
        .iter()
        .filter_map(|m| match m {
            Message::Error { message, .. } => Some(message.clone()),
            _ => None,
        })
        .collect()
}

fn refusal(out: &Output) -> Option<String> {
    refusals(out).into_iter().next()
}

fn start_at(out: &Output) -> Option<(u32, Vec<String>, [f64; 2])> {
    out.commands.iter().find_map(|c| match c {
        ControllerCommand::StartAt {
            from_line,
            entry,
            target,
            ..
        } => Some((*from_line, entry.clone(), [target[0].0, target[1].0])),
        _ => None,
    })
}

/// Start the held job and let it run to `line`, then stop: the job is interrupted there.
fn run_and_stop(m: &mut Machine, line: u32) {
    let out = send(m, Message::Start { job_id: id() });
    assert!(refusal(&out).is_none(), "start: {:?}", out.messages);
    stop_at(m, line);
}

/// A running job reaches `line` and is stopped there.
fn stop_at(m: &mut Machine, line: u32) {
    m.handle(Event::Progress {
        line,
        elapsed_ms: 1_000,
    });
    send(m, Message::Stop);
    m.handle(Event::Stopped);
}

fn first_row(m: &Machine) -> serde_json::Value {
    match m.job_list() {
        Message::JobList { waiting, .. } => {
            serde_json::to_value(waiting.into_iter().next().expect("a row")).unwrap()
        }
        other => panic!("{other:?}"),
    }
}

fn offered(m: &Machine) -> u32 {
    let row = match m.job_list() {
        Message::JobList { waiting, .. } => waiting
            .into_iter()
            .find(|e| e.interrupted_at.is_some())
            .expect("the interrupted row"),
        other => panic!("{other:?}"),
    };
    let json = serde_json::to_value(row).unwrap();
    u32::try_from(
        json.get("restart_line")
            .and_then(serde_json::Value::as_u64)
            .expect("a restart line"),
    )
    .unwrap()
}

fn numbers(v: &serde_json::Value, out: &mut Vec<f64>) {
    match v {
        serde_json::Value::Number(n) => out.push(n.as_f64().unwrap()),
        serde_json::Value::Array(items) => items.iter().for_each(|i| numbers(i, out)),
        serde_json::Value::Object(map) => map.values().for_each(|i| numbers(i, out)),
        _ => {}
    }
}

/// The numbers under the row's `references` key, in order.
fn listed_references(m: &Machine) -> Vec<f64> {
    let mut out = Vec::new();
    if let Some(v) = first_row(m).get("references") {
        numbers(v, &mut out);
    }
    out
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 0.01
}

fn assert_at(got: [f64; 2], want: [f64; 2], what: &str) {
    assert!(
        near(got[0], want[0]) && near(got[1], want[1]),
        "{what}: got {got:?}, want {want:?}"
    );
}

/// The spec's map: rotation from the chord `P1 P2` to the chord `Q1 Q2`, and the shift that puts
/// the midpoints together (`adrs.md` X13). Written out again here as the test's oracle.
#[derive(Clone, Copy, Debug)]
struct Oracle {
    c: f64,
    s: f64,
    t: [f64; 2],
}

fn mid(p: [[f64; 2]; 2]) -> [f64; 2] {
    [
        f64::midpoint(p[0][0], p[1][0]),
        f64::midpoint(p[0][1], p[1][1]),
    ]
}

fn rot(c: f64, s: f64, w: [f64; 2]) -> [f64; 2] {
    [c * w[0] - s * w[1], s * w[0] + c * w[1]]
}

fn fit(p: [[f64; 2]; 2], q: [[f64; 2]; 2]) -> Oracle {
    let a = [p[1][0] - p[0][0], p[1][1] - p[0][1]];
    let b = [q[1][0] - q[0][0], q[1][1] - q[0][1]];
    let la = libm::hypot(a[0], a[1]);
    let lb = libm::hypot(b[0], b[1]);
    let c = (a[0] * b[0] + a[1] * b[1]) / (la * lb);
    let s = (a[0] * b[1] - a[1] * b[0]) / (la * lb);
    let rm = rot(c, s, mid(p));
    let mq = mid(q);
    Oracle {
        c,
        s,
        t: [mq[0] - rm[0], mq[1] - rm[1]],
    }
}

fn apply(o: Oracle, w: [f64; 2]) -> [f64; 2] {
    let r = rot(o.c, o.s, w);
    [r[0] + o.t[0], r[1] + o.t[1]]
}

/// The work XY of the default body's line `n` (line 4 + k is `X-k Y-5`).
fn work(line: u32) -> [f64; 2] {
    [-(f64::from(line) - 4.0), -5.0]
}

/// Where the travel to the entry goes: the position before its line (the end of the line before,
/// as today's restart travels), which is the start of the entry's own move.
fn entry_point(line: u32) -> [f64; 2] {
    work(line - 1)
}

/// The hand points of the tests: P1 (-100, -100), P2 (-80, -100), a chord of 20 mm along +X.
const P: [[f64; 2]; 2] = [[-100.0, -100.0], [-80.0, -100.0]];

/// Set both points by hand on a waiting job (criterion 27), then return the machine.
fn with_points(text: &str) -> Machine {
    let mut m = waiting(text);
    assert!(refusal(&set_at(&mut m, 1, P[0])).is_none());
    assert!(refusal(&set_at(&mut m, 2, P[1])).is_none());
    m
}

// ---------------------------------------------------------------------------------------------
// Criterion 27: Set reference 1 and 2 in the Jog tab store the head's machine XY for the job that
// Start would start next; a press replaces; refusals name their cause; each press is logged.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_s6_c27_set_reference_one_on_a_waiting_job_stores_the_head_position() {
    let mut m = waiting(&plain());
    let out = set_at(&mut m, 1, [-100.0, -100.0]);
    assert!(refusal(&out).is_none(), "{:?}", out.messages);
    let refs = listed_references(&m);
    assert!(
        refs.iter().any(|v| near(*v, -100.0)),
        "the stored point is listed: {refs:?}"
    );
}

#[test]
fn x0k2_s6_c27_the_point_is_taken_from_the_controller_not_from_the_message() {
    // The message carries no position at all: the stored point follows the head, not an app value.
    let mut m = waiting(&plain());
    head(&mut m, [-90.0, -60.0]);
    let out = set_ref(&mut m, 1);
    assert!(refusal(&out).is_none(), "{:?}", out.messages);
    let refs = listed_references(&m);
    assert!(
        refs.iter().any(|v| near(*v, -90.0)) && refs.iter().any(|v| near(*v, -60.0)),
        "the head's XY is stored: {refs:?}"
    );
}

#[test]
fn x0k2_s6_c27_a_second_press_on_the_same_number_replaces_the_point() {
    let mut m = waiting(&plain());
    assert!(refusal(&set_at(&mut m, 1, [-100.0, -100.0])).is_none());
    assert!(refusal(&set_at(&mut m, 1, [-90.0, -60.0])).is_none());
    let refs = listed_references(&m);
    assert!(
        refs.iter().any(|v| near(*v, -90.0)) && refs.iter().any(|v| near(*v, -60.0)),
        "the second press is stored: {refs:?}"
    );
    assert!(
        !refs.iter().any(|v| near(*v, -100.0)),
        "the first press is gone: {refs:?}"
    );
}

#[test]
fn x0k2_s6_c27_a_point_within_10_mm_of_the_other_is_refused_with_its_cause() {
    let mut m = waiting(&plain());
    assert!(refusal(&set_at(&mut m, 1, [-100.0, -100.0])).is_none());
    let out = set_at(&mut m, 2, [-95.0, -100.0]);
    let r = refusal(&out).expect("refused");
    assert!(r.contains("Too close to reference 1"), "{r}");
}

#[test]
fn x0k2_s6_c27_a_point_just_outside_10_mm_is_accepted() {
    let mut m = waiting(&plain());
    assert!(refusal(&set_at(&mut m, 1, [-100.0, -100.0])).is_none());
    let out = set_at(&mut m, 2, [-89.0, -100.0]);
    assert!(refusal(&out).is_none(), "11 mm apart: {:?}", out.messages);
}

#[test]
fn x0k2_s6_c27_moving_point_one_close_to_point_two_names_reference_two() {
    // Edge: the other point is the second one; the refusal names the other number.
    let mut m = waiting(&plain());
    assert!(refusal(&set_at(&mut m, 1, [-100.0, -100.0])).is_none());
    assert!(refusal(&set_at(&mut m, 2, [-80.0, -100.0])).is_none());
    let r = refusal(&set_at(&mut m, 1, [-85.0, -100.0])).expect("refused");
    assert!(r.contains("Too close to reference 2"), "{r}");
}

#[test]
fn x0k2_s6_c27_after_the_job_started_the_points_are_refused() {
    let text = plain();
    let mut m = interrupted(&text, 43);
    let r = refusal(&set_at(&mut m, 1, [-100.0, -100.0])).expect("refused");
    assert!(r.contains("The job has started"), "{r}");
}

#[test]
fn x0k2_s6_c27_an_index_other_than_one_or_two_is_refused() {
    let mut m = waiting(&plain());
    head(&mut m, [-100.0, -100.0]);
    assert!(refusal(&set_ref(&mut m, 0)).is_some(), "index 0");
    assert!(refusal(&set_ref(&mut m, 3)).is_some(), "index 3");
    assert!(listed_references(&m).is_empty(), "nothing stored");
}

#[test]
fn x0k2_s6_c27_a_member_cannot_set_a_point() {
    let mut m = waiting(&plain());
    head(&mut m, [-100.0, -100.0]);
    let out = m.handle(Event::Message(
        Message::SetJobReference {
            job_id: id(),
            index: 1,
        },
        Peer::new("Phone", Role::Member),
    ));
    assert!(refusal(&out).is_some(), "{:?}", out.messages);
    assert!(listed_references(&m).is_empty(), "nothing stored");
}

// ---------------------------------------------------------------------------------------------
// Criterion 29: the two confirms must match the marks' distance within 0.5 mm; otherwise the
// cause names the difference, and nothing starts.
// ---------------------------------------------------------------------------------------------

fn start_with_confirms(m: &mut Machine, q: [[f64; 2]; 2]) -> Output {
    let line = offered(m);
    head(m, q[1]);
    cont(m, line, &[q[0], q[1]])
}

#[test]
fn x0k2_s6_c29_a_pair_1_2_mm_further_apart_than_the_marks_is_refused_with_the_words() {
    let mut m = with_points(&body(&[]));
    run_and_stop(&mut m, 43);
    let out = start_with_confirms(&mut m, [[0.0, 0.0], [21.2, 0.0]]);
    let r = refusal(&out).expect("refused");
    assert!(r.contains("1.20 mm further apart than the marks"), "{r}");
    assert!(start_at(&out).is_none(), "nothing starts");
}

#[test]
fn x0k2_s6_c29_a_pair_closer_together_is_refused_with_the_words() {
    let mut m = with_points(&body(&[]));
    run_and_stop(&mut m, 43);
    let out = start_with_confirms(&mut m, [[0.0, 0.0], [18.8, 0.0]]);
    let r = refusal(&out).expect("refused");
    assert!(r.contains("closer together than the marks"), "{r}");
    assert!(start_at(&out).is_none());
}

#[test]
fn x0k2_s6_c29_a_difference_of_0_4_mm_is_within_the_match() {
    let mut m = with_points(&body(&[]));
    run_and_stop(&mut m, 43);
    let out = start_with_confirms(&mut m, [[0.0, 0.0], [20.4, 0.0]]);
    assert!(refusal(&out).is_none(), "{:?}", out.messages);
    assert!(start_at(&out).is_some());
}

#[test]
fn x0k2_s6_c29_a_difference_of_0_6_mm_is_refused() {
    let mut m = with_points(&body(&[]));
    run_and_stop(&mut m, 43);
    let out = start_with_confirms(&mut m, [[0.0, 0.0], [20.6, 0.0]]);
    let r = refusal(&out).expect("refused");
    assert!(r.contains("0.60 mm further apart"), "{r}");
}

#[test]
fn x0k2_s6_c29_two_confirms_on_one_spot_are_refused_without_a_panic() {
    // Edge: zero length chord cannot give an angle; it is a distance cause, not a crash.
    let mut m = with_points(&body(&[]));
    run_and_stop(&mut m, 43);
    let out = start_with_confirms(&mut m, [[5.0, 5.0], [5.0, 5.0]]);
    let r = refusal(&out).expect("refused");
    assert!(r.contains("closer together"), "{r}");
    assert!(start_at(&out).is_none());
}

// ---------------------------------------------------------------------------------------------
// Criteria 30 and 31: the connector's own travel to the entry goes through the turned map; a turn
// of any angle is accepted (no refusal, no limit on the angle).
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_s6_c30_the_travel_to_the_entry_goes_to_the_turned_point() {
    let mut m = with_points(&plain());
    run_and_stop(&mut m, 43);
    let line = offered(&m);
    // A 90 degree turn about the midpoint, the midpoints meet at (0, 10).
    let q = [[0.0, 0.0], [0.0, 20.0]];
    let out = start_with_confirms(&mut m, q);
    assert!(refusal(&out).is_none(), "{:?}", out.messages);
    let (_, entry, target) = start_at(&out).expect("starts");
    assert_at(
        target,
        apply(fit(P, q), entry_point(line)),
        "travel to the turned entry",
    );
    // Nothing is written to the controller: only the start, and no offset word in its lines.
    for l in &entry {
        for word in ["G10", "G92", "G54"] {
            assert!(!l.contains(word), "{word} in {l:?}");
        }
    }
    assert!(
        out.commands
            .iter()
            .all(|c| matches!(c, ControllerCommand::StartAt { .. })),
        "only the start: {:?}",
        out.commands
    );
}

#[test]
fn x0k2_s6_c30_the_turn_moves_the_entry_off_its_untouched_place() {
    // Without the turn the travel would go to the work point; with the 90 degree turn it does not.
    let mut m = with_points(&plain());
    run_and_stop(&mut m, 43);
    let line = offered(&m);
    let q = [[0.0, 0.0], [0.0, 20.0]];
    let out = start_with_confirms(&mut m, q);
    let (_, _, target) = start_at(&out).expect("starts");
    let untouched = entry_point(line);
    assert!(
        !near(target[0], untouched[0]) || !near(target[1], untouched[1]),
        "turned: {target:?}, work {untouched:?}"
    );
}

#[test]
fn x0k2_s6_c31_a_turn_of_150_degrees_is_accepted_and_maps_the_entry() {
    let mut m = with_points(&plain());
    run_and_stop(&mut m, 43);
    let line = offered(&m);
    let q = [[0.0, 0.0], [-17.320_508_075_688_77, 10.0]];
    let out = start_with_confirms(&mut m, q);
    assert!(refusal(&out).is_none(), "any angle: {:?}", out.messages);
    let (_, _, target) = start_at(&out).expect("starts");
    assert_at(
        target,
        apply(fit(P, q), entry_point(line)),
        "150 degree travel",
    );
}

#[test]
fn x0k2_s6_c31_a_tiny_turn_of_half_a_degree_is_accepted() {
    let mut m = with_points(&plain());
    run_and_stop(&mut m, 43);
    let q0 = 0.5_f64 * (core::f64::consts::PI / 180.0);
    let q = [[0.0, 0.0], [20.0 * libm::cos(q0), 20.0 * libm::sin(q0)]];
    let out = start_with_confirms(&mut m, q);
    assert!(refusal(&out).is_none(), "{:?}", out.messages);
    assert!(start_at(&out).is_some());
}

// ---------------------------------------------------------------------------------------------
// Criterion 32: a line that cannot be turned refuses Start with the line and the word; a turned
// remainder that leaves a known travel refuses with the axis. Nothing is started.
// ---------------------------------------------------------------------------------------------

fn refused_with_turn(text: &str) -> String {
    let mut m = with_points(text);
    run_and_stop(&mut m, 43);
    let out = start_with_confirms(&mut m, [[0.0, 0.0], [0.0, 20.0]]);
    assert!(
        start_at(&out).is_none(),
        "nothing starts: {:?}",
        out.messages
    );
    refusal(&out).expect("a refusal")
}

#[test]
fn x0k2_s6_c32_an_arc_in_g18_is_refused_naming_the_line_and_the_word() {
    let text = body(&[(35, "G18"), (36, "G2 X-32 Y-5 R2")]);
    let r = refused_with_turn(&text);
    assert!(r.contains("Cannot turn line"), "{r}");
    assert!(r.contains("G18"), "{r}");
    assert!(r.contains("35") || r.contains("36"), "names the line: {r}");
}

#[test]
fn x0k2_s6_c32_an_arc_in_g19_is_refused() {
    let text = body(&[(35, "G19"), (36, "G2 X-32 Y-5 R2")]);
    let r = refused_with_turn(&text);
    assert!(r.contains("Cannot turn line") && r.contains("G19"), "{r}");
}

#[test]
fn x0k2_s6_c32_g92_is_refused() {
    let r = refused_with_turn(&body(&[(33, "G92 X0 Y0")]));
    assert!(r.contains("Cannot turn line") && r.contains("G92"), "{r}");
}

#[test]
fn x0k2_s6_c32_g10_with_x_is_refused() {
    let r = refused_with_turn(&body(&[(33, "G10 L20 P1 X5")]));
    assert!(r.contains("Cannot turn line") && r.contains("G10"), "{r}");
}

#[test]
fn x0k2_s6_c32_g28_with_x_is_refused() {
    let r = refused_with_turn(&body(&[(33, "G28 X0")]));
    assert!(r.contains("Cannot turn line") && r.contains("G28"), "{r}");
}

#[test]
fn x0k2_s6_c32_g28_with_z_only_is_not_refused() {
    let mut m = with_points(&body(&[(33, "G28 Z0")]));
    run_and_stop(&mut m, 43);
    let out = start_with_confirms(&mut m, [[0.0, 0.0], [0.0, 20.0]]);
    assert!(refusal(&out).is_none(), "{:?}", out.messages);
    assert!(start_at(&out).is_some());
}

#[test]
fn x0k2_s6_c32_a_line_over_79_characters_after_the_turn_is_refused() {
    // Over 79 characters both as written (107) and as streamed without spaces (about 93), so the
    // turned line is refused whichever form the 79 limit counts.
    let long = format!("G1 X-33{}", " F600".repeat(20));
    let r = refused_with_turn(&body(&[(33, &long)]));
    assert!(r.contains("Cannot turn line"), "{r}");
}

#[test]
fn x0k2_s6_c32_a_short_line_with_both_axes_is_not_refused() {
    // Control for the line length edge: the same kind of line, short and complete.
    let mut m = with_points(&body(&[(33, "G1 X-33 Y-5 F600")]));
    run_and_stop(&mut m, 43);
    let out = start_with_confirms(&mut m, [[0.0, 0.0], [0.0, 20.0]]);
    assert!(refusal(&out).is_none(), "{:?}", out.messages);
}

#[test]
fn x0k2_s6_c32_a_remainder_leaving_a_known_travel_is_refused_on_the_axis() {
    let mut m = with_points(&plain());
    m.handle(Event::Travel(Some(TravelBox::new(
        [50.0, 50.0],
        [false, false],
    ))));
    run_and_stop(&mut m, 43);
    // The head moved 500 mm along +X: the whole turned remainder leaves the travel on X.
    let out = start_with_confirms(&mut m, [[400.0, -100.0], [420.0, -100.0]]);
    let r = refusal(&out).expect("refused");
    assert!(r.contains("leaves the travel on X"), "{r}");
    assert!(start_at(&out).is_none());
}

#[test]
fn x0k2_s6_c32_without_a_known_travel_the_same_remainder_is_not_refused_for_travel() {
    let mut m = with_points(&plain());
    run_and_stop(&mut m, 43);
    let out = start_with_confirms(&mut m, [[400.0, -100.0], [420.0, -100.0]]);
    assert!(
        refusal(&out).is_none_or(|r| !r.contains("leaves the travel")),
        "{:?}",
        out.messages
    );
}

#[test]
fn x0k2_s6_c32_a_refusal_leaves_the_job_not_running() {
    let mut m = with_points(&body(&[(33, "G92 X0 Y0")]));
    run_and_stop(&mut m, 43);
    let _ = start_with_confirms(&mut m, [[0.0, 0.0], [0.0, 20.0]]);
    assert_ne!(m.state(), State::Running, "a refused start does not run");
}

// ---------------------------------------------------------------------------------------------
// Criterion 33: the turn stays with the entry; Continue with no new confirm applies it again; a
// new pair replaces it, measured from the original points, never stacked on the old map.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_s6_c33_a_second_interruption_applies_the_stored_turn_without_new_confirms() {
    let mut m = with_points(&plain());
    run_and_stop(&mut m, 43);
    let q = [[0.0, 0.0], [0.0, 20.0]];
    assert!(refusal(&start_with_confirms(&mut m, q)).is_none());
    stop_at(&mut m, 43);
    let line = offered(&m);
    let out = cont(&mut m, line, &[]);
    assert!(refusal(&out).is_none(), "{:?}", out.messages);
    let (_, _, target) = start_at(&out).expect("starts with the stored turn");
    assert_at(
        target,
        apply(fit(P, q), entry_point(line)),
        "the turn applied again",
    );
}

#[test]
fn x0k2_s6_c33_a_new_pair_replaces_the_turn_and_is_not_stacked() {
    let mut m = with_points(&plain());
    run_and_stop(&mut m, 43);
    assert!(refusal(&start_with_confirms(&mut m, [[0.0, 0.0], [0.0, 20.0]])).is_none());
    stop_at(&mut m, 43);
    let line = offered(&m);
    // A new pair without turn: 20 mm along +X from the origin. Measured from the original points,
    // it is a pure shift; a stacked map would turn the points by the old 90 degrees as well.
    let q = [[0.0, 0.0], [20.0, 0.0]];
    let out = start_with_confirms(&mut m, q);
    assert!(refusal(&out).is_none(), "{:?}", out.messages);
    let (_, _, target) = start_at(&out).expect("starts");
    assert_at(
        target,
        apply(fit(P, q), entry_point(line)),
        "replaced, not stacked",
    );
}

// ---------------------------------------------------------------------------------------------
// Criterion 34: an entry without two points is criterion 14's one point: a shift, no turn.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_s6_c34_one_point_shifts_only_from_the_first_burn() {
    // Foreign or marks-off job: no points stored. One confirm at the first burn's position.
    let text = plain();
    let mut m = interrupted(&text, 43);
    let line = offered(&m);
    let q = [10.0, 20.0];
    head(&mut m, q);
    let out = cont(&mut m, line, &[q]);
    assert!(refusal(&out).is_none(), "{:?}", out.messages);
    let (_, _, target) = start_at(&out).expect("starts");
    // The first burn is at work (0, -5): the shift is (10, 25); no turn.
    let shift = [q[0] - 0.0, q[1] - (-5.0)];
    assert_at(
        target,
        [
            entry_point(line)[0] + shift[0],
            entry_point(line)[1] + shift[1],
        ],
        "a shift only",
    );
}

#[test]
fn x0k2_s6_c34_without_any_confirm_and_no_move_the_start_is_as_today() {
    let text = plain();
    let mut m = interrupted(&text, 43);
    let line = offered(&m);
    let out = cont(&mut m, line, &[]);
    assert!(refusal(&out).is_none(), "{:?}", out.messages);
    let (_, _, target) = start_at(&out).expect("starts");
    assert_at(target, entry_point(line), "no shift without a confirm");
}

#[test]
fn x0k2_s6_c33_the_stored_turn_survives_a_second_stop_on_the_row() {
    let mut m = with_points(&plain());
    run_and_stop(&mut m, 43);
    assert!(refusal(&start_with_confirms(&mut m, [[0.0, 0.0], [0.0, 20.0]])).is_none());
    stop_at(&mut m, 43);
    let turn = first_row(&m)
        .get("turn")
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    assert!(
        !turn.is_null(),
        "the interrupted row carries the turn: {turn}"
    );
}
