//! Canonical jobs at the connector (`specs/bkdk-canonical-machine-interface` slice 1, S1-C20 to
//! S1-C23): a canonical text is translated once, at assembly, and the translation is the job.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::type_complexity
)]

mod common;

use common::sha256_hex;
use curvyo_connector_core::canonical::{CanonicalFacts, Family};
use curvyo_connector_core::change_guide::ChangePlan;
use curvyo_connector_core::{
    ControllerCommand, Dialect, ErrorCode, Event, JobKind, JobMap, JobMode, Machine, MapOperation,
    Message, Millimetres, Options, Output, Peer, RejectReason, Role, State,
};
use uuid::Uuid;

fn fixture(name: &str) -> String {
    common::fixture(&format!("canonical/{name}"))
}

fn id() -> Uuid {
    common::job_id()
}

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

/// A connected GRBL machine that took canonical jobs, driving `mode`, with `$30` = `s_max`.
fn machine(mode: JobMode, s_max: u32) -> Machine {
    let mut m = Machine::new(Options::default()).speaking(Dialect::Gcode, Some(mode));
    m.handle(Event::ControllerConnected);
    m.handle(Event::ControllerFacts(CanonicalFacts {
        family: Family::Grbl,
        s_max: Some(s_max),
    }));
    m
}

fn send(m: &mut Machine, message: Message) -> Output {
    m.handle(Event::Message(message, owner()))
}

fn submit_message(dialect: Dialect, mode: Option<JobMode>, text: &str) -> Message {
    Message::SubmitJob {
        job_id: id(),
        name: "job.ngc".to_owned(),
        kind: JobKind::Job,
        dialect,
        mode,
        bytes: text.len() as u64,
        sha256: sha256_hex(text),
        step_um: None,
        tools: Vec::new(),
        looped: false,
        replaces: None,
    }
}

/// Sends the whole text as one chunk after the announcement; every message the machine answered.
fn upload(m: &mut Machine, dialect: Dialect, mode: Option<JobMode>, text: &str) -> Vec<Message> {
    let mut out = send(m, submit_message(dialect, mode, text));
    out.messages
        .extend(send(m, common::chunk(0, text)).messages);
    out.messages
}

fn rejected(messages: &[Message]) -> Option<(RejectReason, Option<(u32, String, String)>)> {
    messages.iter().find_map(|m| match m {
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
        .any(|m| matches!(m, Message::JobAccepted { .. }))
}

fn error_of(out: &Output) -> Option<(ErrorCode, String)> {
    out.messages.iter().find_map(|m| match m {
        Message::Error { code, message } => Some((*code, message.clone())),
        _ => None,
    })
}

/// Starts the held job and lets the controller run it to its end.
fn run_to_the_end(m: &mut Machine) {
    let out = send(m, Message::Start { job_id: id() });
    assert!(
        out.commands
            .iter()
            .any(|c| matches!(c, ControllerCommand::Start { .. })),
        "{out:?}"
    );
    m.handle(Event::Progress {
        line: 10,
        elapsed_ms: 500,
    });
    m.handle(Event::JobFinished { elapsed_ms: 900 });
}

#[test]
fn s1_c20_a_canonical_mill_job_streams_the_text_the_dialect_job_streams() {
    let mut m = machine(JobMode::Spindle, 1000);
    let ngc = fixture("hello_mill.ngc");
    let told = upload(&mut m, Dialect::Rs274ngc, None, &ngc);
    assert!(accepted(&told), "{told:?}");
    assert_eq!(m.state(), State::Ready);
    // What streams is the controller kind's default dialect, byte for byte.
    assert_eq!(
        &*m.held_job().unwrap().text,
        fixture("hello_mill.mill-grbl.gcode")
    );
    run_to_the_end(&mut m);
    assert!(matches!(m.state(), State::Done { .. }));
}

#[test]
fn s1_c20_a_canonical_laser_job_is_scaled_to_the_controllers_maximum() {
    let mut m = machine(JobMode::Laser, 255);
    let told = upload(
        &mut m,
        Dialect::Rs274ngc,
        Some(JobMode::Laser),
        &fixture("raster_grey_m4.ngc"),
    );
    assert!(accepted(&told), "{told:?}");
    assert_eq!(
        &*m.held_job().unwrap().text,
        fixture("raster_grey_m4.laser-grbl.s255.gcode")
    );
    run_to_the_end(&mut m);
    assert!(matches!(m.state(), State::Done { .. }));
}

#[test]
fn s1_c20_a_laser_job_is_refused_when_the_controller_reports_no_usable_maximum() {
    for s_max in [None, Some(0), Some(65_536)] {
        let mut m = machine(JobMode::Laser, 255);
        m.handle(Event::ControllerFacts(CanonicalFacts {
            family: Family::Grbl,
            s_max,
        }));
        let told = upload(
            &mut m,
            Dialect::Rs274ngc,
            Some(JobMode::Laser),
            &fixture("raster_grey_m4.ngc"),
        );
        let (reason, detail) = rejected(&told).unwrap_or_else(|| panic!("{s_max:?}: {told:?}"));
        assert_eq!(reason, RejectReason::NotCanonical, "{s_max:?}");
        assert_eq!(detail.unwrap().2, "The controller reports no S maximum");
        assert!(m.held_job().is_none(), "{s_max:?}");
    }
}

#[test]
fn s1_c38_the_formats_are_the_connectors_own_and_the_keys_are_per_kind_of_controller() {
    use curvyo_connector_core::canonical::{dialect_keys, formats};
    assert_eq!(formats().canonical, [1, 2]);
    // GRBL 1.1 refuses `G81`, `G98` and `T<n> M6` mid-job (error 20): no `mill-grblhal`.
    assert_eq!(
        dialect_keys(Family::Grbl),
        [
            "mill-grbl",
            "mill-grblm3",
            "mill-grblstm",
            "laser-grbl",
            "laser-fluidnc"
        ]
    );
    assert_eq!(
        dialect_keys(Family::GrblHal),
        [
            "mill-grbl",
            "mill-grblm3",
            "mill-grblstm",
            "mill-grblhal",
            "laser-grbl",
            "laser-grblhal"
        ]
    );
    assert_eq!(dialect_keys(Family::LinuxCnc), ["mill-linuxcnc"]);
}

#[test]
fn s1_c20_a_spindle_job_needs_no_maximum() {
    let mut m = machine(JobMode::Spindle, 1000);
    m.handle(Event::ControllerFacts(CanonicalFacts {
        family: Family::Grbl,
        s_max: None,
    }));
    let told = upload(
        &mut m,
        Dialect::Rs274ngc,
        Some(JobMode::Spindle),
        &fixture("hello_mill.ngc"),
    );
    assert!(accepted(&told), "{told:?}");
}

#[test]
fn s1_c20_the_dropped_words_of_the_text_come_back_as_warnings() {
    let mut m = machine(JobMode::Spindle, 1000);
    let ngc = fixture("hello_mill.ngc").replacen("G21 G90 G17 G94", "G21 G90 G17 G94 G40", 1);
    let told = upload(&mut m, Dialect::Rs274ngc, None, &ngc);
    let warnings = told.iter().find_map(|m| match m {
        Message::JobAccepted { warnings, .. } => Some(warnings.clone()),
        _ => None,
    });
    let warnings = warnings.expect("accepted");
    assert_eq!(
        warnings
            .iter()
            .map(|w| (w.line, w.word.as_str()))
            .collect::<Vec<_>>(),
        [(3, "G40"), (20, "G80")]
    );
}

#[test]
fn s1_c21_a_text_that_breaks_a_rule_is_rejected_with_its_line_word_and_text_and_nothing_is_held() {
    let mut m = machine(JobMode::Spindle, 1000);
    let bad = fixture("hello_mill.ngc").replacen("G0 X10 Y10", "G0 X10 Y10 G91", 1);
    let told = upload(&mut m, Dialect::Rs274ngc, None, &bad);
    let (reason, detail) = rejected(&told).expect("rejected");
    assert_eq!(reason, RejectReason::NotCanonical);
    let (line, word, text) = detail.expect("detail");
    assert_eq!(line, 7);
    assert_ne!(word, "");
    assert!(text.starts_with("Line 7: "), "{text}");
    assert!(m.held_job().is_none());
    assert_eq!(m.state(), State::Idle);
    // A refusal of the translation is the same reason: no byte of it reached the controller.
    let mut m = machine(JobMode::Spindle, 1000);
    let told = upload(
        &mut m,
        Dialect::Rs274ngc,
        None,
        &fixture("all_words_outputs.ngc"),
    );
    let (reason, detail) = rejected(&told).expect("rejected");
    assert_eq!(reason, RejectReason::NotCanonical);
    assert!(detail.unwrap().2.contains("not mapped on this machine"));
    assert!(m.held_job().is_none());
}

#[test]
fn s1_c21_a_missing_e1_line_is_not_canonical_at_line_1() {
    let mut m = machine(JobMode::Spindle, 1000);
    let told = upload(&mut m, Dialect::Rs274ngc, None, "G21\nG0 X1\nM2\n");
    let (reason, detail) = rejected(&told).expect("rejected");
    assert_eq!(reason, RejectReason::NotCanonical);
    assert_eq!(detail.unwrap().0, 1);
}

#[test]
fn s1_c21_mode_against_the_field_and_the_controller_is_a_mismatch() {
    // The field says laser, the E1 line spindle.
    let mut m = machine(JobMode::Spindle, 1000);
    let told = upload(
        &mut m,
        Dialect::Rs274ngc,
        Some(JobMode::Laser),
        &fixture("hello_mill.ngc"),
    );
    assert_eq!(rejected(&told).unwrap().0, RejectReason::ModeMismatch);
    // The E1 line says spindle, the controller drives a laser.
    let mut m = machine(JobMode::Laser, 1000);
    let told = upload(&mut m, Dialect::Rs274ngc, None, &fixture("hello_mill.ngc"));
    assert_eq!(rejected(&told).unwrap().0, RejectReason::ModeMismatch);
    // The same mode in the field and the text is taken.
    let mut m = machine(JobMode::Spindle, 1000);
    let told = upload(
        &mut m,
        Dialect::Rs274ngc,
        Some(JobMode::Spindle),
        &fixture("hello_mill.ngc"),
    );
    assert!(accepted(&told), "{told:?}");
}

#[test]
fn s1_c21_size_hash_and_bytes_are_refused_as_for_any_job() {
    let ngc = fixture("hello_mill.ngc");
    // A hash that does not match.
    let mut m = machine(JobMode::Spindle, 1000);
    let mut message = submit_message(Dialect::Rs274ngc, None, &ngc);
    if let Message::SubmitJob { sha256, .. } = &mut message {
        *sha256 = sha256_hex("other");
    }
    send(&mut m, message);
    let told = send(&mut m, common::chunk(0, &ngc)).messages;
    assert_eq!(rejected(&told).unwrap().0, RejectReason::HashMismatch);
    // A byte outside printable ASCII.
    let mut m = machine(JobMode::Spindle, 1000);
    let told = upload(
        &mut m,
        Dialect::Rs274ngc,
        None,
        &ngc.replacen("hello", "h\u{e9}llo", 1),
    );
    assert_eq!(rejected(&told).unwrap().0, RejectReason::NotAscii);
    // A size above the limit.
    let mut m = machine(JobMode::Spindle, 1000);
    let mut message = submit_message(Dialect::Rs274ngc, None, &ngc);
    if let Message::SubmitJob { bytes, .. } = &mut message {
        *bytes = 65 * 1024 * 1024;
    }
    let told = send(&mut m, message).messages;
    assert_eq!(rejected(&told).unwrap().0, RejectReason::TooLarge);
    assert!(m.held_job().is_none());
}

#[test]
fn s1_c21_a_controller_that_took_no_canonical_jobs_answers_dialect_mismatch() {
    // No facts: a Duet, a Smoothie, a LinuxCNC before step 6.
    let mut m = Machine::new(Options::default()).speaking(Dialect::Gcode, Some(JobMode::Spindle));
    m.handle(Event::ControllerConnected);
    let told = upload(&mut m, Dialect::Rs274ngc, None, &fixture("hello_mill.ngc"));
    assert_eq!(rejected(&told).unwrap().0, RejectReason::DialectMismatch);
    // A cutter speaks HPGL.
    let mut m = Machine::new(Options::default()).speaking(Dialect::Hpgl, None);
    m.handle(Event::ControllerConnected);
    m.handle(Event::ControllerFacts(CanonicalFacts {
        family: Family::Grbl,
        s_max: None,
    }));
    let told = upload(&mut m, Dialect::Rs274ngc, None, &fixture("hello_mill.ngc"));
    assert_eq!(rejected(&told).unwrap().0, RejectReason::DialectMismatch);
}

#[test]
fn s1_c22_dialect_text_is_held_and_streamed_unchanged_even_when_it_reads_like_canonical() {
    let mut m = machine(JobMode::Spindle, 1000);
    // `T2 M6` and a canned cycle are no GRBL, but a `gcode` job is never translated or checked
    // beyond the line rules.
    let text = fixture("hello_mill.ngc");
    let told = upload(&mut m, Dialect::Gcode, Some(JobMode::Spindle), &text);
    assert!(accepted(&told), "{told:?}");
    assert_eq!(&*m.held_job().unwrap().text, text);
    assert!(
        told.iter()
            .all(|m| !matches!(m, Message::JobAccepted { warnings, .. } if !warnings.is_empty()))
    );
}

fn mill_map(passes: [u32; 2]) -> JobMap {
    JobMap {
        operations: vec![
            MapOperation {
                name: "Pocket".into(),
                tool: 1,
                passes: vec![passes[0]],
            },
            MapOperation {
                name: "Holes".into(),
                tool: 2,
                passes: vec![passes[1]],
            },
        ],
        references: None,
        marks: None,
    }
}

#[test]
fn s1_c23_a_canonical_map_names_blocks_and_the_connector_maps_them_to_output_lines() {
    let mut m = machine(JobMode::Spindle, 1000);
    upload(&mut m, Dialect::Rs274ngc, None, &fixture("hello_mill.ngc"));
    // Canonical line 7 is `G0 X10 Y10` (output line 8), line 17 the drill cycle (output line 23).
    let out = send(
        &mut m,
        Message::SubmitJobMap {
            job_id: id(),
            map: mill_map([7, 17]),
        },
    );
    assert_eq!(error_of(&out), None, "{out:?}");
    let stored = m.stored();
    let held = stored.current.expect("held job is stored").entry;
    let map = held.map.expect("the map is kept");
    assert_eq!(
        map.operations
            .iter()
            .map(|o| o.passes.clone())
            .collect::<Vec<_>>(),
        [vec![8], vec![23]]
    );
}

#[test]
fn s1_c23_a_block_the_program_does_not_have_is_refused_with_todays_words() {
    let mut m = machine(JobMode::Spindle, 1000);
    upload(&mut m, Dialect::Rs274ngc, None, &fixture("hello_mill.ngc"));
    // Line 2 is a comment: no block starts there.
    let out = send(
        &mut m,
        Message::SubmitJobMap {
            job_id: id(),
            map: mill_map([2, 17]),
        },
    );
    assert_eq!(
        error_of(&out),
        Some((
            ErrorCode::Malformed,
            "The map names a line that is no pass of a spindle job or no mark of a laser job."
                .to_owned()
        ))
    );
    // Line 99 is past the end of the text.
    let out = send(
        &mut m,
        Message::SubmitJobMap {
            job_id: id(),
            map: mill_map([7, 99]),
        },
    );
    assert_eq!(error_of(&out).unwrap().0, ErrorCode::Malformed);
}

#[test]
fn s1_c23_a_change_plan_for_a_canonical_job_is_unexpected_and_for_dialect_text_it_is_as_before() {
    let plan = || ChangePlan {
        safe_z: Millimetres(-5.0),
        changes: Vec::new(),
    };
    let mut m = machine(JobMode::Spindle, 1000);
    upload(&mut m, Dialect::Rs274ngc, None, &fixture("hello_mill.ngc"));
    let out = send(
        &mut m,
        Message::SubmitChangePlan {
            job_id: id(),
            plan: plan(),
        },
    );
    assert_eq!(
        error_of(&out),
        Some((
            ErrorCode::UnexpectedMessage,
            "The connector plans the tool change of a canonical job".to_owned()
        ))
    );
    // A dialect-text job takes its plan as before (an empty plan fits any job).
    let mut m = machine(JobMode::Spindle, 1000);
    upload(
        &mut m,
        Dialect::Gcode,
        Some(JobMode::Spindle),
        &fixture("hello_mill.mill-grbl.gcode"),
    );
    let out = send(
        &mut m,
        Message::SubmitChangePlan {
            job_id: id(),
            plan: plan(),
        },
    );
    assert_eq!(error_of(&out), None, "{out:?}");
}

#[test]
fn s1_c23_a_laser_map_names_the_blocks_of_its_marks() {
    let mut m = machine(JobMode::Laser, 255);
    upload(
        &mut m,
        Dialect::Rs274ngc,
        Some(JobMode::Laser),
        &fixture("raster_line.ngc"),
    );
    // Block 6 (the raster marker) is output lines 7 to 9 of the merged stretches (`.map`: 6 6 6).
    let map = JobMap {
        operations: Vec::new(),
        references: Some([
            [Millimetres(15.0), Millimetres(15.0)],
            [Millimetres(125.0), Millimetres(25.0)],
        ]),
        marks: Some([6, 6]),
    };
    // The marks end before any pass and lie in the job: the translated job has 12 lines.
    let out = send(&mut m, Message::SubmitJobMap { job_id: id(), map });
    assert_eq!(error_of(&out), None, "{out:?}");
    let held = m.stored().current.unwrap().entry;
    assert_eq!(held.map.unwrap().marks, Some([7, 9]));
}

#[test]
fn s1_c23_an_unknown_dialect_word_is_malformed_so_an_older_connector_never_streams_canonical_text()
{
    // An older connector reads `dialect` as an enum it knows three words of; a word it does not know
    // is `Malformed` (`codec.rs`), the same path this test takes with a word this one does not know.
    let line = r#"{"type":"SubmitJob","job_id":"67e55044-10b1-426f-9247-bb680e5fe0c8","name":"a","kind":"Job","dialect":"rs274ngc9","bytes":1,"sha256":"00"}"#;
    let error = curvyo_connector_core::decode(line);
    assert!(
        matches!(error, Err(curvyo_connector_core::CodecError::Malformed(_))),
        "{error:?}"
    );
}
