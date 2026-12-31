//! Tester's acceptance tests for slice 1 step 5 of `specs/bkdk-canonical-machine-interface`:
//! the connector takes canonical jobs (S1-C20 to S1-C26, S1-C38 to S1-C40; ADR 3vpj decisions
//! 1 to 8; adrs.md C11 to C13 and C18). Black-box: the machine, its events and its messages.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines,
    clippy::type_complexity
)]

mod common;

use common::{chunk, fixture, job_id, sha256_hex};
use curvyo_connector_core::canonical::{CanonicalFacts, Family};
use curvyo_connector_core::change_guide::ChangePlan;
use curvyo_connector_core::{
    ControllerCommand, Dialect, EntryPoint, ErrorCode, Event, JobKind, JobMap, JobMode, ListEntry,
    Machine, MapOperation, Message, Options, Output, Peer, RejectReason, Role, State, decode,
    encode,
};

const E1_SPINDLE: &str = "(curvyo canonical 1 spindle)";

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

/// A connected controller that takes `dialect` jobs of `mode`.
fn connected(dialect: Dialect, mode: Option<JobMode>) -> Machine {
    let mut m = Machine::new(Options::default()).speaking(dialect, mode);
    m.handle(Event::ControllerConnected);
    // The controller facts ADR 3vpj decision 3 names: a GRBL with $30 = 1000.
    m.handle(Event::ControllerFacts(CanonicalFacts {
        family: Family::Grbl,
        s_max: Some(1000),
    }));
    m
}

fn send(m: &mut Machine, message: Message) -> Output {
    m.handle(Event::Message(message, owner()))
}

/// Announces `text` (with `sha` as its hash when given) and sends it as one chunk; every
/// message the machine answered, in order.
fn upload_with(
    m: &mut Machine,
    dialect: Dialect,
    mode: Option<JobMode>,
    text: &str,
    sha: Option<String>,
) -> Vec<Message> {
    let announce = Message::SubmitJob {
        job_id: job_id(),
        name: "job.ngc".to_owned(),
        kind: JobKind::Job,
        dialect,
        mode,
        bytes: text.len() as u64,
        sha256: sha.unwrap_or_else(|| sha256_hex(text)),
        step_um: None,
        tools: Vec::new(),
        looped: false,
        replaces: None,
    };
    let mut messages = send(m, announce).messages;
    messages.extend(send(m, chunk(0, text)).messages);
    messages
}

fn upload(m: &mut Machine, dialect: Dialect, mode: Option<JobMode>, text: &str) -> Vec<Message> {
    upload_with(m, dialect, mode, text, None)
}

fn rejection(messages: &[Message]) -> Option<(RejectReason, Option<(u32, String, String)>)> {
    messages.iter().find_map(|msg| match msg {
        Message::JobRejected { reason, detail, .. } => Some((
            *reason,
            detail
                .as_ref()
                .map(|d| (d.line, d.word.clone(), d.text.clone())),
        )),
        _ => None,
    })
}

fn accepted(messages: &[Message]) -> bool {
    messages
        .iter()
        .any(|msg| matches!(msg, Message::JobAccepted { .. }))
}

fn error_of(messages: &[Message]) -> Option<(ErrorCode, String)> {
    messages.iter().find_map(|msg| match msg {
        Message::Error { code, message } => Some((*code, message.clone())),
        _ => None,
    })
}

fn held_text(m: &Machine) -> String {
    m.held_job().expect("a job is held").text.to_string()
}

fn starts(out: &Output) -> usize {
    out.commands
        .iter()
        .filter(|c| matches!(c, ControllerCommand::Start { .. }))
        .count()
}

fn canonical_hello() -> String {
    fixture("canonical/hello_mill.ngc")
}

fn golden_hello() -> String {
    fixture("canonical/hello_mill.mill-grbl.gcode")
}

// ---------------------------------------------------------------- S1-C20

#[test]
fn s1_c20_canonical_mill_job_holds_the_text_the_dialect_job_streams() {
    let ngc = canonical_hello();
    assert!(
        ngc.starts_with(E1_SPINDLE),
        "fixture must begin with the spindle E1 line"
    );
    let mut m = connected(Dialect::Gcode, Some(JobMode::Spindle));
    let told = upload(&mut m, Dialect::Rs274ngc, None, &ngc);
    assert!(accepted(&told), "canonical job not accepted: {told:?}");
    assert_eq!(m.state(), State::Ready);
    assert_eq!(
        held_text(&m),
        golden_hello(),
        "translation differs from the golden"
    );
}

#[test]
fn s1_c20_canonical_job_starts_and_streams_the_translated_text() {
    let ngc = canonical_hello();
    let mut m = connected(Dialect::Gcode, Some(JobMode::Spindle));
    upload(&mut m, Dialect::Rs274ngc, None, &ngc);
    let out = send(&mut m, Message::Start { job_id: job_id() });
    assert_eq!(
        starts(&out),
        1,
        "Start must reach the controller once: {out:?}"
    );
    assert_eq!(held_text(&m), golden_hello());
}

// ---------------------------------------------------------------- S1-C21

#[test]
fn s1_c21_non_ascii_canonical_text_is_rejected_with_not_ascii_and_nothing_held() {
    let ngc = canonical_hello().replace("G21", "G21 \u{e9}");
    let mut m = connected(Dialect::Gcode, Some(JobMode::Spindle));
    let told = upload(&mut m, Dialect::Rs274ngc, None, &ngc);
    assert_eq!(rejection(&told).map(|r| r.0), Some(RejectReason::NotAscii));
    assert!(m.held_job().is_none());
}

#[test]
fn s1_c21_hash_mismatch_is_rejected_and_nothing_held() {
    let ngc = canonical_hello();
    let mut m = connected(Dialect::Gcode, Some(JobMode::Spindle));
    let told = upload_with(&mut m, Dialect::Rs274ngc, None, &ngc, Some("00".repeat(32)));
    assert_eq!(
        rejection(&told).map(|r| r.0),
        Some(RejectReason::HashMismatch)
    );
    assert!(m.held_job().is_none());
}

#[test]
fn s1_c21_text_without_mode_line_is_refused_at_line_one_and_never_guessed() {
    let ngc: String = canonical_hello()
        .lines()
        .skip(1)
        .collect::<Vec<_>>()
        .join("\n");
    let mut m = connected(Dialect::Gcode, Some(JobMode::Spindle));
    let told = upload(&mut m, Dialect::Rs274ngc, None, &ngc);
    let (reason, detail) = rejection(&told).expect("must be rejected");
    assert_eq!(reason, RejectReason::NotCanonical);
    let (line, _word, text) = detail.expect("a detail names the line");
    assert_eq!(line, 1);
    assert!(text.contains("the job mode is missing"), "{text}");
    assert!(m.held_job().is_none());
}

#[test]
fn s1_c21_canonical_3_needs_a_newer_connector() {
    // canonical 2 is read since E6 to E8 (Frage r4q1, S1b-C36)
    let ngc = canonical_hello().replacen(
        "(curvyo canonical 1 spindle)",
        "(curvyo canonical 3 spindle)",
        1,
    );
    let mut m = connected(Dialect::Gcode, Some(JobMode::Spindle));
    let told = upload(&mut m, Dialect::Rs274ngc, None, &ngc);
    let (reason, detail) = rejection(&told).expect("must be rejected");
    assert_eq!(reason, RejectReason::NotCanonical);
    assert!(
        detail
            .unwrap()
            .2
            .contains("canonical 3 needs a newer connector")
    );
    assert!(m.held_job().is_none());
}

#[test]
fn s1_c21_rule_violation_names_its_line_and_word_and_is_not_held() {
    // A G20 (inch) block is not in the subset: the second line of the text.
    let hello = canonical_hello();
    let mut lines: Vec<&str> = hello.lines().collect();
    lines.insert(1, "G20");
    let ngc = lines.join("\n") + "\n";
    let mut m = connected(Dialect::Gcode, Some(JobMode::Spindle));
    let told = upload(&mut m, Dialect::Rs274ngc, None, &ngc);
    let (reason, detail) = rejection(&told).expect("must be rejected");
    assert_eq!(reason, RejectReason::NotCanonical);
    let (line, word, _text) = detail.expect("a detail");
    assert_eq!(line, 2);
    assert!(word.contains("G20"), "word was {word}");
    assert!(m.held_job().is_none());
}

#[test]
fn s1_c21_e1_mode_against_the_controller_laser_state_is_mode_mismatch() {
    // Spindle controller, a laser program (valid laser text) whose E1 line says laser.
    let ngc =
        "(curvyo canonical 1 laser)\nG21 G90 G17 G94\nM4 S0\nG0 X0 Y0\nG1 X10 Y0 S500\nM5\nM2\n";
    let mut m = connected(Dialect::Gcode, Some(JobMode::Spindle));
    let told = upload(&mut m, Dialect::Rs274ngc, None, ngc);
    assert_eq!(
        rejection(&told),
        Some((RejectReason::ModeMismatch, None)),
        "{told:?}"
    );
    assert!(m.held_job().is_none());
}

#[test]
fn s1_c21_mode_field_disagreeing_with_e1_is_mode_mismatch() {
    let ngc = canonical_hello();
    let mut m = connected(Dialect::Gcode, Some(JobMode::Spindle));
    let told = upload(&mut m, Dialect::Rs274ngc, Some(JobMode::Laser), &ngc);
    assert_eq!(
        rejection(&told).map(|r| r.0),
        Some(RejectReason::ModeMismatch)
    );
    assert!(m.held_job().is_none());
}

#[test]
fn s1_c21_a_rejected_canonical_job_never_reaches_the_controller() {
    let ngc = canonical_hello().replace("G21", "G21 \u{e9}");
    let mut m = connected(Dialect::Gcode, Some(JobMode::Spindle));
    let told = upload(&mut m, Dialect::Rs274ngc, None, &ngc);
    let starting = send(&mut m, Message::Start { job_id: job_id() });
    assert!(
        !told
            .iter()
            .any(|x| matches!(x, Message::JobAccepted { .. }))
    );
    assert_eq!(starts(&starting), 0);
}

// ---------------------------------------------------------------- S1-C22

#[test]
fn s1_c22_dialect_text_job_is_held_unchanged() {
    let text = golden_hello();
    let mut m = connected(Dialect::Gcode, Some(JobMode::Spindle));
    let told = upload(&mut m, Dialect::Gcode, Some(JobMode::Spindle), &text);
    assert!(accepted(&told), "{told:?}");
    assert_eq!(held_text(&m), text, "a gcode job must never be translated");
}

#[test]
fn s1_c22_dialect_text_job_with_a_tool_change_word_is_not_translated() {
    // `T2 M6` is dialect text the connector streams as it is; it is not canonical and not refused here.
    let text = "G21\nG90\nG0 Z5\nT2 M6\nG0 Z5\n";
    let mut m = connected(Dialect::Gcode, Some(JobMode::Spindle));
    let told = upload(&mut m, Dialect::Gcode, Some(JobMode::Spindle), text);
    if accepted(&told) {
        assert_eq!(held_text(&m), text);
    } else {
        // An existing line rule may refuse it; it must then not be a NotCanonical refusal.
        assert_ne!(
            rejection(&told).map(|r| r.0),
            Some(RejectReason::NotCanonical)
        );
    }
}

// ---------------------------------------------------------------- S1-C23

#[test]
fn s1_c23_block_map_naming_a_line_the_program_lacks_is_refused_as_a_dialect_map_is() {
    let map = JobMap {
        operations: vec![MapOperation {
            name: "Pocket".to_owned(),
            tool: 1,
            passes: vec![999],
        }],
        references: None,
        marks: None,
    };
    let mut canon = connected(Dialect::Gcode, Some(JobMode::Spindle));
    upload(&mut canon, Dialect::Rs274ngc, None, &canonical_hello());
    let canon_err = error_of(
        &send(
            &mut canon,
            Message::SubmitJobMap {
                job_id: job_id(),
                map: map.clone(),
            },
        )
        .messages,
    );

    let mut dialect = connected(Dialect::Gcode, Some(JobMode::Spindle));
    upload(
        &mut dialect,
        Dialect::Gcode,
        Some(JobMode::Spindle),
        &golden_hello(),
    );
    let dialect_err = error_of(
        &send(
            &mut dialect,
            Message::SubmitJobMap {
                job_id: job_id(),
                map,
            },
        )
        .messages,
    );

    assert!(
        canon_err.is_some(),
        "a map naming a missing line must be refused"
    );
    assert_eq!(
        canon_err, dialect_err,
        "refusal must equal the dialect job's refusal"
    );
}

#[test]
fn s1_c23_block_map_naming_a_line_that_starts_no_block_is_malformed_with_todays_words() {
    // Line 1 is the E1 header; no block starts there.
    let map = JobMap {
        operations: vec![MapOperation {
            name: "Pocket".to_owned(),
            tool: 1,
            passes: vec![1],
        }],
        references: None,
        marks: None,
    };
    let mut m = connected(Dialect::Gcode, Some(JobMode::Spindle));
    upload(&mut m, Dialect::Rs274ngc, None, &canonical_hello());
    let err = error_of(
        &send(
            &mut m,
            Message::SubmitJobMap {
                job_id: job_id(),
                map,
            },
        )
        .messages,
    );
    let (code, text) = err.expect("refused");
    assert_eq!(code, ErrorCode::Malformed);
    assert_eq!(
        text,
        // DECIDED 2026-12-25 (lead, item b): the literal follows `job_map.rs` on main.
        "The map names a line that is no pass of a spindle job or no mark of a laser job."
    );
}

#[test]
fn s1_c23_change_plan_for_a_canonical_job_is_unexpected_message() {
    let plan_msg = decode(&fixture("messages/submit_change_plan.json")).expect("golden decodes");
    let Message::SubmitChangePlan { plan, .. } = plan_msg else {
        panic!("golden is not a SubmitChangePlan");
    };
    let plan: ChangePlan = plan;
    let mut m = connected(Dialect::Gcode, Some(JobMode::Spindle));
    upload(&mut m, Dialect::Rs274ngc, None, &canonical_hello());
    let out = send(
        &mut m,
        Message::SubmitChangePlan {
            job_id: job_id(),
            plan,
        },
    );
    let (code, text) = error_of(&out.messages).expect("refused");
    assert_eq!(code, ErrorCode::UnexpectedMessage);
    assert!(
        text.contains("The connector plans the tool change of a canonical job"),
        "{text}"
    );
}

// ---------------------------------------------------------------- S1-C24, S1-C25

/// Starts the held job, reports `line` as the executing line, loses the controller and
/// reconnects; the entry points the connector proposes for the interrupted job.
fn proposed_at(
    dialect: Dialect,
    mode: Option<JobMode>,
    text: &str,
    line: u32,
) -> (Vec<EntryPoint>, Vec<Message>) {
    // The machine speaks the controller's dialect; `dialect` is the job's.
    let mut m = connected(Dialect::Gcode, mode.or(Some(JobMode::Spindle)));
    upload(&mut m, dialect, mode, text);
    send(&mut m, Message::Start { job_id: job_id() });
    m.handle(Event::Progress {
        line,
        elapsed_ms: 1000,
    });
    m.handle(Event::ControllerLost);
    let back = m.handle(Event::ControllerConnected);
    let mut all = back.messages;
    all.extend(send(&mut m, Message::GetStatus).messages);
    let entries = all
        .iter()
        .rev()
        .find_map(|msg| match msg {
            Message::JobList {
                current, waiting, ..
            } => {
                let first: Option<&ListEntry> = current.as_ref().or_else(|| waiting.first());
                first.map(|e| e.entry_points.clone())
            }
            _ => None,
        })
        .unwrap_or_default();
    (entries, all)
}

#[test]
fn s1_c24_continue_proposals_on_canonical_job_equal_the_dialect_job_at_every_line() {
    let golden = golden_hello();
    let lines = u32::try_from(golden.lines().count()).unwrap();
    let mut offered = 0usize;
    let mut differing = Vec::new();
    for line in 1..=lines {
        let (canon, _) = proposed_at(Dialect::Rs274ngc, None, &canonical_hello(), line);
        let (dialect, _) = proposed_at(Dialect::Gcode, Some(JobMode::Spindle), &golden, line);
        if canon != dialect {
            differing.push(format!(
                "{line}: canonical {:?} dialect {:?}",
                canon.iter().map(|e| e.line).collect::<Vec<_>>(),
                dialect.iter().map(|e| e.line).collect::<Vec<_>>()
            ));
        }
        offered += dialect.len();
    }
    assert!(
        differing.is_empty(),
        "entries differ at interrupt lines (line: proposals): {differing:#?}"
    );
    assert!(
        offered > 0,
        "vacuous: the dialect job offered no entry at any line"
    );
}

#[test]
fn s1_c25_canonical_job_without_a_map_gets_no_refusal_and_no_earlier_or_later() {
    let (entries, all) = proposed_at(Dialect::Rs274ngc, None, &canonical_hello(), 20);
    assert!(
        error_of(&all).is_none(),
        "nothing may be refused for the missing map: {all:?}"
    );
    assert!(
        entries.len() <= 1,
        "without a map there is no Earlier or Later: {entries:?}"
    );
}

// ---------------------------------------------------------------- S1-C38

#[test]
fn s1_c38_rs274ngc_word_and_not_canonical_reason_are_additive_wire_words() {
    let msg = decode(&fixture("messages/submit_job_rs274ngc.json")).expect("golden decodes");
    let frame = encode(&msg).expect("encodes");
    assert!(frame.contains("\"rs274ngc\""), "{frame}");
    let rej = decode(&fixture("messages/job_rejected_not_canonical.json")).expect("golden decodes");
    let frame = encode(&rej).expect("encodes");
    assert!(frame.contains("NotCanonical"), "{frame}");
    assert!(frame.contains("\"detail\""), "{frame}");
}

#[test]
fn s1_c38_every_existing_golden_still_parses_for_an_older_client() {
    let dir = format!("{}/tests/fixtures/messages", env!("CARGO_MANIFEST_DIR"));
    let mut failures = Vec::new();
    let mut count = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "json") {
            count += 1;
            let text = std::fs::read_to_string(&path).unwrap();
            if decode(&text).is_err() {
                failures.push(path.display().to_string());
            }
        }
    }
    assert!(count > 100, "golden directory not read: {count}");
    assert!(failures.is_empty(), "goldens no longer parse: {failures:?}");
}

#[test]
fn s1_c38_an_older_welcome_has_no_formats_field_and_the_new_welcome_does() {
    let old = decode(&fixture("messages/machines_grbl.json")).expect("old golden decodes");
    let old_frame = encode(&old).expect("encodes");
    assert!(
        !old_frame.contains("\"formats\""),
        "an old Welcome gains no field: {old_frame}"
    );
    let new = decode(&fixture("messages/machines_formats.json")).expect("new golden decodes");
    let new_frame = encode(&new).expect("encodes");
    assert!(new_frame.contains("\"formats\""), "{new_frame}");
    assert!(new_frame.contains("\"canonical\""), "{new_frame}");
    assert!(new_frame.contains("\"dialect_keys\""), "{new_frame}");
    for key in [
        "mill-grbl",
        "mill-grblm3",
        "mill-grblstm",
        "mill-grblhal",
        "laser-grbl",
        "laser-grblhal",
    ] {
        assert!(new_frame.contains(key), "dialect_keys lacks {key}");
    }
}

#[test]
fn s1_c38_job_rejected_detail_and_accepted_warnings_and_block_map_decode() {
    for name in ["job_accepted_warnings.json", "submit_job_map_blocks.json"] {
        let msg = decode(&fixture(&format!("messages/{name}"))).expect("golden decodes");
        assert!(encode(&msg).is_ok(), "{name}");
    }
}

// ---------------------------------------------------------------- S1-C39 is checked in the shell
// (format_version and docs/guides/format-features.md unchanged against main). No test here.

// ---------------------------------------------------------------- S1-C40 is checked in the shell
// (no wall-time sleep in the crate; rule unit tests; cargo doc -D warnings). No test here.
