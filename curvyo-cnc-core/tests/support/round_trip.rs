//! `specs/bkdk-canonical-machine-interface` S1-C6, the permanent round trip: every job a test
//! writes is also written as canonical text, parsed back, and translated to the same bytes. A
//! test that imports `write_gcode` and its siblings from here instead of the crate checks every
//! golden it writes, with no change to the test.

#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::similar_names,
    clippy::too_many_arguments
)]

use std::collections::BTreeMap;

use curvyo_cnc_core::{
    ChangeSetup, ChangerError, ChangerPath, ChangerSetup, MachineZ, Rpm, StockTop,
};
use curvyo_cnc_core::{
    CncJob, GcodeHeader, OutputFormat, SetupWrite, canonical_job, change_plan_changer,
    change_plan_described, write_canonical,
};
use machine_formats_core::gcode::{ChangePlan, canonical};

/// The job as canonical text, parsed, translated with `plan`: the bytes must be the direct write's.
pub fn check(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    format: OutputFormat,
    rpm: Rpm,
    plan: Option<&ChangePlan>,
    direct: &SetupWrite,
) {
    let built = canonical_job(job, header, rpm);
    let written = canonical::write(&built.program);
    let parsed = canonical::parse(&written.text)
        .unwrap_or_else(|r| panic!("{r}\n{}", &written.text[..written.text.len().min(600)]));
    assert_eq!(
        parsed.program, built.program,
        "the canonical text parses back unequal"
    );
    assert_eq!(parsed.lines, written.lines, "the blocks' lines");
    let back = curvyo_cnc_core::CanonicalJob {
        program: parsed.program,
        tools: built.tools,
    };
    let out = write_canonical(&back, header, format, plan)
        .unwrap_or_else(|u| panic!("not translated: {u:?} ({format:?})"));
    assert!(
        same_text(format, &out.text, &direct.text),
        "the translation differs ({format:?}): {}",
        first_difference(&out.text, &direct.text)
    );
    assert_eq!(out.holds, direct.holds, "the holds of the translation");
    // No header or footer lines and no probe: those are the machine config's, slice 1b (S1b-C9).
    let plain =
        !header.change.probe && *header.program == curvyo_library_core::ProgramLines::default();
    if format == OutputFormat::Grbl && plan.is_none() && plain {
        connector_takes(&written.text, &back, direct);
    }
}

/// S1-C20: a connector on a GRBL controller that is sent this canonical text holds, byte for
/// byte, the dialect text the job streams today, when the machine holds no config: the kind's
/// default dialect, tools named `T<n>` (their names travel in `SubmitJob.tools` from slice 1b),
/// no header or footer lines.
fn connector_takes(canonical_text: &str, job: &curvyo_cnc_core::CanonicalJob, direct: &SetupWrite) {
    use curvyo_connector_core::canonical::{CanonicalFacts, Family, sha256_hex};
    use curvyo_connector_core::{Dialect, Event, JobKind, JobMode, Machine, Message, Options};
    let _ = job;
    if !direct.holds.is_empty() {
        return;
    }
    let mut m = Machine::new(Options::default()).speaking(Dialect::Gcode, Some(JobMode::Spindle));
    m.handle(Event::ControllerConnected);
    m.handle(Event::ControllerFacts(CanonicalFacts {
        family: Family::Grbl,
        s_max: Some(1000),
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
    let out = m.handle(Event::Message(
        Message::JobChunk {
            job_id: id,
            index: 0,
            text: canonical_text.to_owned(),
        },
        peer,
    ));
    assert!(
        out.messages
            .iter()
            .any(|x| matches!(x, Message::JobAccepted { .. })),
        "the connector refused the job: {:?}",
        out.messages
    );
    let held = m.held_job().expect("held").text.to_string();
    // The tools' names travel in `SubmitJob.tools` from slice 1b: until then the header line and
    // the pause of a change name a tool `T<n>` (the translator's own default), so those lines are
    // compared by their tool number.
    let (held, direct) = (without_tool_names(&held), without_tool_names(&direct.text));
    assert!(
        held == direct,
        "the connector's text differs: {}",
        first_difference(&held, &direct)
    );
}

fn without_tool_names(text: &str) -> String {
    text.lines()
        .map(|line| {
            let tool_line = line.starts_with("(T") && line.contains(": ");
            let change = line.starts_with("(Tool change: T");
            if tool_line {
                line.split(": ").next().unwrap_or(line).to_owned()
            } else if change {
                line.split_whitespace()
                    .take(3)
                    .collect::<Vec<_>>()
                    .join(" ")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn write_gcode(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    format: OutputFormat,
    rpm: Rpm,
) -> String {
    let text = curvyo_cnc_core::write_gcode(job, header, format, rpm);
    let direct = SetupWrite {
        text,
        holds: Vec::new(),
        move_lines: Vec::new(),
    };
    check(job, header, format, rpm, None, &direct);
    direct.text
}

pub fn write_gcode_setup(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    setup: &ChangeSetup,
    stock: Option<&StockTop>,
    format: OutputFormat,
    rpm: Rpm,
) -> SetupWrite {
    let direct = curvyo_cnc_core::write_gcode_setup(job, header, setup, stock, format, rpm);
    let plan = format
        .uses_change_setup()
        .then(|| change_plan_described(job, setup, stock));
    check(job, header, format, rpm, plan.as_ref(), &direct);
    direct
}

pub fn write_gcode_changer(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    changer: &ChangerSetup,
    stock: Option<&StockTop>,
    format: OutputFormat,
    rpm: Rpm,
) -> Result<SetupWrite, ChangerError> {
    write_gcode_changer_raised(job, header, changer, stock, &BTreeMap::new(), format, rpm)
}

pub fn write_gcode_changer_raised(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    changer: &ChangerSetup,
    stock: Option<&StockTop>,
    raised: &BTreeMap<usize, MachineZ>,
    format: OutputFormat,
    rpm: Rpm,
) -> Result<SetupWrite, ChangerError> {
    write_gcode_changer_within(job, header, changer, stock, (raised, 0.0), format, rpm)
}

pub fn write_gcode_changer_within(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    changer: &ChangerSetup,
    stock: Option<&StockTop>,
    (raised, z_top): (&BTreeMap<usize, MachineZ>, f64),
    format: OutputFormat,
    rpm: Rpm,
) -> Result<SetupWrite, ChangerError> {
    let direct = curvyo_cnc_core::write_gcode_changer_within(
        job,
        header,
        changer,
        stock,
        (raised, z_top),
        format,
        rpm,
    )?;
    let plan = (changer.path != ChangerPath::ControllerMacro && format.uses_change_setup())
        .then(|| change_plan_changer(job, changer, stock, raised, z_top));
    check(job, header, format, rpm, plan.as_ref(), &direct);
    Ok(direct)
}

/// Whether `a` is `b`: byte for byte, or, for Generic only and on `G1` lines only (an arc written as
/// chords), each number within 1 micrometre (the canonical grid rounds the arc's centre before chording).
fn same_text(format: OutputFormat, a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    if format != OutputFormat::Generic {
        return false;
    }
    let (la, lb): (Vec<&str>, Vec<&str>) = (a.lines().collect(), b.lines().collect());
    la.len() == lb.len()
        && la.iter().zip(&lb).all(|(x, y)| {
            x == y || {
                let (nx, ny) = (numbers(x), numbers(y));
                x.starts_with("G1 ")
                    && nx.len() == ny.len()
                    && strip(x) == strip(y)
                    && nx.iter().zip(&ny).all(|(p, q)| (p - q).abs() <= 0.0011)
            }
        })
}

fn numbers(line: &str) -> Vec<f64> {
    line.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .filter_map(|t| t.parse().ok())
        .collect()
}

fn strip(line: &str) -> String {
    line.chars()
        .filter(|c| !(c.is_ascii_digit() || *c == '.' || *c == '-'))
        .collect()
}

fn first_difference(a: &str, b: &str) -> String {
    let at = a
        .lines()
        .zip(b.lines())
        .position(|(x, y)| x != y)
        .unwrap_or(0);
    format!(
        "line {}: got {:?}, want {:?}",
        at + 1,
        a.lines().nth(at),
        b.lines().nth(at)
    )
}
