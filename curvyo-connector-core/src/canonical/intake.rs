//! Translates one canonical job once, at assembly, with the controller's facts (ADR 3vpj
//! decision 3, `specs/bkdk` S1-C20, S1-C21).

use machine_formats_core::gcode::canonical::{
    self as canonical, Facts, Family, Instruction, Reader, Refusal, Setup, ToolEntry, ToolNo,
    default_key, parse, write_dialect,
};
use machine_formats_core::gcode::{AirChoice, Coord, MachineConfig};

use super::blocks::{BLOCKS_FORMAT, Blocks};
use crate::job_send::canonical_lead;
use crate::jog::TravelBox;
use crate::machine_config::{self, Known};
use crate::message::{DroppedWord, JobMode, JobTool, RejectDetail, RejectReason};

/// The machine config the connector holds and its `base` (the SHA-256 of the file).
#[derive(Debug, Clone, PartialEq)]
pub struct StoredConfig {
    /// The config as stored.
    pub config: MachineConfig,
    /// The file's `base`, recorded in the table of every job translated with it.
    pub base: String,
}

/// What a canonical job is translated with besides the text and the controller's facts: the
/// stored config, the job's tool table and the travel the config's positions are checked
/// against. [`Held::default`] is a machine nobody set up (`specs/bkdk` S1b-C11).
#[derive(Debug, Clone, Copy, Default)]
pub struct Held<'a> {
    /// The stored config, when the connector holds one it can read.
    pub stored: Option<&'a StoredConfig>,
    /// The job's tool table (`SubmitJob.tools`).
    pub tools: &'a [JobTool],
    /// The travel the controller reported.
    pub travel: Option<&'a TravelBox>,
    /// The connector's own add-ons: id and whether it takes flow steps (a laser job's air marker
    /// must name one that does, S1b-C10).
    pub addons: &'a [(String, bool)],
}

/// What the connector knows of its controller that a translation needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanonicalFacts {
    /// The controller's family, which picks the kind's default dialect.
    pub family: Family,
    /// The `S` maximum the controller reports (GRBL `$30`); a laser's per mille is scaled to it.
    pub s_max: Option<u32>,
}

/// The dialect keys a controller of `family` takes (`ControllerInfo.dialect_keys`, ADR 3vpj
/// decision 2, note of 2026-12-25): a key is listed only when the controller takes every word it
/// writes. GRBL 1.1 takes four (`mill-grblhal` writes `G81`, `G98` and `T<n> M6`, which it refuses
/// with error 20 in the middle of a job), grblHAL all six, `LinuxCNC` `mill-linuxcnc`. Slice 1
/// translates with the kind's default key only (`default_key`); the others are taken from slice
/// 1b on.
#[must_use]
pub fn dialect_keys(family: Family) -> Vec<String> {
    let keys: &[&str] = match family {
        Family::Grbl => &["mill-grbl", "mill-grblm3", "mill-grblstm", "laser-grbl"],
        Family::GrblHal => &[
            "mill-grbl",
            "mill-grblm3",
            "mill-grblstm",
            "mill-grblhal",
            "laser-grbl",
            "laser-grblhal",
        ],
        Family::LinuxCnc => &["mill-linuxcnc"],
    };
    keys.iter().map(|k| (*k).to_owned()).collect()
}

/// The `formats` of every `Welcome`: the connector's own capability (ADR 3vpj decision 2), the
/// crate's version and the canonical versions read, with or without a controller attached.
#[must_use]
pub fn formats() -> crate::message::Formats {
    crate::message::Formats {
        version: machine_formats_core::VERSION.to_owned(),
        canonical: super::CANONICAL_VERSIONS.to_vec(),
    }
}

fn from_mode(mode: canonical::JobMode) -> JobMode {
    match mode {
        canonical::JobMode::Laser => JobMode::Laser,
        canonical::JobMode::Spindle => JobMode::Spindle,
    }
}

/// A canonical job, translated.
#[derive(Debug, Clone, PartialEq)]
pub struct Canonized {
    /// The controller's G-code: what streams, and what Continue and the turn read.
    pub text: String,
    /// What the job drives, from its E1 line.
    pub mode: JobMode,
    /// The block table.
    pub blocks: Blocks,
    /// The words read and dropped.
    pub warnings: Vec<DroppedWord>,
}

/// Why a canonical job is refused: the reason and, for a rule of the text, where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    /// The reason of `JobRejected`.
    pub reason: RejectReason,
    /// The line, word and sentence; `None` for `ModeMismatch`.
    pub detail: Option<RejectDetail>,
}

impl Refused {
    fn of(refusal: &Refusal) -> Self {
        Self {
            reason: RejectReason::NotCanonical,
            detail: Some(RejectDetail {
                line: refusal.line,
                word: refusal.word.clone(),
                text: refusal.text(Reader::Connector),
            }),
        }
    }

    fn no_power_maximum() -> Self {
        Self {
            reason: RejectReason::NotCanonical,
            detail: Some(RejectDetail {
                line: 1,
                word: "S".to_owned(),
                text: "The controller reports no S maximum".to_owned(),
            }),
        }
    }

    const fn mode() -> Self {
        Self {
            reason: RejectReason::ModeMismatch,
            detail: None,
        }
    }
}

/// The `S` maximum a translation scales a laser's power to: `$30`, which a laser job must have in
/// 1 to 65535 (a guessed or clamped maximum would burn at the wrong power). A spindle job is not
/// scaled, so the crate's default stands.
fn s_max_of(mode: canonical::JobMode, reported: Option<u32>) -> Result<u16, Refused> {
    if mode != canonical::JobMode::Laser {
        return Ok(reported
            .and_then(|s| u16::try_from(s).ok())
            .unwrap_or(Facts::default().s_max));
    }
    reported
        .and_then(|s| u16::try_from(s).ok())
        .filter(|&s| s > 0)
        .ok_or_else(Refused::no_power_maximum)
}

/// The name of `family` in the words of a refusal.
const fn family_name(family: Family) -> &'static str {
    match family {
        Family::Grbl => "GRBL",
        Family::GrblHal => "grblHAL",
        Family::LinuxCnc => "LinuxCNC",
    }
}

/// The section of the job's mode, checked again now (a `Set` may have been stored before the
/// controller changed or reported its travel): the dialect key against the controller's keys, the
/// positions against the travel. A config refusal never names a line of the job.
fn check_section(
    config: &MachineConfig,
    mode: canonical::JobMode,
    family: Family,
    travel: Option<&TravelBox>,
) -> Result<(), Refused> {
    let only = match mode {
        canonical::JobMode::Spindle => MachineConfig {
            spindle: config.spindle.clone(),
            laser: None,
        },
        canonical::JobMode::Laser => MachineConfig {
            spindle: None,
            laser: config.laser.clone(),
        },
    };
    let keys = dialect_keys(family);
    let known = Known {
        travel,
        dialect_keys: Some(&keys),
        controller: family_name(family),
    };
    machine_config::check(&only, &known).map_err(|r| Refused {
        reason: RejectReason::NotCanonical,
        detail: Some(RejectDetail {
            line: 0,
            word: String::new(),
            text: r.0,
        }),
    })
}

/// The tool table in the form the translation reads.
fn tool_entries(tools: &[JobTool]) -> Vec<ToolEntry> {
    tools
        .iter()
        // a number beyond a tool number never matches a `T` word of the program
        .filter_map(|t| {
            Some(ToolEntry {
                number: ToolNo(u16::try_from(t.number).ok()?),
                name: t.name.clone(),
                description: t.description.clone(),
            })
        })
        .collect()
}

/// The lines of the tool changes of the program (the block table's `changes`).
fn change_lines(parsed: &canonical::Parsed) -> Vec<u32> {
    parsed
        .program
        .body
        .iter()
        .zip(&parsed.lines)
        .filter(|(instruction, _)| matches!(instruction, Instruction::ToolChange { .. }))
        .map(|(_, &line)| line)
        .collect()
}

/// A laser job's air marker names an add-on this connector has and that takes flow steps: the
/// translation writes percent steps, and a marker no add-on answers is only a comment, so the
/// laser would run without air (S1b-C10).
fn check_air(
    config: Option<&MachineConfig>,
    mode: canonical::JobMode,
    addons: &[(String, bool)],
) -> Result<(), Refused> {
    let Some(AirChoice::Marker { hook, .. }) = config
        .filter(|_| mode == canonical::JobMode::Laser)
        .and_then(|c| c.laser.as_ref())
        .map(|l| &l.air)
    else {
        return Ok(());
    };
    let words = match addons.iter().find(|(id, _)| id == hook.as_str()) {
        None => format!(
            "The air add-on {} is not configured on this connector",
            hook.as_str()
        ),
        Some((_, false)) => format!(
            "The air add-on {} takes no flow steps (set flow = true)",
            hook.as_str()
        ),
        Some((_, true)) => return Ok(()),
    };
    Err(Refused {
        reason: RejectReason::NotCanonical,
        detail: Some(RejectDetail {
            line: 0,
            word: String::new(),
            text: words,
        }),
    })
}

/// The mode the E1 line names, when it names one of the two.
fn e1_mode(text: &str) -> Option<JobMode> {
    let line = text.split('\n').find(|l| {
        let l = l.strip_suffix('\r').unwrap_or(l);
        !(l.bytes().all(|b| b == b' ') || l.trim() == "%")
    })?;
    match line
        .trim_end_matches('\r')
        .strip_suffix(')')?
        .split_whitespace()
        .last()?
    {
        "laser" => Some(JobMode::Laser),
        "spindle" => Some(JobMode::Spindle),
        _ => None,
    }
}

/// The refusal of a body that does not parse. A file whose E1 line names another mode than the
/// controller's or the announced one is refused for its mode (S1b-C30, ux-notes 1.4): the body of
/// a laser file is not written for a spindle, so its rules are the wrong thing to read out. A
/// fault of the E1 line itself keeps its own words.
fn mode_first(
    text: &str,
    (announced, controller): (Option<JobMode>, Option<JobMode>),
    refusal: &Refusal,
) -> Refused {
    let lead = canonical_lead(text);
    let named = lead
        .filter(|l| refusal.line > l.line)
        .and_then(|_| e1_mode(text));
    match named {
        Some(mode) if announced.is_some_and(|m| m != mode) || controller != Some(mode) => {
            Refused::mode()
        }
        _ => Refused::of(refusal),
    }
}

/// The Z travel the controller reported, as coordinates; none when it is not known or not finite.
fn z_travel(travel: &TravelBox) -> Option<[Coord; 2]> {
    let [low, high] = travel.z?;
    Some([Coord::new(low)?, Coord::new(high)?])
}

/// [`canonize`] with the stored config and the job's tool table: the key is the section's of the
/// job's mode (the kind's default where the config holds none), and the section's lines,
/// description or changer, probe fields and air choice are written (`specs/bkdk` S1b-C9 to
/// S1b-C11). The `base` of the config is recorded in the block table.
///
/// # Errors
/// As [`canonize`], and a refusal of the section against this controller or its travel.
pub fn canonize(
    text: &str,
    sha256: &str,
    (announced, controller): (Option<JobMode>, Option<JobMode>),
    facts: &CanonicalFacts,
    held: &Held<'_>,
) -> Result<Canonized, Refused> {
    let parsed = parse(text).map_err(|r| mode_first(text, (announced, controller), &r))?;
    let mode = from_mode(parsed.program.mode);
    if announced.is_some_and(|m| m != mode) || controller != Some(mode) {
        return Err(Refused::mode());
    }
    let config = held.stored.map(|s| &s.config);
    let section_key = config.and_then(|c| match parsed.program.mode {
        canonical::JobMode::Spindle => c.spindle.as_ref().map(|s| s.dialect.key()),
        canonical::JobMode::Laser => c.laser.as_ref().map(|s| s.dialect.key()),
    });
    if let Some(config) = config {
        check_section(config, parsed.program.mode, facts.family, held.travel)?;
    }
    let key = match section_key {
        Some(key) => key,
        None => default_key(parsed.program.mode, facts.family).ok_or_else(Refused::mode)?,
    };
    let formats = Facts {
        s_max: s_max_of(parsed.program.mode, facts.s_max)?,
        air: None,
    };
    check_air(config, parsed.program.mode, held.addons)?;
    let tools = tool_entries(held.tools);
    let setup = Setup {
        config,
        tools: &tools,
        z_travel: held.travel.and_then(z_travel),
    };
    let translated = write_dialect(&parsed, key, &formats, &setup).map_err(|r| Refused::of(&r))?;
    let changes = change_lines(&parsed);
    let warnings = translated
        .warnings
        .iter()
        .map(|w| DroppedWord {
            line: w.line,
            word: w.word.clone(),
        })
        .collect();
    Ok(Canonized {
        mode,
        blocks: Blocks {
            format: BLOCKS_FORMAT,
            canonical_sha256: sha256.to_owned(),
            formats_version: machine_formats_core::VERSION.to_owned(),
            base: held.stored.map(|s| s.base.clone()),
            line_map: translated.line_map,
            changes,
        },
        text: translated.text,
        warnings,
    })
}
