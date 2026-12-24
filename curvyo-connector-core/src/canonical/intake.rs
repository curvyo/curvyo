//! Translates one canonical job once, at assembly, with the controller's facts (ADR 3vpj
//! decision 3, `specs/bkdk` S1-C20, S1-C21).

use machine_formats_core::gcode::canonical::{
    self as canonical, Facts, Family, Instruction, Reader, Refusal, default_key, parse,
    write_dialect,
};

use super::blocks::{BLOCKS_FORMAT, Blocks};
use crate::message::{DroppedWord, JobMode, RejectDetail, RejectReason};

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
                text: "The controller reports no maximum power ($30 must be 1 to 65535)".to_owned(),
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

/// Parses `text` (its SHA-256 is `sha256`) and translates it to the default dialect of the
/// controller. `announced` is the `mode` of `SubmitJob`, `controller` what the controller drives.
///
/// # Errors
/// [`Refused`]: `NotCanonical` for a rule of the text or of the translation, `ModeMismatch` when
/// the E1 mode differs from the `mode` field or from the controller's, or when the controller has
/// no dialect for it.
pub fn canonize(
    text: &str,
    sha256: &str,
    (announced, controller): (Option<JobMode>, Option<JobMode>),
    facts: &CanonicalFacts,
) -> Result<Canonized, Refused> {
    let parsed = parse(text).map_err(|r| Refused::of(&r))?;
    let mode = from_mode(parsed.program.mode);
    if announced.is_some_and(|m| m != mode) || controller != Some(mode) {
        return Err(Refused::mode());
    }
    let key = default_key(parsed.program.mode, facts.family).ok_or_else(Refused::mode)?;
    let formats = Facts {
        s_max: s_max_of(parsed.program.mode, facts.s_max)?,
        air: None,
    };
    let translated = write_dialect(&parsed, key, &formats).map_err(|r| Refused::of(&r))?;
    let changes = parsed
        .program
        .body
        .iter()
        .zip(&parsed.lines)
        .filter(|(instruction, _)| matches!(instruction, Instruction::ToolChange(_)))
        .map(|(_, &line)| line)
        .collect();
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
            base: None,
            line_map: translated.line_map,
            changes,
        },
        text: translated.text,
        warnings,
    })
}
