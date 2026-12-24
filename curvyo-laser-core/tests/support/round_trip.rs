//! `specs/bkdk-canonical-machine-interface` S1-C6, the permanent round trip: every job a test
//! writes is also written as canonical text, parsed back, and translated to the same bytes. A
//! test that imports `write` and its siblings from here instead of the crate checks every golden
//! it writes, with no change to the test.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use curvyo_laser_core::OutputFormat;
use curvyo_laser_core::job::{AirOut, Job, Written, canonical_context, canonical_program};
use machine_formats_core::gcode::canonical;

fn check(format: OutputFormat, job: &Job, air: Option<&AirOut>, direct: &[u8]) {
    let built = canonical_program(job, air);
    let text = canonical::write(&built);
    let parsed = canonical::parse(&text.text)
        .unwrap_or_else(|r| panic!("{r}\n{}", &text.text[..text.text.len().min(600)]));
    assert_eq!(
        parsed.program, built,
        "the canonical text parses back unequal"
    );
    let out = curvyo_laser_core::job::write_canonical(
        &parsed.program,
        &canonical_context(job, air),
        format,
        air,
    )
    .unwrap_or_else(|u| panic!("not translated: {u:?}"));
    connector_takes(format, job, air, &text.text, direct);
    if out.bytes != direct {
        let (a, b) = (
            String::from_utf8_lossy(&out.bytes),
            String::from_utf8_lossy(direct),
        );
        let at = a
            .lines()
            .zip(b.lines())
            .position(|(x, y)| x != y)
            .unwrap_or(0);
        panic!(
            "the translation differs at line {}: got {:?}, want {:?}",
            at + 1,
            a.lines().nth(at),
            b.lines().nth(at)
        );
    }
}

/// S1-C20: a connector on a GRBL controller whose `$30` is the job's maximum power holds, byte for
/// byte, the text the job streams today, when it has no header or footer lines, no air pump
/// (the config's, slice 1b) and does not home.
fn connector_takes(
    format: OutputFormat,
    job: &Job,
    air: Option<&AirOut>,
    canonical_text: &str,
    direct: &[u8],
) {
    use curvyo_connector_core::canonical::{CanonicalFacts, Family, sha256_hex};
    use curvyo_connector_core::{Dialect, Event, JobKind, JobMode, Machine, Message, Options};
    let context = canonical_context(job, air);
    if format != OutputFormat::Grbl
        || air.is_some()
        || context.homes
        || !context.header_lines.is_empty()
        || !context.footer_lines.is_empty()
        || canonical_text.len() as u64 > curvyo_connector_core::MAX_JOB_BYTES
    {
        return;
    }
    let mut m = Machine::new(Options::default()).speaking(Dialect::Gcode, Some(JobMode::Laser));
    m.handle(Event::ControllerConnected);
    m.handle(Event::ControllerFacts(CanonicalFacts {
        family: Family::Grbl,
        s_max: Some(u32::from(context.max_power)),
    }));
    let peer = curvyo_connector_core::Peer::new("Laptop", curvyo_connector_core::Role::Owner);
    let id = curvyo_connector_core::Uuid::from_u128(20);
    m.handle(Event::Message(
        Message::SubmitJob {
            job_id: id,
            name: "job.ngc".into(),
            kind: JobKind::Job,
            dialect: Dialect::Rs274ngc,
            mode: None,
            bytes: canonical_text.len() as u64,
            sha256: sha256_hex(canonical_text),
            step_um: None,
        },
        peer.clone(),
    ));
    let mut out = curvyo_connector_core::Output::default();
    for (index, chunk) in canonical_text.as_bytes().chunks(200_000).enumerate() {
        out = m.handle(Event::Message(
            Message::JobChunk {
                job_id: id,
                index: u32::try_from(index).unwrap(),
                // invariant: the canonical text is printable ASCII, so every cut is a character
                text: String::from_utf8(chunk.to_vec()).unwrap(),
            },
            peer.clone(),
        ));
    }
    assert!(
        out.messages
            .iter()
            .any(|x| matches!(x, Message::JobAccepted { .. })),
        "the connector refused the job: {:?}",
        out.messages
    );
    let held = m.held_job().expect("held").text.to_string();
    assert_eq!(
        held,
        String::from_utf8_lossy(direct),
        "the connector's text differs from the job's own"
    );
}

pub fn write(format: OutputFormat, job: &Job) -> Vec<u8> {
    write_with_air(format, job, job.air.as_ref())
}

pub fn write_with_air(format: OutputFormat, job: &Job, air: Option<&AirOut>) -> Vec<u8> {
    let direct = curvyo_laser_core::job::write_with_air(format, job, air);
    check(format, job, air, &direct);
    direct
}

pub fn write_with_marks(format: OutputFormat, job: &Job, air: Option<&AirOut>) -> Written {
    let direct = curvyo_laser_core::job::write_with_marks(format, job, air);
    check(format, job, air, &direct.bytes);
    direct
}
