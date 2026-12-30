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
    ChangeSource, CncJob, GcodeHeader, OutputFormat, SetupWrite, canonical_data,
    canonical_job_mapped, change_plan_changer, change_plan_described, write_canonical,
};
use machine_formats_core::gcode::MachineConfig;
use machine_formats_core::gcode::{ChangePlan, canonical};

/// What the direct write was given besides the job: the description or the changer, the stock,
/// and the changes raised over a fixture with the Z travel's top (job data, E6).
#[derive(Default, Clone, Copy)]
pub struct Described<'a> {
    pub setup: Option<&'a ChangeSetup>,
    pub changer: Option<&'a ChangerSetup>,
    pub stock: Option<&'a StockTop>,
    pub raised: Option<(&'a BTreeMap<usize, MachineZ>, f64)>,
}

thread_local! {
    /// How many jobs of this test the connector took, and how many were not offered to it (a
    /// changer the dialect refuses, a dialect no connector takes).
    static LEDGER: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
}

/// `(taken, skipped)` connector comparisons made by this thread so far.
pub fn connector_ledger() -> (usize, usize) {
    LEDGER.with(std::cell::Cell::get)
}

fn note(taken: bool) {
    LEDGER.with(|l| {
        let (t, s) = l.get();
        l.set(if taken { (t + 1, s) } else { (t, s + 1) });
    });
}

/// The job as canonical text, parsed, translated with `plan`: the bytes must be the direct write's.
pub fn check(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    format: OutputFormat,
    rpm: Rpm,
    (plan, described): (Option<&ChangePlan>, Described<'_>),
    direct: &SetupWrite,
) {
    let none = BTreeMap::new();
    let data = canonical_data(
        job,
        ChangeSource {
            changer: described.changer,
            setup: described.setup,
            stock: described.stock,
        },
        format,
        described
            .raised
            .map_or((&none, MachineZ::new(0.0).unwrap()), |(r, top)| {
                (r, MachineZ::new(top).unwrap())
            }),
    );
    let built = canonical_job_mapped(job, header, rpm, &data).0;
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
    connector_takes(
        &written.text,
        &back.tools,
        (header, format),
        described,
        direct,
    );
}

/// The connector a format's key belongs to: GRBL for its twins, grblHAL, `LinuxCNC`, Smoothieware
/// and the Duet (`specs/bkdk` S3j-C2); none for a dialect no connector of ours takes.
fn family_of(format: OutputFormat) -> Option<curvyo_connector_core::canonical::Family> {
    use curvyo_connector_core::canonical::Family;
    match format {
        OutputFormat::Grbl | OutputFormat::GrblM3 | OutputFormat::GrblStm => Some(Family::Grbl),
        OutputFormat::GrblHal => Some(Family::GrblHal),
        OutputFormat::LinuxCnc => Some(Family::LinuxCnc),
        OutputFormat::Smoothie => Some(Family::Smoothie),
        OutputFormat::Duet => Some(Family::Duet),
        _ => None,
    }
}

/// The machine config of the page this job was written for (S1b-C1's pair). Scenario D's touch
/// point is not stored: the page's stock sends its centre as E7 (S1b-C34).
fn config_of(
    header: &GcodeHeader<'_>,
    format: OutputFormat,
    described: &Described<'_>,
) -> MachineConfig {
    let mut values = curvyo_cnc_core::DEFAULT_BUILTIN.profile().values;
    values.output_format = format;
    values.program = header.program.clone();
    values.change = *header.change;
    values.change_setup = described.setup.cloned();
    values.changer = described.changer.cloned().map(Box::new);
    curvyo_cnc_core::config_from_profile(&values)
}

/// The crate's own entry with the config: the holds (kind, measuring lines) are those of the
/// direct write, which the connector's held text does not show.
fn holds_of_translation(
    canonical_text: &str,
    tools: &[(usize, machine_formats_core::gcode::JobTool)],
    config: &MachineConfig,
    format: OutputFormat,
    direct: &SetupWrite,
) {
    use canonical::{Facts, Setup, ToolEntry, write_dialect};
    let parsed = canonical::parse(canonical_text).unwrap();
    let entries: Vec<ToolEntry> = tools
        .iter()
        .map(|(number, tool)| ToolEntry {
            number: canonical::ToolNo(u16::try_from(*number).unwrap()),
            name: Some(tool.name.clone()),
            description: Some(tool.description.clone()),
        })
        .collect();
    let setup = Setup {
        config: Some(config),
        tools: &entries,
        z_travel: None,
    };
    let key = format.dialect().key();
    let out = write_dialect(&parsed, key, &Facts::default(), &setup)
        .unwrap_or_else(|r| panic!("not translated with the config ({format:?}): {r}"));
    assert_eq!(
        out.text, direct.text,
        "the text with the config ({format:?})"
    );
    assert_eq!(
        out.holds, direct.holds,
        "the holds with the config ({format:?})"
    );
}

/// S1-C20 and S1b-C9 to S1b-C11: a connector that holds the config of this page and is sent the
/// canonical text with the job's tools holds, byte for byte, the dialect text the job streams
/// today, tool names, header and footer lines, probe fields, descriptions and changer included.
/// A job the app refuses is not compared.
fn connector_takes(
    canonical_text: &str,
    tools: &[(usize, machine_formats_core::gcode::JobTool)],
    (header, format): (&GcodeHeader<'_>, OutputFormat),
    described: Described<'_>,
    direct: &SetupWrite,
) {
    use curvyo_connector_core::canonical::{CanonicalFacts, StoredConfig, sha256_hex};
    use curvyo_connector_core::{
        Dialect, Event, JobKind, JobMode, JobTool, Machine, Message, Options,
    };
    let Some(family) = family_of(format) else {
        note(false);
        return;
    };
    let refused = described.changer.is_some_and(|c| match c.path {
        ChangerPath::Written => !format.uses_change_setup(),
        ChangerPath::ControllerMacro => !format.has_controller_changer(),
    });
    if refused {
        note(false);
        return;
    }
    let config = config_of(header, format, &described);
    holds_of_translation(canonical_text, tools, &config, format, direct);
    let mut m = Machine::new(Options::default())
        .speaking(Dialect::Gcode, Some(JobMode::Spindle))
        .of_family(family);
    m.handle(Event::ControllerConnected);
    m.handle(Event::ControllerFacts(CanonicalFacts {
        family,
        s_max: Some(1000),
    }));
    m.set_machine_config(Some(StoredConfig {
        config,
        base: "base".to_owned(),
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
            tools: tools
                .iter()
                .map(|(number, tool)| JobTool {
                    number: u32::try_from(*number).unwrap(),
                    name: Some(tool.name.clone()),
                    description: Some(tool.description.clone()),
                    rpm: Some(tool.rpm.get()),
                })
                .collect(),
            looped: false,
            replaces: None,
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
    // S3j-C5: Smoothieware and the Duet refuse a described plate or sensor change, where the
    // app's Export writes the dialect's own pause; the refusal is the expected answer
    if matches!(format, OutputFormat::Smoothie | OutputFormat::Duet)
        && out.messages.iter().any(|x| {
            matches!(x, Message::JobRejected { detail: Some(d), .. }
                if d.text.contains("change is not for"))
        })
    {
        assert!(
            described.setup.is_some(),
            "a refusal needs a described change"
        );
        note(false);
        return;
    }
    assert!(
        out.messages
            .iter()
            .any(|x| matches!(x, Message::JobAccepted { .. })),
        "the connector refused the job ({format:?}): {:?}",
        out.messages
    );
    let held = m.held_job().expect("held").text.to_string();
    assert!(
        held == direct.text,
        "the connector's text differs ({format:?}): {}",
        first_difference(&held, &direct.text)
    );
    note(true);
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
    check(
        job,
        header,
        format,
        rpm,
        (None, Described::default()),
        &direct,
    );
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
    let described = Described {
        setup: Some(setup),
        stock,
        ..Described::default()
    };
    check(
        job,
        header,
        format,
        rpm,
        (plan.as_ref(), described),
        &direct,
    );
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
    let described = Described {
        changer: Some(changer),
        stock,
        raised: Some((raised, z_top)),
        ..Described::default()
    };
    check(
        job,
        header,
        format,
        rpm,
        (plan.as_ref(), described),
        &direct,
    );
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
