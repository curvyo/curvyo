//! What each dialect writes differently (`specs/0161-cnc-output` criteria 85 to 87, `adrs.md`
//! CN33): one exhaustive match over the output formats. The codes are each controller's own,
//! from the documentation recorded in `plan.md` (slice 7).

use crate::profile::OutputFormat;

/// How a tool change is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChangeStyle {
    /// GRBL's manual change: a pause with its comment (criterion 75).
    ManualPause,
    /// `T<n> M6` and then the tool length offset (criterion 86).
    M6(LengthOffset),
}

/// The tool length offset after `T<n> M6`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LengthOffset {
    /// None: the controller's tool change handles it (grblHAL).
    None,
    /// `G43`: the loaded tool's (`LinuxCNC`).
    Loaded,
    /// `G43 H<n>` (Mach3, Mach4).
    Numbered,
}

/// How a Drill is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DrillStyle {
    /// Rapids and plunges (criterion 38).
    Plain,
    /// `G98` with `G81` or `G83` (criterion 87).
    Canned,
}

/// How the dwell's `P` is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DwellUnit {
    /// Seconds.
    Seconds,
    /// Seconds with a decimal point: Mach reads a `P` without one as milliseconds.
    SecondsWithPoint,
}

/// One dialect's rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Rules {
    /// The lines after the header, before the first tool.
    pub preamble: &'static [&'static str],
    /// The tool change.
    pub change: ChangeStyle,
    /// The Drill.
    pub drill: DrillStyle,
    /// The dwell.
    pub dwell: DwellUnit,
    /// A header line the dialect adds.
    pub note: Option<&'static str>,
}

/// The modal reset after the units line: no cutter compensation, no tool length offset, no
/// canned cycle.
const RESET: &str = "G40 G49 G80";
/// The units, distance, plane and feed mode of every dialect.
const UNITS: &str = "G21 G90 G17 G94";

/// The rules of `format`.
pub(crate) const fn rules(format: OutputFormat) -> Rules {
    match format {
        OutputFormat::Grbl => Rules {
            preamble: &[UNITS],
            change: ChangeStyle::ManualPause,
            drill: DrillStyle::Plain,
            dwell: DwellUnit::Seconds,
            note: None,
        },
        OutputFormat::GrblHal => Rules {
            preamble: &[UNITS, RESET],
            change: ChangeStyle::M6(LengthOffset::None),
            drill: DrillStyle::Canned,
            dwell: DwellUnit::Seconds,
            note: None,
        },
        // `G91.1`: Mach's arc centre mode is a setting; the file sets incremental I J
        // (Proposal). `G64`: constant velocity.
        OutputFormat::Mach3 => Rules {
            preamble: &[UNITS, RESET, "G91.1", "G64"],
            change: ChangeStyle::M6(LengthOffset::Numbered),
            drill: DrillStyle::Canned,
            dwell: DwellUnit::SecondsWithPoint,
            note: Some("Dwell P in seconds: Mach3's default setting"),
        },
        OutputFormat::Mach4 => Rules {
            preamble: &[UNITS, RESET, "G91.1", "G64"],
            change: ChangeStyle::M6(LengthOffset::Numbered),
            drill: DrillStyle::Canned,
            dwell: DwellUnit::SecondsWithPoint,
            note: None,
        },
        // Blending within the flattening tolerance.
        OutputFormat::LinuxCnc => Rules {
            preamble: &[UNITS, RESET, "G64 P0.01"],
            change: ChangeStyle::M6(LengthOffset::Loaded),
            drill: DrillStyle::Canned,
            dwell: DwellUnit::Seconds,
            note: None,
        },
    }
}
