//! `specs/bkdk-canonical-machine-interface` S1-C6, the permanent round trip: every job a test
//! writes is also written as canonical text, parsed back, and translated to the same bytes. A
//! test that imports `write` and its siblings from here instead of the crate checks every golden
//! it writes, with no change to the test.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use curvyo_laser_core::OutputFormat;
use curvyo_laser_core::job::{AirOut, Job, Written, canonical_program};
use machine_formats_core::gcode::canonical;
use machine_formats_core::gcode::{
    AirChoice, AirFlow, AirOutput, HookId, LaserSection, MachineConfig,
};

#[path = "canonical_context.rs"]
mod canonical_context;
use canonical_context::canonical_context;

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
    output_takes(format, job, air, direct);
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

/// The machine config of the job's machine: the format's dialect, the maker's lines and the
/// air pump, as the profile pair writes them (S1b-C1). `None` for an air pump whose add-on takes
/// no percent steps (the config's marker always does).
fn config_of(format: OutputFormat, job: &Job, air: Option<&AirOut>) -> Option<LaserSection> {
    let context = canonical_context(job, air);
    let mut section = LaserSection::new(curvyo_laser_core::job::dialect(format));
    section.header = context.header_lines;
    section.footer = context.footer_lines;
    section.air = match air {
        None => AirChoice::None,
        Some(AirOut::Analog { output }) => AirChoice::Analog {
            output: AirOutput::new(output.get()).unwrap(),
            default_flow_pct: AirFlow::new(100).unwrap(),
        },
        Some(AirOut::Marker {
            id,
            flow_capable: true,
        }) => AirChoice::Marker {
            hook: HookId::new(id.as_str()).unwrap(),
            default_flow_pct: AirFlow::new(100).unwrap(),
        },
        Some(AirOut::Marker { .. }) => return None,
    };
    Some(section)
}

/// S1-C20, S1b-C9, S1b-C21: a connector on a GRBL or grblHAL controller whose `$30` is the job's
/// maximum power and which holds the config of the job's machine holds, byte for byte, the text
/// the job streams today: header and footer lines (with `{s_max}`) and the air pump included. A
/// job that homes is not compared (the config has no "home first").
fn connector_takes(
    format: OutputFormat,
    job: &Job,
    air: Option<&AirOut>,
    canonical_text: &str,
    direct: &[u8],
) {
    use curvyo_connector_core::canonical::{CanonicalFacts, Family, StoredConfig, sha256_hex};
    use curvyo_connector_core::{
        Dialect as WireDialect, Event, JobKind, JobMode, Machine, Message, Options,
    };
    let context = canonical_context(job, air);
    let Some(section) = config_of(format, job, air) else {
        return;
    };
    if canonical_text.len() as u64 > curvyo_connector_core::MAX_JOB_BYTES {
        return;
    }
    let family = match format {
        OutputFormat::Grbl | OutputFormat::FluidNc => Family::Grbl,
        OutputFormat::GrblHal => Family::GrblHal,
        OutputFormat::Smoothie => Family::Smoothie,
        // no connector family takes Marlin's file (export only)
        OutputFormat::Marlin => return,
    };
    let mut m = Machine::new(Options::default())
        .speaking(WireDialect::Gcode, Some(JobMode::Laser))
        .of_family(family);
    m.handle(Event::ControllerConnected);
    m.handle(Event::ControllerFacts(CanonicalFacts {
        family,
        s_max: Some(u32::from(context.max_power)),
    }));
    // a marker pump names an add-on of the connector that takes flow steps (S1b-C10)
    if let machine_formats_core::gcode::AirChoice::Marker { hook, .. } = &section.air {
        m.set_addons(vec![(hook.as_str().to_owned(), true)]);
    }
    m.set_machine_config(Some(StoredConfig {
        config: MachineConfig {
            spindle: None,
            laser: Some(section),
            outputs: Vec::new(),
        },
        base: "base".to_owned(),
    }));
    let peer = curvyo_connector_core::Peer::new("Laptop", curvyo_connector_core::Role::Owner);
    let id = curvyo_connector_core::Uuid::from_u128(20);
    m.handle(Event::Message(
        Message::SubmitJob {
            job_id: id,
            name: "job.ngc".into(),
            kind: JobKind::Job,
            dialect: WireDialect::Rs274ngc,
            mode: None,
            bytes: canonical_text.len() as u64,
            sha256: sha256_hex(canonical_text),
            step_um: None,
            tools: Vec::new(),
            looped: false,
            replaces: None,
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

/// S2-C8, S2-C17: the same job with its air pump's flow carried as an output word (`M68` for a hook
/// output, `M67` for a pin) and translated with a format-2 config holding that output gives, byte
/// for byte, the bytes the format-1 air choice gives today.
fn output_takes(format: OutputFormat, job: &Job, air: Option<&AirOut>, direct: &[u8]) {
    use machine_formats_core::gcode::canonical::{Facts, Setup};
    use machine_formats_core::gcode::{OutputEntry, OutputKind, OutputNo, OutputTarget, PinNo};
    use machine_formats_core::laser::AirWord;
    let context = canonical_context(job, air);
    let Some(mut section) = config_of(format, job, air) else {
        return;
    };
    let number = OutputNo::new(2).unwrap();
    let (target, on_hook) = match air {
        Some(AirOut::Analog { output }) if format == OutputFormat::GrblHal => (
            OutputTarget::Pin {
                number: PinNo::new(u32::from(output.get())).unwrap(),
            },
            false,
        ),
        Some(AirOut::Marker { id, .. }) => (
            OutputTarget::Hook {
                id: HookId::new(id.as_str()).unwrap(),
                safe: AirFlow::new(0).unwrap(),
            },
            true,
        ),
        _ => return,
    };
    section.air = AirChoice::Output {
        output: number,
        default_flow_pct: AirFlow::new(100).unwrap(),
    };
    let config = MachineConfig {
        spindle: None,
        laser: Some(section),
        outputs: vec![OutputEntry {
            output: number,
            name: None,
            kind: OutputKind::Analog,
            target,
        }],
    };
    let text = canonical::write(&curvyo_laser_core::job::canonical_program_with(
        job,
        AirWord::Output {
            output: number,
            on_hook,
        },
    ));
    let parsed = canonical::parse(&text.text).unwrap_or_else(|r| panic!("{r}"));
    let setup = Setup {
        config: Some(&config),
        ..Setup::default()
    };
    let key = curvyo_laser_core::job::dialect(format).key();
    let facts = Facts {
        s_max: context.max_power,
        air: None,
    };
    let out = canonical::write_dialect(&parsed, key, &facts, &setup)
        .unwrap_or_else(|r| panic!("{}", r.text(canonical::Reader::Connector)));
    assert_eq!(
        out.text,
        String::from_utf8_lossy(direct),
        "the air output's bytes differ from the format-1 air choice's"
    );
}

pub fn write(format: OutputFormat, job: &Job) -> Vec<u8> {
    write_with_air(format, job, job.air.as_ref())
}

pub fn write_with_air(format: OutputFormat, job: &Job, air: Option<&AirOut>) -> Vec<u8> {
    let direct = curvyo_laser_core::job::write_with_air(format, job, air).unwrap();
    check(format, job, air, &direct);
    direct
}

pub fn write_with_marks(format: OutputFormat, job: &Job, air: Option<&AirOut>) -> Written {
    let direct = curvyo_laser_core::job::write_with_marks(format, job, air).unwrap();
    check(format, job, air, &direct.bytes);
    direct
}
