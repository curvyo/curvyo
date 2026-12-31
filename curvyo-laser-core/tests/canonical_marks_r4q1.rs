//! Tester's test of S1b-C36 case 5 ("no fallback", Frage r4q1): a laser job with reference marks
//! is sent as canonical text, no datum is added (it stays `canonical 1`), the connector's text
//! equals the dialect bytes of the same job, and the map the connector keeps equals the map the
//! dialect path reports (`write_with_marks`), the same two values the app sends in `SubmitJobMap`.
//! The dialect side is the crate's own writer; nothing here is derived from the translator.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::missing_panics_doc)]

mod job_fixtures;

use curvyo_connector_core::canonical::{CanonicalFacts, Family, StoredConfig, sha256_hex};
use curvyo_connector_core::{
    Dialect as WireDialect, Event, JobKind, JobMap, JobMode, Machine, Message, Millimetres,
    Options, Peer, Role, Uuid,
};
use curvyo_document_core::Point;
use curvyo_laser_core::OutputFormat;
use curvyo_laser_core::job::{PlanCache, ReferenceMarks, build_job, canonical_job};
use curvyo_laser_core::operations::OperationKind::Cut;
use job_fixtures::{Page, leaf, line, own, plain};
use machine_formats_core::gcode::{LaserSection, MachineConfig};
use machine_formats_core::laser::Dialect;

fn marks_page() -> Page {
    let mut page = Page::new();
    page.operation(
        Cut,
        "Cut 1",
        own(Cut, 50.0, 600, 1),
        plain(),
        vec![leaf(vec![line(
            Point::new(20.0, 280.0),
            Point::new(120.0, 280.0),
        )])],
    );
    page.input.reference_marks = ReferenceMarks::On;
    page
}

#[test]
fn s1b_c36_case_5_the_marks_job_goes_canonical_with_the_dialect_bytes_and_the_dialect_map() {
    let input = marks_page().input;
    let built = build_job(&input, &[], &mut PlanCache::default());
    let job = &built.job;
    let format = input.machine.values.output_format;
    assert_eq!(format, OutputFormat::Grbl, "the page's machine writes GRBL");

    // The dialect side: the crate's own writer and the map it reports.
    let dialect = curvyo_laser_core::job::write_with_marks(format, job, None).unwrap();
    let span = dialect.marks.expect("the dialect path reports the marks");

    // The canonical side: as the app sends it (editor-wasm `send.rs`): text, centres, lines.
    let canonical = canonical_job(job, None);
    assert!(
        canonical.text.starts_with("(curvyo canonical 1 laser)\n"),
        "no new datum: marks need no canonical 2: {}",
        &canonical.text[..canonical.text.len().min(80)]
    );
    let marks = canonical.marks.expect("the canonical job names its marks");
    let bare = span.centres.map(|c| c.map(|m| m.0));
    assert_eq!(marks.centres, bare, "the centres are the dialect's");

    // The connector holds the page's laser section and translates.
    let mut m = Machine::new(Options::default())
        .speaking(WireDialect::Gcode, Some(JobMode::Laser))
        .of_family(Family::Grbl);
    m.handle(Event::ControllerConnected);
    m.handle(Event::ControllerFacts(CanonicalFacts {
        family: Family::Grbl,
        s_max: Some(u32::from(job.machine.max_power.get())),
    }));
    let mut section = LaserSection::new(Dialect::Grbl);
    section.header = job.machine.program.header.clone();
    section.footer = job.machine.program.footer.clone();
    m.set_machine_config(Some(StoredConfig {
        config: MachineConfig {
            spindle: None,
            laser: Some(section),
            outputs: Vec::new(),
        },
        base: "base".to_owned(),
    }));
    let peer = Peer::new("Laptop", Role::Owner);
    let id = Uuid::from_u128(36);
    m.handle(Event::Message(submit_of(id, &canonical.text), peer.clone()));
    let out = m.handle(Event::Message(
        Message::JobChunk {
            job_id: id,
            index: 0,
            text: canonical.text.clone(),
        },
        peer.clone(),
    ));
    assert!(
        out.messages
            .iter()
            .any(|x| matches!(x, Message::JobAccepted { .. })),
        "the connector takes the job: {:?}",
        out.messages
    );
    let sent_map = JobMap {
        operations: Vec::new(),
        references: Some(marks.centres.map(|c| c.map(Millimetres))),
        marks: Some(marks.lines),
    };
    let out = m.handle(Event::Message(
        Message::SubmitJobMap {
            job_id: id,
            map: sent_map,
        },
        peer,
    ));
    assert!(
        !out.messages
            .iter()
            .any(|x| matches!(x, Message::Error { .. })),
        "the map is taken: {:?}",
        out.messages
    );

    // Full-byte comparison with the dialect text.
    let text = m.held_job().expect("held").text.to_string();
    let held = m.stored().current.unwrap().entry;
    assert_eq!(
        text,
        String::from_utf8(dialect.bytes.clone()).unwrap(),
        "the connector's bytes equal the dialect writer's"
    );
    // The returned map equals the dialect map.
    let map = held.map.expect("the connector keeps the map");
    assert_eq!(map.marks, Some(span.lines), "the lines of the marks");
    assert_eq!(
        map.references,
        Some(bare.map(|c| c.map(Millimetres))),
        "the centres of the marks"
    );
    assert!(map.operations.is_empty(), "a laser map has no operations");
}

/// The `SubmitJob` of the canonical marks text.
fn submit_of(id: Uuid, text: &str) -> Message {
    Message::SubmitJob {
        job_id: id,
        name: "marks.ngc".into(),
        kind: JobKind::Job,
        dialect: WireDialect::Rs274ngc,
        mode: None,
        bytes: text.len() as u64,
        sha256: sha256_hex(text),
        step_um: None,
        tools: Vec::new(),
        looped: false,
        replaces: None,
    }
}
