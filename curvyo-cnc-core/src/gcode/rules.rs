//! The types of what each dialect writes differently (`specs/0161-cnc-output` criteria 85 to
//! 87, `adrs.md` CN33); the values are in each dialect's file. The codes are each controller's
//! own, from the documentation recorded in `plan.md` (slice 7).

use super::dialects::OutputFormat;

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
pub(crate) const RESET: &str = "G40 G49 G80";
/// The units, distance, plane and feed mode of every dialect.
pub(crate) const UNITS: &str = "G21 G90 G17 G94";

/// The rules of `format`.
pub(crate) const fn rules(format: OutputFormat) -> Rules {
    format.facts().rules
}
